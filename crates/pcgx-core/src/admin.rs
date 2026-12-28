//! Phần lõi của các tác vụ cần quyền quản trị (giai đoạn 4).
//!
//! Phần gọi dịch vụ và công cụ của Windows (dừng Windows Update, DISM, cleanmgr)
//! nằm ở ứng dụng. Lõi chỉ giữ phần xóa tệp, để kiểm thử được trên mọi hệ điều hành.

use crate::fastwalk::{walk, Item};
use crate::fsmeta::{skip_kind};
use crate::history::{Action, JournalEntry};
use crate::protect::Protector;
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Default, Serialize)]
pub struct DirCleanResult {
    pub deleted_count: u64,
    pub deleted_size: u64,
    /// Tệp đang bị mở hoặc thiếu quyền.
    pub locked: u64,
    pub failed: u64,
    /// Tệp thuộc vùng cấm hoặc là liên kết, không đụng tới.
    pub skipped: u64,
    pub cancelled: bool,
    #[serde(skip)]
    pub entries: Vec<JournalEntry>,
}

fn is_locked(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied || (cfg!(windows) && matches!(e.raw_os_error(), Some(32) | Some(33)))
}

/// Xóa mọi tệp bên trong `dir`, giữ lại chính thư mục `dir`.
/// Không đi theo liên kết, không xóa tệp vùng cấm, xóa thư mục con rỗng sau cùng.
pub fn clear_dir_contents(dir: &Path, prot: &Protector, rule_id: &str, cancel: &AtomicBool) -> io::Result<DirCleanResult> {
    let md = fs::symlink_metadata(dir)?;
    if !md.is_dir() || skip_kind(&md).is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Thư mục gốc là liên kết hoặc không phải thư mục"));
    }
    let mut r = DirCleanResult::default();
    let mut dirs: Vec<PathBuf> = vec![];
    collect(dir, prot, rule_id, cancel, &mut r, &mut dirs);
    if !r.cancelled {
        dirs.sort_by(|a, b| b.components().count().cmp(&a.components().count()));
        for d in dirs {
            if prot.check(&d).is_none() {
                let _ = fs::remove_dir(&d); // chỉ thành công khi thư mục rỗng
            }
        }
    }
    Ok(r)
}

fn collect(dir: &Path, prot: &Protector, rule_id: &str, cancel: &AtomicBool, r: &mut DirCleanResult, dirs: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        r.failed += 1;
        return;
    };
    for ent in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            r.cancelled = true;
            return;
        }
        let path = ent.path();
        let Ok(md) = fs::symlink_metadata(&path) else {
            r.failed += 1;
            continue;
        };
        if skip_kind(&md).is_some() || prot.check(&path).is_some() {
            r.skipped += 1;
            continue;
        }
        if md.is_dir() {
            collect(&path, prot, rule_id, cancel, r, dirs);
            dirs.push(path);
        } else if md.is_file() {
            let size = md.len();
            match fs::remove_file(&path) {
                Ok(()) => {
                    r.deleted_count += 1;
                    r.deleted_size += size;
                    r.entries.push(JournalEntry {
                        rule_id: rule_id.to_string(),
                        path: path.to_string_lossy().into_owned(),
                        size,
                        action: Action::Deleted,
                        restored: false,
                        purged: false,
                    });
                }
                Err(e) if is_locked(&e) => r.locked += 1,
                Err(_) => r.failed += 1,
            }
        }
    }
}

/// Tổng dung lượng và số tệp của một thư mục (không đi theo liên kết).
pub fn dir_size(dir: &Path, cancel: &AtomicBool) -> (u64, u64) {
    let mut size = 0u64;
    let mut files = 0u64;
    if fs::symlink_metadata(dir).map(|m| !m.is_dir() || skip_kind(&m).is_some()).unwrap_or(true) {
        return (0, 0);
    }
    walk(dir, cancel, |item| {
        if let Item::File { size: s, .. } = item {
            size += s;
            files += 1;
        }
    });
    (size, files)
}

/// Hẹn Windows xóa tệp ở lần khởi động lại tới (cần quyền quản trị).
#[cfg(windows)]
pub fn delete_on_reboot(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let ok = unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn delete_on_reboot(_path: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Chỉ có trên Windows"))
}
