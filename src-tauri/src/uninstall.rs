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

#[cfg(not(any(windows, target_os = "macos")))]
pub fn list() -> AppsList {
    AppsList { supported: false, ..Default::default() }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn launch(_id: &str) -> Result<InstalledApp, String> {
    Err("Hệ điều hành này chưa được hỗ trợ.".into())
}

#[cfg(not(windows))]
pub fn open_store_settings() -> Result<(), String> {
    Err("Chỉ có trên Windows.".into())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn leftovers(_a: &InstalledApp, _prot: &pcgx_core::Protector) -> LeftoverReport {
    LeftoverReport::default()
}

#[cfg(windows)]
pub use win::{launch, leftovers, list, open_store_settings};

#[cfg(target_os = "macos")]
pub use mac::{launch, leftovers, list};

/// macOS: gỡ là chuyển gói .app vào Thùng rác (ứng dụng phải đã đóng). Ứng dụng nằm trong thư mục con
/// có trình gỡ riêng thì chỉ mở trình gỡ đó. Phần còn sót tìm theo mã định danh gói trong ~/Library.
#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use pcgx_core::uninstall::{leftovers_mac, mac_bundle_removable};
    use std::path::{Path, PathBuf};

    fn home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    }

    fn info(bundle: &Path) -> Option<InstalledApp> {
        let v: plist::Value = plist::from_file(bundle.join("Contents/Info.plist")).ok()?;
        let d = v.as_dictionary()?;
        let get = |k: &str| d.get(k).and_then(|x| x.as_string()).unwrap_or("").to_string();
        let stem = bundle.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let name = [get("CFBundleDisplayName"), get("CFBundleName"), stem].into_iter().find(|n| !n.trim().is_empty()).unwrap_or_default();
        let bundle_id = get("CFBundleIdentifier");
        let date = std::fs::metadata(bundle)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| ymd(d.as_secs() as i64))
            .unwrap_or_default();
        let parent = bundle.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let nested = parent != Path::new("/Applications") && parent != home().join("Applications");
        // Thư mục con có trình gỡ riêng (thường là bộ phần mềm lớn): dùng trình gỡ đó.
        let uninstaller = if nested {
            std::fs::read_dir(&parent).ok().and_then(|rd| {
                rd.flatten().map(|e| e.path()).find(|p| {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    n.ends_with(".app") && (n.contains("uninstall") || n.contains("gỡ"))
                })
            })
        } else {
            None
        };
        Some(InstalledApp {
            id: bundle.to_string_lossy().into_owned(),
            name,
            publisher: String::new(),
            version: get("CFBundleShortVersionString"),
            install_date: date,
            size: 0,
            install_location: bundle.to_string_lossy().into_owned(),
            uninstall: uninstaller.as_ref().map(|u| u.to_string_lossy().into_owned()).unwrap_or_else(|| bundle.to_string_lossy().into_owned()),
            scope: if bundle.starts_with(home()) { "user".into() } else { "machine".into() },
            no_remove: bundle_id.to_lowercase().starts_with("com.apple.") || (nested && uninstaller.is_none()),
            bundle_id,
            system_component: false,
            is_update: false,
        })
    }

    fn ymd(secs: i64) -> String {
        // Đổi giây sang ngày theo lịch Gregory (UTC), đủ cho cột Ngày cài.
        let days = secs.div_euclid(86_400);
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}{m:02}{d:02}")
    }

    fn bundles() -> Vec<PathBuf> {
        let mut out = vec![];
        for root in [PathBuf::from("/Applications"), home().join("Applications")] {
            let Ok(rd) = std::fs::read_dir(&root) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let is_app = p.extension().and_then(|x| x.to_str()) == Some("app");
                if is_app {
                    out.push(p);
                } else if e.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                    if let Ok(sub) = std::fs::read_dir(&p) {
                        out.extend(sub.flatten().map(|s| s.path()).filter(|s| s.extension().and_then(|x| x.to_str()) == Some("app")));
                    }
                }
            }
        }
        out
    }

    fn size_of(p: &Path) -> u64 {
        let mut total = 0;
        let mut stack = vec![p.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    stack.push(e.path());
                } else if ft.is_file() {
                    total += e.metadata().map(|m| m.len()).unwrap_or(0);
                }
            }
        }
        total
    }

    pub fn list() -> AppsList {
        let mut apps: Vec<InstalledApp> = bundles().iter().filter_map(|b| info(b)).collect();
        // Đo dung lượng song song, mỗi luồng một phần danh sách.
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let chunk = apps.len().div_ceil(n).max(1);
        std::thread::scope(|sc| {
            for part in apps.chunks_mut(chunk) {
                sc.spawn(move || {
                    for a in part {
                        a.size = size_of(Path::new(&a.install_location));
                    }
                });
            }
        });
        apps.retain(|a| !a.bundle_id.to_lowercase().starts_with("com.apple."));
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        AppsList {
            supported: true,
            apps,
            notes: vec!["Ứng dụng của Apple không có trong danh sách. Ứng dụng nằm trong thư mục con và có trình gỡ riêng thì app mở trình gỡ đó.".into()],
        }
    }

    fn is_running(bundle: &Path) -> bool {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        sys.processes().values().any(|p| p.exe().map(|e| e.starts_with(bundle)).unwrap_or(false))
    }

    pub fn launch(id: &str) -> Result<InstalledApp, String> {
        let bundle = PathBuf::from(id);
        if !bundles().contains(&bundle) {
            return Err("Không còn thấy ứng dụng này trong thư mục Applications.".into());
        }
        let a = info(&bundle).ok_or("Không đọc được thông tin ứng dụng.")?;
        if a.uninstall != a.install_location {
            // Có trình gỡ riêng: mở nó, anh làm theo các bước của nó.
            std::process::Command::new("/usr/bin/open").arg(&a.uninstall).status().map_err(|e| e.to_string())?;
            remember_launch(&a);
            return Ok(a);
        }
        if a.no_remove {
            return Err("Ứng dụng này nằm trong thư mục con và không có trình gỡ riêng, hoặc là ứng dụng của Apple. PCGX Cleaner không gỡ.".into());
        }
        mac_bundle_removable(&bundle, &a.bundle_id, &home())?;
        if is_running(&bundle) {
            return Err(format!("{} đang mở. Anh thoát ứng dụng (hoặc đóng ở trang Ứng dụng chạy ngầm) rồi bấm Gỡ lại.", a.name));
        }
        trash::delete(&bundle).map_err(|e| format!("Chưa chuyển được vào Thùng rác: {e}"))?;
        remember_launch(&a);
        Ok(a)
    }

    pub fn leftovers(a: &InstalledApp, prot: &pcgx_core::Protector) -> LeftoverReport {
        if Path::new(&a.install_location).exists() {
            return LeftoverReport { still_installed: true, ..Default::default() };
        }
        let others: Vec<InstalledApp> = bundles().iter().filter_map(|b| info(b)).collect();
        let items = leftovers_mac(a, &home().join("Library"), &others, prot);
        remember_found(&items);
        LeftoverReport { still_installed: false, items, registry: vec![] }
    }
}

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
