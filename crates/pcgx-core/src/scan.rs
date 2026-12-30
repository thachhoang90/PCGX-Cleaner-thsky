//! Quét nhanh: áp bộ luật lên máy, đếm dung lượng rác theo từng nhóm và
//! chấm mức an toàn. Chỉ đọc siêu dữ liệu, không xóa gì.

use crate::env::Env;
use crate::fsmeta::{modified_secs, now_secs, skip_kind};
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
    /// Lý do chưa cho dọn nhóm này (ví dụ cần công cụ của Windows, làm ở giai đoạn sau).
    pub clean_disabled: Option<String>,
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

/// Bộ đếm chung khi duyệt một luật (dùng cho cả quét và dọn).
#[derive(Debug, Default, Clone)]
pub struct WalkStats {
    pub paths: Vec<String>,
    pub skipped_recent: Skipped,
    pub skipped_documents: Skipped,
    pub skipped_protected: Skipped,
    pub skipped_links: u64,
    pub access_errors: u64,
    pub notes: Vec<String>,
}

/// Một tệp ứng viên đã qua mọi bộ lọc của luật.
pub struct Candidate<'a> {
    pub path: &'a Path,
    pub meta: &'a std::fs::Metadata,
    pub root: &'a Path,
}

/// Duyệt mọi tệp khớp luật, đã lọc vùng cấm, tài liệu, tệp mới, liên kết.
/// `on_dir` nhận các thư mục con thật (không phải liên kết) để dọn thư mục rỗng.
pub fn walk_rule(
    rule: &Rule,
    env: &Env,
    prot: &Protector,
    now: i64,
    seen: &mut HashSet<PathBuf>,
    cancel: &AtomicBool,
    stats: &mut WalkStats,
    on_file: &mut dyn FnMut(Candidate),
    on_dir: &mut dyn FnMut(&Path, &std::fs::Metadata, &Path),
) {
    let cutoff = now - (rule.min_age_hours as i64) * 3600;
    let m = Matcher::new(rule);
    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    for pattern in &rule.paths {
        for p in env.resolve(pattern) {
            roots.insert(p);
        }
    }
    if rule.keep_newest {
        roots = older_versions(roots.into_iter().collect()).into_iter().collect();
    }
    let excluded: Vec<String> = rule
        .exclude_dirs
        .iter()
        .flat_map(|d| env.resolve(d))
        .map(|p| crate::protect::norm(&p.to_string_lossy()))
        .collect();
    for root in roots {
        if under_any(&root, &excluded) {
            continue;
        }
        // Vùng cấm luôn thắng: thư mục gốc nằm trong vùng cấm thì bỏ qua.
        if !prot.rule_dir_allowed(&root) {
            stats.notes.push(format!("Bỏ qua {} vì nằm trong vùng cấm.", root.display()));
            continue;
        }
        let md = match std::fs::symlink_metadata(&root) {
            Ok(m) => m,
            Err(_) => {
                stats.access_errors += 1;
                continue;
            }
        };
        if skip_kind(&md).is_some() {
            stats.skipped_links += 1;
            continue;
        }
        stats.paths.push(root.to_string_lossy().into_owned());
        if md.is_file() {
            if accept(&root, &md, rule, &m, prot, cutoff, seen, stats) {
                on_file(Candidate { path: &root, meta: &md, root: &root });
            }
            continue;
        }
        if !md.is_dir() {
            continue;
        }
        let max_depth = if rule.recursive { usize::MAX } else { 1 };
        let walker = jwalk::WalkDir::new(&root)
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
                    stats.access_errors += 1;
                    continue;
                }
            };
            let path = entry.path();
            let meta = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => {
                    stats.access_errors += 1;
                    continue;
                }
            };
            if skip_kind(&meta).is_some() {
                if entry.depth > 0 {
                    stats.skipped_links += 1;
                }
                continue;
            }
            if under_any(&path, &excluded) {
                continue;
            }
            if meta.is_file() {
                if accept(&path, &meta, rule, &m, prot, cutoff, seen, stats) {
                    on_file(Candidate { path: &path, meta: &meta, root: &root });
                }
            } else if meta.is_dir() && entry.depth > 0 {
                on_dir(&path, &meta, &root);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn accept(
    path: &Path,
    meta: &std::fs::Metadata,
    rule: &Rule,
    m: &Matcher,
    prot: &Protector,
    cutoff: i64,
    seen: &mut HashSet<PathBuf>,
    stats: &mut WalkStats,
) -> bool {
    if !m.accepts(path) {
        return false;
    }
    // Cùng một tệp có thể khớp hai mẫu (ví dụ %TEMP% và %LOCALAPPDATA%\Temp): chỉ tính một lần.
    if !seen.insert(path.to_path_buf()) {
        return false;
    }
    let size = meta.len();
    if prot.check(path).is_some() {
        stats.skipped_protected.count += 1;
        stats.skipped_protected.size += size;
        return false;
    }
    if rule.level != SafetyLevel::Danger && prot.is_document(path) {
        stats.skipped_documents.count += 1;
        stats.skipped_documents.size += size;
        return false;
    }
    if rule.min_age_hours > 0 && modified_secs(meta) > cutoff {
        stats.skipped_recent.count += 1;
        stats.skipped_recent.size += size;
        return false;
    }
    true
}

/// Phần mềm chủ của luật đang chạy.
/// Tên kết thúc bằng `*` khớp mọi tiến trình bắt đầu bằng phần trước dấu `*`
/// (macOS đặt năm phiên bản vào tên, ví dụ "Adobe Photoshop 2025").
pub fn owners_running(rule: &Rule, running: &HashSet<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &rule.owner_processes {
        let lp = p.to_lowercase();
        let hit: Option<String> = match lp.strip_suffix('*') {
            Some(prefix) if !prefix.is_empty() => running.iter().find(|r| r.starts_with(prefix)).cloned(),
            Some(_) => None,
            None => running.contains(&lp).then(|| p.clone()),
        };
        if let Some(h) = hit {
            if !out.contains(&h) {
                out.push(h);
            }
        }
    }
    out
}

/// Tên thư mục dạng phiên bản (chỉ số và dấu chấm, ví dụ 9.1.0.3879).
pub fn parse_version(name: &str) -> Option<Vec<u64>> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    name.split('.').map(|x| x.parse::<u64>().ok()).collect()
}

/// Với luật `keep_newest`: chỉ giữ thư mục phiên bản cũ hơn bản mới nhất.
pub fn older_versions(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut v: Vec<(Vec<u64>, PathBuf)> = roots
        .into_iter()
        .filter(|p| p.is_dir())
        .filter_map(|p| {
            let n = p.file_name()?.to_string_lossy().into_owned();
            parse_version(&n).map(|ver| (ver, p))
        })
        .collect();
    v.sort();
    v.pop();
    v.into_iter().map(|(_, p)| p).collect()
}

fn under_any(path: &Path, dirs: &[String]) -> bool {
    if dirs.is_empty() {
        return false;
    }
    let p = crate::protect::norm(&path.to_string_lossy());
    dirs.iter().any(|d| p == *d || (p.starts_with(d.as_str()) && p.as_bytes().get(d.len()) == Some(&b'/')))
}

/// Mức sau khi điều chỉnh theo tình trạng máy.
pub fn effective_level(rule: &Rule, owner_running: &[String]) -> SafetyLevel {
    if !owner_running.is_empty() && rule.level == SafetyLevel::Safe {
        SafetyLevel::Review
    } else {
        rule.level
    }
}

fn scan_rule(rule: &Rule, env: &Env, prot: &Protector, opts: &ScanOptions, seen: &mut HashSet<PathBuf>, cancel: &AtomicBool) -> GroupResult {
    let now = if opts.now > 0 { opts.now } else { now_secs() };
    let owner_running = owners_running(rule, &opts.running_processes);
    let mut stats = WalkStats::default();
    let mut size = 0u64;
    let mut count = 0u64;
    let mut top: Vec<FileEntry> = vec![];
    walk_rule(
        rule,
        env,
        prot,
        now,
        seen,
        cancel,
        &mut stats,
        &mut |c| {
            let s = c.meta.len();
            size += s;
            count += 1;
            push_top(&mut top, FileEntry { path: c.path.to_string_lossy().into_owned(), size: s, modified: modified_secs(c.meta) });
        },
        &mut |_, _, _| {},
    );
    let level = effective_level(rule, &owner_running);
    let mut notes = stats.notes;
    if level != rule.level {
        notes.push(format!("{} đang chạy. Đóng phần mềm này trước khi dọn để dọn được hết.", owner_running.join(", ")));
    }
    if rule.needs_admin && !opts.elevated && stats.access_errors > 0 {
        notes.push("Một số thư mục cần quyền quản trị mới đọc được, dung lượng thật có thể lớn hơn.".into());
    }
    if stats.skipped_documents.count > 0 {
        notes.push(format!(
            "Có {} tệp tài liệu (Word, Excel, PDF...) lẫn trong đây. Chúng được tách riêng và không bao giờ được chọn sẵn.",
            stats.skipped_documents.count
        ));
    }
    if rule.uncertain {
        notes.push("Đường dẫn của luật này chưa được kiểm chứng trên máy thật.".into());
    }
    if let Some(r) = &rule.clean_disabled {
        notes.push(r.clone());
    }
    GroupResult {
        rule_id: rule.id.clone(),
        name: rule.name.clone(),
        group: rule.group.clone(),
        description: rule.description.clone(),
        base_level: rule.level,
        level,
        needs_admin: rule.needs_admin,
        uncertain: rule.uncertain,
        clean_disabled: rule.clean_disabled.clone(),
        size,
        file_count: count,
        paths: stats.paths,
        top_files: top,
        owner_running,
        skipped_recent: stats.skipped_recent,
        skipped_documents: stats.skipped_documents,
        skipped_protected: stats.skipped_protected,
        skipped_links: stats.skipped_links,
        access_errors: stats.access_errors,
        notes,
    }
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
