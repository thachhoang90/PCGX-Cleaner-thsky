//! Thùng rác của từng ổ. Windows: Recycle Bin của mỗi ổ qua SHQueryRecycleBinW và SHEmptyRecycleBinW.
//! macOS: ~/.Trash và .Trashes/<uid> của từng ổ gắn ngoài. Dọn thùng rác là xóa hẳn, nên giao diện hỏi trước.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Bin {
    /// Gốc ổ (Windows) hoặc đường dẫn thư mục thùng rác (macOS).
    pub root: String,
    pub label: String,
    pub size: u64,
    pub items: u64,
    /// Đọc được không (macOS có thể cần Full Disk Access).
    pub readable: bool,
}

#[cfg(windows)]
pub fn list() -> Vec<Bin> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    for d in disks.list() {
        let root = d.mount_point().to_string_lossy().into_owned();
        if !seen.insert(root.to_lowercase()) || d.total_space() == 0 {
            continue;
        }
        let w: Vec<u16> = std::ffi::OsStr::new(&root).encode_wide().chain(std::iter::once(0)).collect();
        let mut info: SHQUERYRBINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHQUERYRBINFO>() as u32;
        let hr = unsafe { SHQueryRecycleBinW(w.as_ptr(), &mut info) };
        out.push(Bin {
            label: format!("Recycle Bin ổ {}", root.trim_end_matches('\\')),
            root,
            size: if hr == 0 { info.i64Size.max(0) as u64 } else { 0 },
            items: if hr == 0 { info.i64NumItems.max(0) as u64 } else { 0 },
            readable: hr == 0,
        });
    }
    out
}

#[cfg(windows)]
pub fn empty(root: &str) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
    if !list().iter().any(|b| b.root == root) {
        return Err("Không thấy ổ này.".into());
    }
    let w: Vec<u16> = std::ffi::OsStr::new(root).encode_wide().chain(std::iter::once(0)).collect();
    // App đã hỏi anh ở hộp thoại riêng nên không để Windows hỏi lại.
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), w.as_ptr(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    // S_OK, hoặc thùng rác vốn trống (một số bản Windows trả mã lỗi khi không có gì để dọn).
    if hr == 0 || list().iter().any(|b| b.root == root && b.items == 0) {
        Ok(())
    } else {
        Err(format!("Windows chưa dọn được thùng rác (mã 0x{:08X}).", hr as u32))
    }
}

#[cfg(target_os = "macos")]
fn trash_dirs() -> Vec<(std::path::PathBuf, String)> {
    let mut v = vec![];
    if let Some(h) = std::env::var_os("HOME") {
        v.push((std::path::PathBuf::from(h).join(".Trash"), "Thùng rác của ổ khởi động".to_string()));
    }
    let uid = unsafe { libc::getuid() };
    if let Ok(rd) = std::fs::read_dir("/Volumes") {
        for e in rd.flatten() {
            let p = e.path().join(".Trashes").join(uid.to_string());
            if p.is_dir() {
                v.push((p, format!("Thùng rác của ổ {}", e.file_name().to_string_lossy())));
            }
        }
    }
    v
}

#[cfg(target_os = "macos")]
pub fn list() -> Vec<Bin> {
    trash_dirs()
        .into_iter()
        .map(|(p, label)| {
            let (mut size, mut items, mut readable) = (0u64, 0u64, true);
            match std::fs::read_dir(&p) {
                Ok(rd) => {
                    for e in rd.flatten() {
                        if e.file_name() == ".DS_Store" {
                            continue;
                        }
                        items += 1;
                        let mut stack = vec![e.path()];
                        while let Some(x) = stack.pop() {
                            let Ok(md) = std::fs::symlink_metadata(&x) else { continue };
                            if md.is_dir() {
                                if let Ok(sub) = std::fs::read_dir(&x) {
                                    stack.extend(sub.flatten().map(|s| s.path()));
                                }
                            } else {
                                size += md.len();
                            }
                        }
                    }
                }
                Err(_) => readable = false,
            }
            Bin { root: p.to_string_lossy().into_owned(), label, size, items, readable }
        })
        .collect()
}

#[cfg(target_os = "macos")]
pub fn empty(root: &str) -> Result<(), String> {
    let dirs = trash_dirs();
    let Some((p, _)) = dirs.iter().find(|(p, _)| p.to_string_lossy() == root) else {
        return Err("Không thấy thùng rác này.".into());
    };
    let rd = std::fs::read_dir(p).map_err(|_| "Chưa đọc được thùng rác. Anh cấp Full Disk Access cho PCGX Cleaner (trang Tác vụ hệ thống) rồi thử lại.".to_string())?;
    let mut failed = 0;
    for e in rd.flatten() {
        let x = e.path();
        let r = match std::fs::symlink_metadata(&x) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&x),
            Ok(_) => std::fs::remove_file(&x),
            Err(e) => Err(e),
        };
        if r.is_err() {
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(format!("Còn {failed} mục chưa xóa được (có thể đang được dùng hoặc thiếu quyền)."));
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn list() -> Vec<Bin> {
    vec![]
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn empty(_root: &str) -> Result<(), String> {
    Err("Chưa hỗ trợ.".into())
}
