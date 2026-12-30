//! Trang Tệp cứng đầu: chẩn đoán vì sao một tệp hay thư mục anh chọn không xóa được
//! (bị tiến trình giữ, chỉ đọc, đường dẫn quá dài, vùng cấm), và các cách xóa theo thứ tự
//! an toàn: chuyển vào thùng rác, bỏ chỉ đọc rồi chuyển vào thùng rác, hẹn xóa khi khởi động lại,
//! xóa hẳn bằng đường dẫn đầy đủ (chỉ cho đường dẫn quá dài).
//!
//! Vùng cấm luôn thắng, trừ thư mục dữ liệu người dùng (như khi chuyển tệp vào thùng rác ở
//! trang Phân tích ổ đĩa), vì đây là tệp anh tự chọn.

use pcgx_core::protect::{ProtectReason, Protector};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Số tệp tối đa trong một thư mục được đem đi chẩn đoán.
const MAX_FILES: usize = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct Holder {
    pub pid: u32,
    pub name: String,
    /// app, service, other
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnosis {
    pub path: String,
    pub exists: bool,
    pub is_dir: bool,
    pub size: u64,
    pub file_count: u64,
    /// Lý do vùng cấm nếu không được xóa.
    pub protected: Option<String>,
    pub read_only: bool,
    pub long_path: bool,
    pub holders: Vec<Holder>,
    /// Đã kiểm hết tệp bên trong chưa (thư mục quá lớn thì chỉ kiểm một phần).
    pub complete: bool,
    pub notes: Vec<String>,
}

fn allowed(prot: &Protector, p: &Path) -> Result<(), String> {
    match prot.check(p) {
        None | Some(ProtectReason::UserData) => Ok(()),
        Some(r) => Err(r.label().to_string()),
    }
}

fn collect(path: &Path, prot: &Protector, d: &mut Diagnosis, files: &mut Vec<PathBuf>) {
    for e in jwalk_lite(path) {
        if files.len() >= MAX_FILES {
            d.complete = false;
            break;
        }
        let Ok(md) = std::fs::symlink_metadata(&e) else { continue };
        if md.file_type().is_symlink() {
            continue;
        }
        if let Err(r) = allowed(prot, &e) {
            if d.protected.is_none() {
                d.protected = Some(format!("{r}: {}", e.display()));
            }
        }
        if md.is_file() {
            d.size += md.len();
            d.file_count += 1;
            if md.permissions().readonly() {
                d.read_only = true;
            }
            if e.as_os_str().len() >= 260 {
                d.long_path = true;
            }
            files.push(e);
        }
    }
}

/// Duyệt thư mục không đi theo liên kết.
fn jwalk_lite(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && !ft.is_symlink() {
                stack.push(p.clone());
            }
            out.push(p);
            if out.len() > MAX_FILES * 4 {
                return out;
            }
        }
    }
    out
}

pub fn diagnose(path: &str, prot: &Protector) -> Diagnosis {
    let p = PathBuf::from(path);
    let mut d = Diagnosis {
        path: path.to_string(),
        exists: false,
        is_dir: false,
        size: 0,
        file_count: 0,
        protected: None,
        read_only: false,
        long_path: path.len() >= 260,
        holders: vec![],
        complete: true,
        notes: vec![],
    };
    let Ok(md) = std::fs::symlink_metadata(&p) else { return d };
    d.exists = true;
    if md.file_type().is_symlink() {
        d.protected = Some("Đây là liên kết, PCGX Cleaner không xóa liên kết".into());
        return d;
    }
    if let Err(r) = allowed(prot, &p) {
        d.protected = Some(r);
    }
    let mut files = vec![];
    if md.is_dir() {
        d.is_dir = true;
        collect(&p, prot, &mut d, &mut files);
    } else {
        d.size = md.len();
        d.file_count = 1;
        d.read_only = md.permissions().readonly();
        files.push(p.clone());
    }
    if d.protected.is_some() {
        return d;
    }
    match holders(&files) {
        Ok(h) => d.holders = h,
        Err(e) => d.notes.push(format!("Không kiểm được tiến trình đang giữ tệp: {e}")),
    }
    if !d.complete {
        d.notes.push(format!("Thư mục lớn, mới kiểm {MAX_FILES} tệp đầu tiên."));
    }
    d
}

/// Cách xóa anh chọn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Trash,
    ClearReadOnlyThenTrash,
    OnReboot,
    DeleteLongPath,
}

impl Method {
    pub fn parse(s: &str) -> Option<Method> {
        Some(match s {
            "trash" => Method::Trash,
            "readonly_trash" => Method::ClearReadOnlyThenTrash,
            "reboot" => Method::OnReboot,
            "long_delete" => Method::DeleteLongPath,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Method::Trash => "chuyển vào thùng rác",
            Method::ClearReadOnlyThenTrash => "bỏ chỉ đọc rồi chuyển vào thùng rác",
            Method::OnReboot => "hẹn xóa khi khởi động lại",
            Method::DeleteLongPath => "xóa hẳn bằng đường dẫn đầy đủ",
        }
    }
}

/// Thực hiện cách xóa đã chọn. Kiểm lại vùng cấm ngay trước khi làm.
pub fn remove(path: &str, method: Method, prot: &Protector, elevated: bool) -> Result<String, String> {
    let d = diagnose(path, prot);
    if !d.exists {
        return Err("Tệp hoặc thư mục không còn tồn tại.".into());
    }
    if let Some(r) = &d.protected {
        return Err(format!("Không xóa được vì thuộc vùng cấm ({r})."));
    }
    let p = PathBuf::from(path);
    match method {
        Method::Trash => trash::delete(&p).map_err(|e| format!("Không chuyển được vào thùng rác: {e}"))?,
        Method::ClearReadOnlyThenTrash => {
            clear_readonly(&p, d.is_dir)?;
            trash::delete(&p).map_err(|e| format!("Đã bỏ chỉ đọc nhưng vẫn không chuyển được: {e}"))?
        }
        Method::OnReboot => {
            if !cfg!(windows) {
                return Err("Hẹn xóa khi khởi động lại chỉ có trên Windows.".into());
            }
            if !elevated {
                return Err("Cần mở lại PCGX Cleaner với quyền quản trị để hẹn xóa khi khởi động lại.".into());
            }
            schedule_reboot_delete(&p, d.is_dir)?
        }
        Method::DeleteLongPath => {
            if !d.long_path {
                return Err("Cách này chỉ dành cho đường dẫn quá dài. Tệp này dùng cách chuyển vào thùng rác.".into());
            }
            delete_long(&p, d.is_dir)?
        }
    }
    Ok(format!("Đã {}: {}", method.label(), path))
}

fn clear_readonly(p: &Path, is_dir: bool) -> Result<(), String> {
    let list = if is_dir { jwalk_lite(p) } else { vec![p.to_path_buf()] };
    for f in list.iter().chain(std::iter::once(&p.to_path_buf())) {
        if let Ok(md) = std::fs::symlink_metadata(f) {
            if md.file_type().is_symlink() {
                continue;
            }
            let mut perm = md.permissions();
            if perm.readonly() {
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                std::fs::set_permissions(f, perm).map_err(|e| format!("Không bỏ được chỉ đọc ở {}: {e}", f.display()))?;
            }
        }
    }
    Ok(())
}

fn schedule_reboot_delete(p: &Path, is_dir: bool) -> Result<(), String> {
    // Thư mục: hẹn xóa từng tệp trước, rồi thư mục từ sâu ra ngoài.
    let mut list = if is_dir { jwalk_lite(p) } else { vec![] };
    list.sort_by_key(|x| std::cmp::Reverse(x.components().count()));
    list.push(p.to_path_buf());
    for f in list {
        pcgx_core::admin::delete_on_reboot(&f).map_err(|e| format!("Không hẹn được với {}: {e}", f.display()))?;
    }
    Ok(())
}

#[cfg(windows)]
fn long_form(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if s.starts_with(r"\\?\") {
        return p.to_path_buf();
    }
    if let Some(rest) = s.strip_prefix(r"\\") {
        return PathBuf::from(format!(r"\\?\UNC\{rest}"));
    }
    PathBuf::from(format!(r"\\?\{s}"))
}

#[cfg(not(windows))]
fn long_form(p: &Path) -> PathBuf {
    p.to_path_buf()
}

fn delete_long(p: &Path, is_dir: bool) -> Result<(), String> {
    let lp = long_form(p);
    let r = if is_dir { std::fs::remove_dir_all(&lp) } else { std::fs::remove_file(&lp) };
    r.map_err(|e| format!("Không xóa được: {e}"))
}

/// Tiến trình đang giữ các tệp. Windows dùng Restart Manager, macOS dùng lsof.
#[cfg(windows)]
#[allow(non_upper_case_globals)]
pub fn holders(files: &[PathBuf]) -> Result<Vec<Holder>, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
    use windows_sys::Win32::System::RestartManager::*;
    if files.is_empty() {
        return Ok(vec![]);
    }
    let mut session: u32 = 0;
    let mut key = [0u16; (CCH_RM_SESSION_KEY + 1) as usize];
    let rc = unsafe { RmStartSession(&mut session, 0, key.as_mut_ptr()) };
    if rc != 0 {
        return Err(format!("RmStartSession lỗi {rc}"));
    }
    let wide: Vec<Vec<u16>> = files.iter().map(|f| f.as_os_str().encode_wide().chain(std::iter::once(0)).collect()).collect();
    let ptrs: Vec<*const u16> = wide.iter().map(|w| w.as_ptr()).collect();
    let mut out = vec![];
    let res = (|| {
        let rc = unsafe { RmRegisterResources(session, ptrs.len() as u32, ptrs.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()) };
        if rc != 0 {
            return Err(format!("RmRegisterResources lỗi {rc}"));
        }
        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reasons: u32 = 0;
        let mut buf: Vec<RM_PROCESS_INFO> = Vec::new();
        for _ in 0..3 {
            count = buf.len() as u32;
            let rc = unsafe { RmGetList(session, &mut needed, &mut count, if buf.is_empty() { std::ptr::null_mut() } else { buf.as_mut_ptr() }, &mut reasons) };
            if rc == 0 {
                break;
            }
            if rc == ERROR_MORE_DATA {
                buf = vec![unsafe { std::mem::zeroed() }; needed as usize + 4];
                continue;
            }
            return Err(format!("RmGetList lỗi {rc}"));
        }
        for i in buf.iter().take(count as usize) {
            let name_end = i.strAppName.iter().position(|&c| c == 0).unwrap_or(i.strAppName.len());
            let kind = match i.ApplicationType {
                RmService => "service",
                RmMainWindow | 2 => "app",
                _ => "other",
            };
            out.push(Holder { pid: i.Process.dwProcessId, name: String::from_utf16_lossy(&i.strAppName[..name_end]), kind: kind.into() });
        }
        Ok(())
    })();
    unsafe { RmEndSession(session) };
    res.map(|_| out)
}

#[cfg(target_os = "macos")]
pub fn holders(files: &[PathBuf]) -> Result<Vec<Holder>, String> {
    if files.is_empty() {
        return Ok(vec![]);
    }
    let mut out: Vec<Holder> = vec![];
    for chunk in files.chunks(200) {
        let o = std::process::Command::new("/usr/sbin/lsof").arg("-F").arg("pc").arg("--").args(chunk).output().map_err(|e| e.to_string())?;
        // lsof trả mã 1 khi không có tiến trình nào mở các tệp này.
        let txt = String::from_utf8_lossy(&o.stdout);
        let mut pid: Option<u32> = None;
        for line in txt.lines() {
            if let Some(v) = line.strip_prefix('p') {
                pid = v.parse().ok();
            } else if let (Some(v), Some(p)) = (line.strip_prefix('c'), pid) {
                if !out.iter().any(|h| h.pid == p) {
                    out.push(Holder { pid: p, name: v.to_string(), kind: "app".into() });
                }
            }
        }
    }
    Ok(out)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn holders(_files: &[PathBuf]) -> Result<Vec<Holder>, String> {
    Ok(vec![])
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgx_core::env::Env;
    use pcgx_core::protect::ProtectSpec;

    #[test]
    fn diagnose_and_trash_refusal_for_protected() {
        let d = tempfile::tempdir().unwrap();
        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec { roots: vec!["~/sys".into()], dir_names: vec!["adobe premiere pro auto-save".into()], ..Default::default() };
        let prot = Protector::from_spec(&spec, &env);
        let sys = d.path().join("sys/a.bin");
        std::fs::create_dir_all(sys.parent().unwrap()).unwrap();
        std::fs::write(&sys, b"x").unwrap();
        let proj = d.path().join("proj");
        std::fs::create_dir_all(proj.join("Adobe Premiere Pro Auto-Save")).unwrap();
        std::fs::write(proj.join("Adobe Premiere Pro Auto-Save/a.prproj"), b"x").unwrap();
        std::fs::write(proj.join("ro.txt"), b"abc").unwrap();
        let mut perm = std::fs::metadata(proj.join("ro.txt")).unwrap().permissions();
        perm.set_readonly(true);
        std::fs::set_permissions(proj.join("ro.txt"), perm).unwrap();

        let a = diagnose(&sys.to_string_lossy(), &prot);
        assert!(a.protected.is_some());
        assert!(remove(&sys.to_string_lossy(), Method::DeleteLongPath, &prot, true).is_err());
        assert!(sys.exists());

        let b = diagnose(&proj.to_string_lossy(), &prot);
        assert!(b.is_dir && b.read_only);
        assert!(b.protected.is_some(), "thư mục chứa tệp tự lưu thì không xóa cả thư mục");
        assert!(remove(&proj.to_string_lossy(), Method::DeleteLongPath, &prot, true).is_err());

        let c = diagnose(&proj.join("ro.txt").to_string_lossy(), &prot);
        assert!(c.read_only && c.protected.is_none());
        // Không phải đường dẫn dài thì không được xóa hẳn.
        assert!(remove(&proj.join("ro.txt").to_string_lossy(), Method::DeleteLongPath, &prot, true).is_err());
        assert!(proj.join("ro.txt").exists());
    }
}
