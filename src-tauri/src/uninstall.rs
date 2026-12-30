//! Trang Gỡ phần mềm. Windows: đọc các khóa Uninstall, chạy đúng trình gỡ của phần mềm
//! (không chạy im lặng), rồi tìm phần còn sót. Phần lọc và tìm phần còn sót nằm ở lõi.

use pcgx_core::uninstall::{InstalledApp, Leftover};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Default)]
pub struct AppsList {
    pub supported: bool,
    pub apps: Vec<InstalledApp>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct LeftoverReport {
    /// Phần mềm còn trong danh sách đã cài không (trình gỡ chưa xong hoặc anh đã hủy).
    pub still_installed: bool,
    pub items: Vec<Leftover>,
    /// Khóa sổ đăng ký còn sót: chỉ liệt kê, không xóa.
    pub registry: Vec<String>,
}

/// Bản ghi của phần mềm lúc bấm Gỡ, để tìm phần còn sót sau khi mục đã biến khỏi sổ đăng ký.
static LAUNCHED: Mutex<Option<HashMap<String, InstalledApp>>> = Mutex::new(None);
/// Các đường dẫn phần còn sót mà app đã tìm thấy: chỉ những đường dẫn này được chuyển vào thùng rác.
static FOUND: Mutex<Option<HashSet<String>>> = Mutex::new(None);

#[allow(dead_code)]
pub fn remember_launch(a: &InstalledApp) {
    LAUNCHED.lock().unwrap().get_or_insert_with(HashMap::new).insert(a.id.clone(), a.clone());
}

pub fn launched(id: &str) -> Option<InstalledApp> {
    LAUNCHED.lock().unwrap().as_ref().and_then(|m| m.get(id).cloned())
}

#[allow(dead_code)]
pub fn remember_found(items: &[Leftover]) {
    let mut g = FOUND.lock().unwrap();
    let s = g.get_or_insert_with(HashSet::new);
    for i in items.iter().filter(|i| i.removable) {
        s.insert(i.path.clone());
    }
}

pub fn was_found(path: &str) -> bool {
    FOUND.lock().unwrap().as_ref().map(|s| s.contains(path)).unwrap_or(false)
}

#[cfg(not(windows))]
pub fn list() -> AppsList {
    AppsList { supported: false, ..Default::default() }
}

#[cfg(not(windows))]
pub fn launch(_id: &str) -> Result<InstalledApp, String> {
    Err("Hệ điều hành này chưa được hỗ trợ.".into())
}

#[cfg(not(windows))]
pub fn open_store_settings() -> Result<(), String> {
    Err("Chỉ có trên Windows.".into())
}

#[cfg(not(windows))]
pub fn leftovers(_a: &InstalledApp, _prot: &pcgx_core::Protector) -> LeftoverReport {
    LeftoverReport::default()
}

#[cfg(windows)]
pub use win::{launch, leftovers, list, open_store_settings};

#[cfg(windows)]
mod win {
    use super::*;
    use pcgx_core::startup::exe_from_command;
    use pcgx_core::uninstall::{leftovers_windows, visible};
    use std::path::PathBuf;
    use winreg::enums::*;
    use winreg::RegKey;

    const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINST32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    fn sources() -> [(&'static str, RegKey, &'static str, &'static str); 3] {
        [
            ("hklm", RegKey::predef(HKEY_LOCAL_MACHINE), UNINST, "machine"),
            ("hklm32", RegKey::predef(HKEY_LOCAL_MACHINE), UNINST32, "machine"),
            ("hkcu", RegKey::predef(HKEY_CURRENT_USER), UNINST, "user"),
        ]
    }

    fn read_entry(src: &str, scope: &str, key: &RegKey, sub: &str) -> Option<InstalledApp> {
        let k = key.open_subkey_with_flags(sub, KEY_READ).ok()?;
        let s = |n: &str| k.get_value::<String, _>(n).unwrap_or_default().trim().to_string();
        let d = |n: &str| k.get_value::<u32, _>(n).unwrap_or(0);
        let release = s("ReleaseType").to_lowercase();
        let uninstall = {
            let u = s("UninstallString");
            if u.is_empty() { s("QuietUninstallString") } else { u }
        };
        Some(InstalledApp {
            id: format!("{src}|{sub}"),
            name: s("DisplayName"),
            publisher: s("Publisher"),
            version: s("DisplayVersion"),
            install_date: s("InstallDate"),
            size: d("EstimatedSize") as u64 * 1024,
            install_location: s("InstallLocation"),
            uninstall,
            scope: scope.into(),
            bundle_id: String::new(),
            system_component: d("SystemComponent") == 1,
            is_update: !s("ParentKeyName").is_empty() || release.contains("update") || release.contains("hotfix"),
            no_remove: d("NoRemove") == 1,
        })
    }

    fn all_entries() -> Vec<InstalledApp> {
        let mut out = vec![];
        for (src, root, path, scope) in sources() {
            let Ok(key) = root.open_subkey_with_flags(path, KEY_READ) else { continue };
            for sub in key.enum_keys().flatten() {
                if let Some(a) = read_entry(src, scope, &key, &sub) {
                    out.push(a);
                }
            }
        }
        out
    }

    pub fn list() -> AppsList {
        let mut seen = HashSet::new();
        let mut apps: Vec<InstalledApp> = all_entries()
            .into_iter()
            .filter(visible)
            .filter(|a| seen.insert(format!("{}|{}", a.name.to_lowercase(), a.version)))
            .collect();
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        AppsList {
            supported: true,
            apps,
            notes: vec!["Ứng dụng tải từ Microsoft Store không nằm trong danh sách này. Bấm Mở Settings > Apps để gỡ chúng.".into()],
        }
    }

    fn find(id: &str) -> Option<InstalledApp> {
        let (src, sub) = id.split_once('|')?;
        sources().into_iter().find(|(s, ..)| *s == src).and_then(|(src, root, path, scope)| {
            let key = root.open_subkey_with_flags(path, KEY_READ).ok()?;
            read_entry(src, scope, &key, sub)
        })
    }

    /// Chạy trình gỡ đúng như Settings > Apps: lấy UninstallString từ sổ đăng ký (không nhận từ giao diện),
    /// mở bằng ShellExecute để Windows tự hỏi quyền quản trị khi trình gỡ cần.
    pub fn launch(id: &str) -> Result<InstalledApp, String> {
        let a = find(id).ok_or("Không còn thấy phần mềm này trong danh sách đã cài.")?;
        if !visible(&a) {
            return Err("Mục này là thành phần hệ thống hoặc bản cập nhật, PCGX Cleaner không gỡ.".into());
        }
        if a.no_remove {
            return Err("Nhà phát hành đánh dấu phần mềm này không gỡ được từ danh sách. Anh gỡ bằng trình riêng của nó nếu có.".into());
        }
        let cmd = a.uninstall.trim();
        let exe = exe_from_command(cmd);
        if exe.is_empty() {
            return Err("Không đọc được lệnh gỡ của phần mềm này.".into());
        }
        let skip = if cmd.starts_with('"') { exe.len() + 2 } else { exe.len() };
        let mut rest = cmd.get(skip..).unwrap_or("").trim().to_string();
        let lower = exe.to_lowercase();
        let is_msi = lower.ends_with("msiexec.exe") || lower.ends_with("msiexec");
        if is_msi && rest.is_ascii() {
            // MsiExec /I{mã} mở hộp sửa chữa; /X{mã} là gỡ, Windows vẫn hỏi lại trước khi gỡ.
            let up = rest.to_uppercase();
            if let Some(i) = up.find("/I{").or_else(|| up.find("/I {")) {
                rest.replace_range(i..i + 2, "/X");
            }
        }
        let exe_path = if is_msi {
            // Dùng đúng msiexec của Windows, không dùng bản khác cùng tên.
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
            PathBuf::from(windir).join("System32").join("msiexec.exe")
        } else {
            PathBuf::from(&exe)
        };
        if !is_msi && !exe_path.is_file() {
            return Err(format!("Không thấy trình gỡ ở {}. Có thể phần mềm đã bị xóa tay; anh gỡ mục này trong Settings > Apps.", exe_path.display()));
        }
        shell_open(&exe_path, &rest)?;
        remember_launch(&a);
        Ok(a)
    }

    fn shell_open(file: &std::path::Path, params: &str) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let verb = wide(std::ffi::OsStr::new("open"));
        let f = wide(file.as_os_str());
        let p = wide(std::ffi::OsStr::new(params));
        let h = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), f.as_ptr(), if params.is_empty() { std::ptr::null() } else { p.as_ptr() }, std::ptr::null(), SW_SHOWNORMAL) };
        if (h as isize) <= 32 {
            return Err("Chưa mở được trình gỡ (có thể anh đã bấm No ở hộp thoại của Windows).".into());
        }
        Ok(())
    }

    pub fn open_store_settings() -> Result<(), String> {
        shell_open(std::path::Path::new("ms-settings:appsfeatures"), "")
    }

    pub fn leftovers(a: &InstalledApp, prot: &pcgx_core::Protector) -> LeftoverReport {
        let still = find(&a.id).is_some();
        if still {
            return LeftoverReport { still_installed: true, ..Default::default() };
        }
        let env = |n: &str| std::env::var(n).ok().map(PathBuf::from);
        let roots: Vec<PathBuf> = [env("APPDATA"), env("LOCALAPPDATA"), env("LOCALAPPDATA").map(|p| p.join("Programs")), env("PROGRAMDATA")]
            .into_iter()
            .flatten()
            .collect();
        let others: Vec<InstalledApp> = all_entries().into_iter().filter(|o| !o.name.is_empty()).collect();
        let items = leftovers_windows(a, &roots, &others, prot);
        remember_found(&items);
        let mut registry = vec![];
        let name = a.name.trim();
        let publisher = a.publisher.trim();
        for (hive, label) in [(HKEY_CURRENT_USER, "HKCU"), (HKEY_LOCAL_MACHINE, "HKLM")] {
            let root = RegKey::predef(hive);
            let mut paths = vec![format!(r"Software\{name}")];
            if !publisher.is_empty() {
                paths.push(format!(r"Software\{publisher}\{name}"));
            }
            for p in paths {
                if !name.is_empty() && root.open_subkey_with_flags(&p, KEY_READ).is_ok() {
                    registry.push(format!(r"{label}\{p}"));
                }
            }
        }
        LeftoverReport { still_installed: false, items, registry }
    }
}
