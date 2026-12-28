//! Duyệt cây thư mục song song, dùng cho Phân tích ổ đĩa và Tìm tệp trùng.
//!
//! Dùng `DirEntry::metadata()` của thư viện chuẩn: trên Windows hàm này lấy kích
//! thước, giờ sửa và thuộc tính ngay từ kết quả liệt kê thư mục, không phải mở
//! từng tệp, nên nhanh hơn nhiều so với gọi `symlink_metadata` cho mỗi tệp.
//! Không bao giờ đi theo symlink, junction, điểm gắn.

use crate::fsmeta::{modified_secs, skip_kind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

#[derive(Debug)]
pub enum Item {
    File { path: PathBuf, size: u64, modified: i64 },
    /// Liên kết hoặc tệp chỉ có trên đám mây: không đi vào, không tính.
    Link,
    /// Không đọc được (thường do thiếu quyền).
    Error,
}

const BATCH: usize = 512;

fn visit<'s>(dir: PathBuf, tx: mpsc::SyncSender<Vec<Item>>, cancel: &'s AtomicBool, scope: &rayon::Scope<'s>) {
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    let rd = match std::fs::read_dir(&dir) {
        Ok(r) => r,
        Err(_) => {
            let _ = tx.send(vec![Item::Error]);
            return;
        }
    };
    let mut batch = Vec::with_capacity(64);
    for ent in rd {
        let ent = match ent {
            Ok(e) => e,
            Err(_) => {
                batch.push(Item::Error);
                continue;
            }
        };
        // Trên Unix, metadata() của DirEntry không đi theo symlink (giống lstat).
        let md = match ent.metadata() {
            Ok(m) => m,
            Err(_) => {
                batch.push(Item::Error);
                continue;
            }
        };
        if skip_kind(&md).is_some() {
            batch.push(Item::Link);
            continue;
        }
        if md.is_dir() {
            let tx2 = tx.clone();
            let p = ent.path();
            scope.spawn(move |s| visit(p, tx2, cancel, s));
        } else if md.is_file() {
            batch.push(Item::File { path: ent.path(), size: md.len(), modified: modified_secs(&md) });
        }
        if batch.len() >= BATCH {
            if tx.send(std::mem::take(&mut batch)).is_err() {
                return;
            }
        }
    }
    if !batch.is_empty() {
        let _ = tx.send(batch);
    }
}

/// Duyệt `root` song song; `on_item` chạy tuần tự trên luồng gọi hàm.
pub fn walk(root: &Path, cancel: &AtomicBool, mut on_item: impl FnMut(Item)) {
    let md = match std::fs::symlink_metadata(root) {
        Ok(m) => m,
        Err(_) => {
            on_item(Item::Error);
            return;
        }
    };
    if !md.is_dir() || skip_kind(&md).is_some() {
        return;
    }
    let (tx, rx) = mpsc::sync_channel::<Vec<Item>>(256);
    let root = root.to_path_buf();
    std::thread::scope(|ts| {
        ts.spawn(move || {
            rayon::scope(|s| visit(root, tx, cancel, s));
        });
        for batch in rx {
            for item in batch {
                on_item(item);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_all_files_and_skips_links() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..50 {
            let p = d.path().join(format!("a/b{}/c", i % 7));
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join(format!("f{i}")), vec![0u8; i]).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.path().join("a"), d.path().join("loop")).unwrap();
        let (mut n, mut total, mut links) = (0, 0u64, 0);
        walk(d.path(), &AtomicBool::new(false), |it| match it {
            Item::File { size, .. } => {
                n += 1;
                total += size;
            }
            Item::Link => links += 1,
            Item::Error => {}
        });
        assert_eq!(n, 50);
        assert_eq!(total, (0..50).sum::<usize>() as u64);
        #[cfg(unix)]
        assert_eq!(links, 1);
        let _ = links;
    }
}
