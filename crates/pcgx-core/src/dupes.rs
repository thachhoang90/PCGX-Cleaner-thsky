//! Tìm tệp trùng nội dung trong một ổ hoặc thư mục.
//!
//! Ba vòng lọc để nhanh: cùng kích thước, rồi cùng mã băm 64 KB đầu và cuối,
//! rồi cùng mã băm toàn bộ tệp (BLAKE3). Tệp vùng cấm không được đưa vào.
//! Chỉ đọc, không xóa gì.

use crate::fastwalk::{walk, Item};
use crate::model::FileEntry;
use crate::protect::Protector;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

const PARTIAL: u64 = 64 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct DupGroup {
    pub size: u64,
    /// Mã nhận diện nhóm (để giao diện phân biệt), không phải mã băm nội dung.
    pub id: String,
    pub files: Vec<FileEntry>,
    /// Dung lượng có thể lấy lại nếu chỉ giữ một bản.
    pub wasted: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DupReport {
    pub root: String,
    pub groups: Vec<DupGroup>,
    pub wasted: u64,
    pub files_scanned: u64,
    pub files_hashed: u64,
    pub duration_ms: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DupProgress {
    /// "liet_ke", "so_sanh_nhanh" hoặc "so_sanh_day_du"
    pub stage: &'static str,
    pub done: u64,
    pub total: u64,
}

fn hash_partial(path: &Path, size: u64) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; PARTIAL.min(size) as usize];
    f.read_exact(&mut buf).ok()?;
    h.update(&buf);
    if size > PARTIAL * 2 {
        f.seek(SeekFrom::End(-(PARTIAL as i64))).ok()?;
        f.read_exact(&mut buf).ok()?;
        h.update(&buf);
    }
    Some(*h.finalize().as_bytes())
}

fn hash_full(path: &Path, cancel: &AtomicBool) -> Option<[u8; 32]> {
    let mut f = File::open(path).ok()?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(*h.finalize().as_bytes())
}

fn group_by<K: Eq + std::hash::Hash + Send>(
    files: Vec<(PathBuf, u64, i64)>,
    key: impl Fn(&(PathBuf, u64, i64)) -> Option<K> + Sync,
    done: &AtomicU64,
) -> Vec<Vec<(PathBuf, u64, i64)>> {
    let keyed: Vec<(K, (PathBuf, u64, i64))> = files
        .into_par_iter()
        .filter_map(|f| {
            let k = key(&f);
            done.fetch_add(1, Ordering::Relaxed);
            k.map(|k| (k, f))
        })
        .collect();
    let mut m: HashMap<K, Vec<(PathBuf, u64, i64)>> = HashMap::new();
    for (k, f) in keyed {
        m.entry(k).or_default().push(f);
    }
    m.into_values().filter(|v| v.len() > 1).collect()
}

pub fn find_duplicates(
    root: &Path,
    prot: &Protector,
    min_size: u64,
    cancel: &AtomicBool,
    mut progress: impl FnMut(DupProgress),
) -> DupReport {
    let start = Instant::now();
    let mut by_size: HashMap<u64, Vec<(PathBuf, u64, i64)>> = HashMap::new();
    let mut scanned = 0u64;
    walk(root, cancel, |it| {
        if let Item::File { path, size, modified } = it {
            scanned += 1;
            if scanned % 20_000 == 0 {
                progress(DupProgress { stage: "liet_ke", done: scanned, total: 0 });
            }
            if size >= min_size.max(1) && prot.check(&path).is_none() {
                by_size.entry(size).or_default().push((path, size, modified));
            }
        }
    });
    let finish = |groups: Vec<DupGroup>, hashed: u64, cancelled: bool| {
        let wasted = groups.iter().map(|g| g.wasted).sum();
        DupReport {
            root: root.to_string_lossy().into_owned(),
            groups,
            wasted,
            files_scanned: scanned,
            files_hashed: hashed,
            duration_ms: start.elapsed().as_millis() as u64,
            cancelled,
        }
    };
    if cancel.load(Ordering::Relaxed) {
        return finish(vec![], 0, true);
    }

    // Vòng 2: mã băm phần đầu và cuối.
    let candidates: Vec<(PathBuf, u64, i64)> = by_size.into_values().filter(|v| v.len() > 1).flatten().collect();
    let total = candidates.len() as u64;
    let done = AtomicU64::new(0);
    progress(DupProgress { stage: "so_sanh_nhanh", done: 0, total });
    let partial_groups = group_by(candidates, |f| hash_partial(&f.0, f.1).map(|h| (f.1, h)), &done);
    let hashed_partial = done.load(Ordering::Relaxed);
    if cancel.load(Ordering::Relaxed) {
        return finish(vec![], hashed_partial, true);
    }

    // Vòng 3: mã băm toàn bộ cho những tệp còn trùng.
    let rest: Vec<(PathBuf, u64, i64)> = partial_groups.into_iter().flatten().collect();
    let total = rest.len() as u64;
    let done = AtomicU64::new(0);
    progress(DupProgress { stage: "so_sanh_day_du", done: 0, total });
    let full_groups = group_by(rest, |f| hash_full(&f.0, cancel).map(|h| (f.1, h)), &done);
    let cancelled = cancel.load(Ordering::Relaxed);

    let mut groups: Vec<DupGroup> = full_groups
        .into_iter()
        .map(|mut v| {
            v.sort_by(|a, b| a.0.cmp(&b.0));
            let size = v[0].1;
            let id = blake3::hash(v[0].0.to_string_lossy().as_bytes()).to_hex()[..12].to_string();
            DupGroup {
                size,
                id,
                wasted: size * (v.len() as u64 - 1),
                files: v
                    .into_iter()
                    .map(|(p, s, m)| FileEntry { path: p.to_string_lossy().into_owned(), size: s, modified: m })
                    .collect(),
            }
        })
        .collect();
    groups.sort_by(|a, b| b.wasted.cmp(&a.wasted));
    finish(groups, hashed_partial + done.load(Ordering::Relaxed), cancelled)
}
