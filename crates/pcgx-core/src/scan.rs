//! Quét nhanh: áp bộ luật lên máy, đếm dung lượng rác theo từng nhóm và
//! chấm mức an toàn. Chỉ đọc siêu dữ liệu, không xóa gì.

use crate::env::Env;
use crate::fsmeta::{modified_secs, now_secs, skip_kind, SkipKind};
use crate::model::{FileEntry, SafetyLevel};
use crate::protect::Protector;
use crate::rules::{Rule, RuleSet};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const TOP_FILES: usize = 8;

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// Tên tiến trình đang chạy (chữ thường), để biết phần mềm chủ có đang mở không.
    pub running_processes: HashSet<String>,
    /// Thời điểm "bây giờ" (giây). 0 = lấy giờ hệ thống.
    pub now: i64,
    /// Ứng dụng có đang chạy với quyền quản trị không.
    pub elevated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanProgress {
    pub index: usize,
    pub total: usize,
    pub rule_name: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Skipped {
    pub count: u64,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct GroupResult {
    pub rule_id: String,
    pub name: String,
    pub group: String,
    pub description: String,
    /// Mức ghi trong luật.
    pub base_level: SafetyLevel,
    /// Mức sau khi điều chỉnh (phần mềm chủ đang chạy...).
    pub level: SafetyLevel,
    pub needs_admin: bool,
    pub uncertain: bool,
    /// Dung lượng và số tệp có thể dọn theo luật này.
    pub size: u64,
    pub file_count: u64,
    /// Các thư mục thật đã khớp.
    pub paths: Vec<String>,
    pub top_files: Vec<FileEntry>,
    /// Phần mềm chủ đang chạy.
    pub owner_running: Vec<String>,
    /// Tệp mới hơn min_age_hours, không tính.
    pub skipped_recent: Skipped,
    /// Tệp tài liệu (docx, pdf...) lẫn trong thư mục rác: tách riêng, không tính.
    pub skipped_documents: Skipped,
    /// Tệp thuộc vùng cấm: không tính.
    pub skipped_protected: Skipped,
    /// Liên kết, tệp chỉ có trên đám mây: không đi vào.
    pub skipped_links: u64,
    /// Thư mục hoặc tệp không đọc được (thường do thiếu quyền).
    pub access_errors: u64,
    /// Ghi chú cho người dùng, tiếng Việt.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LevelTotal {
    pub size: u64,
    pub file_count: u64,
    pub groups: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanReport {
    pub rules_version: String,
    pub groups: Vec<GroupResult>,
    pub safe: LevelTotal,
    pub review: LevelTotal,
    pub danger: LevelTotal,
    pub duration_ms: u64,
    pub cancelled: bool,
}

struct Matcher {
    include: Vec<glob::Pattern>,
    exclude: Vec<glob::Pattern>,
}

impl Matcher {
    fn new(rule: &Rule) -> Self {
        let mk = |v: &Vec<String>| v.iter().filter_map(|p| glob::Pattern::new(&p.to_lowercase()).ok()).collect();
        Self { include: mk(&rule.file_patterns), exclude: mk(&rule.exclude) }
    }
    fn accepts(&self, path: &Path) -> bool {
        let Some(name) = path.file_name() else { return false };
        let name = name.to_string_lossy().to_lowercase();
        if self.exclude.iter().any(|p| p.matches(&name)) {
            return false;
        }
        self.include.is_empty() || self.include.iter().any(|p| p.matches(&name))
    }
}

struct Acc<'a> {
    r: GroupResult,
    seen: &'a mut HashSet<PathBuf>,
    top: Vec<FileEntry>,
}

fn push_top(top: &mut Vec<FileEntry>, e: FileEntry) {
    if top.len() < TOP_FILES {
        top.push(e);
        top.sort_by(|a, b| b.size.cmp(&a.size));
    } else if e.size > top.last().map(|f| f.size).unwrap_or(0) {
        top.pop();
        top.push(e);
        top.sort_by(|a, b| b.size.cmp(&a.size));
    }
}

fn consider_file(acc: &mut Acc, path: &Path, meta: &std::fs::Metadata, rule: &Rule, m: &Matcher, prot: &Protector, cutoff: i64) {
    if !m.accepts(path) {
        return;
    }
    // Cùng một tệp có thể khớp hai mẫu (ví dụ %TEMP% và %LOCALAPPDATA%\Temp): chỉ tính một lần.
    if !acc.seen.insert(path.to_path_buf()) {
        return;
    }
    let size = meta.len();
    if prot.check(path).is_some() {
        acc.r.skipped_protected.count += 1;
        acc.r.skipped_protected.size += size;
        return;
    }
    if rule.level != SafetyLevel::Danger && prot.is_document(path) {
        acc.r.skipped_documents.count += 1;
        acc.r.skipped_documents.size += size;
        return;
    }
    let modified = modified_secs(meta);
    if rule.min_age_hours > 0 && modified > cutoff {
        acc.r.skipped_recent.count += 1;
        acc.r.skipped_recent.size += size;
        return;
    }
    acc.r.size += size;
    acc.r.file_count += 1;
    push_top(&mut acc.top, FileEntry { path: path.to_string_lossy().into_owned(), size, modified });
}

fn walk_dir(acc: &mut Acc, root: &Path, rule: &Rule, m: &Matcher, prot: &Protector, cutoff: i64, cancel: &AtomicBool) {
    let max_depth = if rule.recursive { usize::MAX } else { 1 };
    let walker = jwalk::WalkDir::new(root)
        .follow_links(false)
        .skip_hidden(false)
        .max_depth(max_depth)
        .process_read_dir(|_, _, _, children| {
            // Không đi vào junction, symlink, điểm gắn.
            for c in children.iter_mut().flatten() {
                if c.file_type.is_dir() || c.file_type.is_symlink() {
                    if let Ok(md) = std::fs::symlink_metadata(c.path()) {
                        if skip_kind(&md).is_some() {
                            c.read_children_path = None;
                        }
                    }
                }
            }
        });
    for entry in walker {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                acc.r.access_errors += 1;
                continue;
            }
        };
        let path = entry.path();
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => {
                acc.r.access_errors += 1;
                continue;
            }
        };
        match skip_kind(&meta) {
            Some(SkipKind::Link) | Some(SkipKind::CloudOnly) => {
                if entry.depth > 0 {
                    acc.r.skipped_links += 1;
                }
                continue;
            }
            None => {}
        }
        if meta.is_file() {
            consider_file(acc, &path, &meta, rule, m, prot, cutoff);
        }
    }
}

fn scan_rule(rule: &Rule, env: &Env, prot: &Protector, opts: &ScanOptions, seen: &mut HashSet<PathBuf>, cancel: &AtomicBool) -> GroupResult {
    let now = if opts.now > 0 { opts.now } else { now_secs() };
    let cutoff = now - (rule.min_age_hours as i64) * 3600;
    let m = Matcher::new(rule);
    let owner_running: Vec<String> = rule
        .owner_processes
        .iter()
        .filter(|p| opts.running_processes.contains(&p.to_lowercase()))
        .cloned()
        .collect();
    let mut acc = Acc {
        r: GroupResult {
            rule_id: rule.id.clone(),
            name: rule.name.clone(),
            group: rule.group.clone(),
            description: rule.description.clone(),
            base_level: rule.level,
            level: rule.level,
            needs_admin: rule.needs_admin,
            uncertain: rule.uncertain,
            size: 0,
            file_count: 0,
            paths: vec![],
            top_files: vec![],
            owner_running: owner_running.clone(),
            skipped_recent: Skipped::default(),
            skipped_documents: Skipped::default(),
            skipped_protected: Skipped::default(),
            skipped_links: 0,
            access_errors: 0,
            notes: vec![],
        },
        seen,
        top: vec![],
    };

    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    for pattern in &rule.paths {
        for p in env.resolve(pattern) {
            roots.insert(p);
        }
    }
    for root in roots {
        // Vùng cấm luôn thắng: thư mục gốc nằm trong vùng cấm thì bỏ cả luật này cho thư mục đó.
        if !prot.rule_dir_allowed(&root) {
            acc.r.notes.push(format!("Bỏ qua {} vì nằm trong vùng cấm.", root.display()));
            continue;
        }
        let md = match std::fs::symlink_metadata(&root) {
            Ok(m) => m,
            Err(_) => {
                acc.r.access_errors += 1;
                continue;
            }
        };
        if skip_kind(&md).is_some() {
            acc.r.skipped_links += 1;
            continue;
        }
        acc.r.paths.push(root.to_string_lossy().into_owned());
        if md.is_file() {
            consider_file(&mut acc, &root, &md, rule, &m, prot, cutoff);
        } else if md.is_dir() {
            walk_dir(&mut acc, &root, rule, &m, prot, cutoff, cancel);
        }
    }

    let mut r = acc.r;
    r.top_files = acc.top;
    if !owner_running.is_empty() && r.level == SafetyLevel::Safe {
        r.level = SafetyLevel::Review;
        r.notes.push(format!(
            "{} đang chạy. Đóng phần mềm này trước khi dọn để dọn được hết.",
            owner_running.join(", ")
        ));
    }
    if r.needs_admin && !opts.elevated && r.access_errors > 0 {
        r.notes.push("Một số thư mục cần quyền quản trị mới đọc được, dung lượng thật có thể lớn hơn.".into());
    }
    if r.skipped_documents.count > 0 {
        r.notes.push(format!(
            "Có {} tệp tài liệu (Word, Excel, PDF...) lẫn trong đây. Chúng được tách riêng và không bao giờ được chọn sẵn.",
            r.skipped_documents.count
        ));
    }
    if r.uncertain {
        r.notes.push("Đường dẫn của luật này chưa được kiểm chứng trên máy thật.".into());
    }
    r
}

/// Chạy toàn bộ bộ luật. Gọi `progress` trước mỗi luật.
pub fn quick_scan(
    rules: &RuleSet,
    env: &Env,
    prot: &Protector,
    opts: &ScanOptions,
    cancel: &AtomicBool,
    mut progress: impl FnMut(ScanProgress),
) -> ScanReport {
    let start = Instant::now();
    let mut seen = HashSet::new();
    let mut groups = Vec::new();
    let total = rules.rules.len();
    let mut cancelled = false;
    for (i, rule) in rules.rules.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        progress(ScanProgress { index: i, total, rule_name: rule.name.clone() });
        let g = scan_rule(rule, env, prot, opts, &mut seen, cancel);
        if !g.paths.is_empty() {
            groups.push(g);
        }
    }
    let mut report = ScanReport {
        rules_version: rules.version.clone(),
        groups,
        safe: LevelTotal::default(),
        review: LevelTotal::default(),
        danger: LevelTotal::default(),
        duration_ms: start.elapsed().as_millis() as u64,
        cancelled,
    };
    for g in &report.groups {
        let t = match g.level {
            SafetyLevel::Safe => &mut report.safe,
            SafetyLevel::Review => &mut report.review,
            SafetyLevel::Danger => &mut report.danger,
        };
        t.size += g.size;
        t.file_count += g.file_count;
        t.groups += 1;
    }
    // Nhóm lớn lên trước trong cùng mức.
    report.groups.sort_by(|a, b| a.level.cmp(&b.level).then(b.size.cmp(&a.size)));
    report
}
