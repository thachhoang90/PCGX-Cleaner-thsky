//! Phân tích ổ đĩa: duyệt toàn bộ một ổ hoặc thư mục, thống kê theo thể loại
//! và liệt kê các tệp lớn nhất kèm nhãn an toàn. Chỉ đọc.

use crate::category::{categorize, Category, ALL};
use crate::env::Env;
use crate::fastwalk::Item;
use crate::protect::{norm, ProtectReason, Protector};
use crate::rules::RuleSet;
use crate::model::SafetyLevel;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct AnalyzeOptions {
    pub top_n: usize,
    /// Gọi hàm tiến độ sau mỗi chừng này tệp.
    pub progress_every: u64,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self { top_n: 300, progress_every: 20_000 }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryStat {
    pub key: Category,
    pub label: &'static str,
    pub count: u64,
    pub size: u64,
}

/// Nhãn an toàn của một tệp trong bảng tệp lớn.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileSafety {
    /// Vùng cấm, không bao giờ xóa.
    Protected { reason: String },
    /// Khớp một luật rác.
    Junk { rule_id: String, rule_name: String, level: SafetyLevel },
    /// Tệp của người dùng: chỉ người dùng tự quyết.
    UserFile,
    /// Không có luật nào khớp: chỉ xem.
    ViewOnly,
}

#[derive(Debug, Clone, Serialize)]
pub struct BigFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified: i64,
    pub category: Category,
    pub category_label: &'static str,
    pub safety: FileSafety,
}

const TREE_DEPTH: usize = 4;
const TREE_CHILDREN: usize = 40;

#[derive(Debug, Clone, Serialize)]
pub struct DirStat {
    pub path: String,
    pub parent: String,
    pub depth: usize,
    pub size: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnalyzeProgress {
    pub files: u64,
    pub size: u64,
    pub current: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskReport {
    pub root: String,
    pub total_files: u64,
    pub total_size: u64,
    pub categories: Vec<CategoryStat>,
    pub top_files: Vec<BigFile>,
    /// Dung lượng theo thư mục (tối đa 4 cấp dưới gốc) cho sơ đồ khối.
    pub tree: Vec<DirStat>,
    pub access_errors: u64,
    pub skipped_links: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
}

/// Tiền tố thư mục của từng luật (đã mở rộng), để gắn nhãn "rác" cho tệp lớn.
pub struct RuleIndex {
    entries: Vec<(String, String, String, SafetyLevel)>,
}

impl RuleIndex {
    pub fn new(rules: &RuleSet, env: &Env) -> Self {
        let mut entries = Vec::new();
        for r in &rules.rules {
            for p in &r.paths {
                for real in env.resolve(p) {
                    entries.push((norm(&real.to_string_lossy()), r.id.clone(), r.name.clone(), r.level));
                }
            }
        }
        // Tiền tố dài hơn khớp trước.
        entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        Self { entries }
    }
    fn find(&self, path: &Path) -> Option<&(String, String, String, SafetyLevel)> {
        let p = norm(&path.to_string_lossy());
        self.entries
            .iter()
            .find(|(root, ..)| p == *root || (p.starts_with(root.as_str()) && p.as_bytes().get(root.len()) == Some(&b'/')))
    }
}

pub fn classify(path: &Path, prot: &Protector, idx: Option<&RuleIndex>) -> FileSafety {
    match prot.check(path) {
        Some(ProtectReason::UserData) => return FileSafety::UserFile,
        Some(r) => return FileSafety::Protected { reason: r.label().to_string() },
        None => {}
    }
    if let Some((_, id, name, level)) = idx.and_then(|i| i.find(path)) {
        return FileSafety::Junk { rule_id: id.clone(), rule_name: name.clone(), level: *level };
    }
    FileSafety::ViewOnly
}

pub fn analyze_disk(
    root: &Path,
    rules: &RuleSet,
    env: &Env,
    prot: &Protector,
    opts: &AnalyzeOptions,
    cancel: &AtomicBool,
    mut progress: impl FnMut(AnalyzeProgress),
) -> DiskReport {
    let start = Instant::now();
    let mut stats: HashMap<Category, (u64, u64)> = HashMap::new();
    let mut heap: BinaryHeap<Reverse<(u64, PathBuf, i64)>> = BinaryHeap::new();
    let mut total_files = 0u64;
    let mut total_size = 0u64;
    let mut access_errors = 0u64;
    let mut skipped_links = 0u64;

    let mut dirs: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    crate::fastwalk::walk(root, cancel, |item| {
        let (path, size, modified) = match item {
            Item::File { path, size, modified } => (path, size, modified),
            Item::Link => {
                skipped_links += 1;
                return;
            }
            Item::Error => {
                access_errors += 1;
                return;
            }
        };
        let cat = path.extension().map(|e| categorize(&e.to_string_lossy())).unwrap_or(Category::Other);
        let s = stats.entry(cat).or_insert((0, 0));
        s.0 += 1;
        s.1 += size;
        total_files += 1;
        total_size += size;
        // Cộng dung lượng vào các thư mục tổ tiên (tối đa TREE_DEPTH cấp dưới gốc) cho sơ đồ khối.
        if let Ok(rel) = path.strip_prefix(root) {
            let comps: Vec<_> = rel.components().collect();
            let mut key = root.to_path_buf();
            for c in comps.iter().take(comps.len().saturating_sub(1)).take(TREE_DEPTH) {
                key.push(c);
                let d = dirs.entry(key.clone()).or_insert((0, 0));
                d.0 += size;
                d.1 += 1;
            }
        }
        if opts.progress_every > 0 && total_files % opts.progress_every == 0 {
            progress(AnalyzeProgress {
                files: total_files,
                size: total_size,
                current: path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            });
        }
        if heap.len() < opts.top_n {
            heap.push(Reverse((size, path, modified)));
        } else if heap.peek().map(|Reverse((s, _, _))| size > *s).unwrap_or(false) {
            heap.pop();
            heap.push(Reverse((size, path, modified)));
        }
    });
    let cancelled = cancel.load(Ordering::Relaxed);

    // Giữ tối đa TREE_CHILDREN thư mục con lớn nhất cho mỗi thư mục cha.
    let mut by_parent: HashMap<PathBuf, Vec<DirStat>> = HashMap::new();
    for (path, (size, files)) in dirs {
        let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        by_parent.entry(parent.clone()).or_default().push(DirStat {
            depth: path.strip_prefix(root).map(|r| r.components().count()).unwrap_or(0),
            path: path.to_string_lossy().into_owned(),
            parent: parent.to_string_lossy().into_owned(),
            size,
            files,
        });
    }
    let mut tree: Vec<DirStat> = vec![];
    for (_, mut v) in by_parent {
        v.sort_by(|a, b| b.size.cmp(&a.size));
        v.truncate(TREE_CHILDREN);
        tree.extend(v);
    }
    tree.sort_by(|a, b| a.depth.cmp(&b.depth).then(b.size.cmp(&a.size)));

    let idx = RuleIndex::new(rules, env);
    let mut top: Vec<(u64, PathBuf, i64)> = heap.into_iter().map(|Reverse(x)| x).collect();
    top.sort_by(|a, b| b.0.cmp(&a.0));
    let top_files = top
        .into_iter()
        .map(|(size, path, modified)| {
            let cat = path.extension().map(|e| categorize(&e.to_string_lossy())).unwrap_or(Category::Other);
            BigFile {
                name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                path: path.to_string_lossy().into_owned(),
                size,
                modified,
                category: cat,
                category_label: cat.label(),
                safety: classify(&path, prot, Some(&idx)),
            }
        })
        .collect();

    let categories = ALL
        .iter()
        .map(|c| {
            let (count, size) = stats.get(c).copied().unwrap_or((0, 0));
            CategoryStat { key: *c, label: c.label(), count, size }
        })
        .collect();

    DiskReport {
        root: root.to_string_lossy().into_owned(),
        total_files,
        total_size,
        categories,
        top_files,
        tree,
        access_errors,
        skipped_links,
        duration_ms: start.elapsed().as_millis() as u64,
        cancelled,
    }
}
