//! Gỡ phần mềm: lọc danh sách giống Settings > Apps và tìm phần còn sót sau khi trình gỡ
//! của phần mềm đã chạy. Phần đọc sổ đăng ký (Windows) và Info.plist (macOS) nằm ở app.
//!
//! Nguyên tắc tìm phần còn sót, theo thứ tự thận trọng:
//! - chỉ khớp đúng tên phần mềm (đã chuẩn hóa), không khớp gần đúng;
//! - không bao giờ lấy cả thư mục của nhà phát hành (Microsoft, Google, Adobe...);
//! - bỏ thư mục mà phần mềm khác còn cài đang dùng hoặc mang tên phần mềm khác;
//! - vùng cấm vẫn thắng: phần còn sót trong vùng cấm chỉ được liệt kê để anh biết.

use crate::protect::{ProtectReason, Protector};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InstalledApp {
    /// Nhận diện duy nhất: nguồn|khóa (Windows) hoặc đường dẫn gói .app (macOS).
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// yyyymmdd nếu có.
    pub install_date: String,
    /// Dung lượng ước tính, byte.
    pub size: u64,
    pub install_location: String,
    /// Dòng lệnh gỡ (Windows) hoặc đường dẫn gói .app (macOS).
    pub uninstall: String,
    /// user hoặc machine
    pub scope: String,
    /// Mã định danh gói (macOS), rỗng trên Windows.
    pub bundle_id: String,
    #[serde(default)]
    pub system_component: bool,
    #[serde(default)]
    pub is_update: bool,
    #[serde(default)]
    pub no_remove: bool,
}

/// Mục có hiện trong danh sách gỡ không (giống Settings > Apps).
pub fn visible(a: &InstalledApp) -> bool {
    !a.name.trim().is_empty() && !a.uninstall.trim().is_empty() && !a.system_component && !a.is_update
}

/// Tên đã chuẩn hóa để so: chữ thường, bỏ phiên bản, bỏ chú thích kiến trúc, chỉ giữ chữ và số.
pub fn norm_name(s: &str) -> String {
    let lower = s.to_lowercase().replace("64-bit", " ").replace("32-bit", " ");
    let mut words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == '-' || c == '_' || c == ',')
        .filter(|w| !w.is_empty())
        .collect();
    let noise = ["x64", "x86", "64-bit", "32-bit", "64bit", "32bit", "(x64)", "(x86)", "version", "ver", "v"];
    words.retain(|w| !noise.contains(w));
    // Bỏ các từ chỉ gồm số và dấu chấm ở cuối (số phiên bản), và chữ v đứng trước số.
    while let Some(last) = words.last() {
        let t = last.trim_start_matches('v');
        if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.') {
            words.pop();
        } else {
            break;
        }
    }
    words.join("").chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Thư mục chung, không bao giờ coi là phần còn sót dù tên trùng.
const SHARED: &[&str] = &[
    "microsoft", "google", "adobe", "apple", "intel", "nvidia", "amd", "packages", "programs", "temp", "common",
    "commonfiles", "windows", "mozilla", "oracle", "java", "python", "nodejs", "npm", "crashdumps", "cache",
    "caches", "logs", "preferences", "applicationsupport", "containers", "default", "user", "users", "app", "application",
];

#[derive(Debug, Clone, Serialize)]
pub struct Leftover {
    pub path: String,
    pub size: u64,
    pub files: u64,
    /// Được chuyển vào thùng rác không. Không thì có `reason`.
    pub removable: bool,
    pub reason: Option<String>,
}

fn dir_size(p: &Path) -> (u64, u64) {
    let md = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return (0, 0),
    };
    if md.is_file() {
        return (md.len(), 1);
    }
    let (mut size, mut files) = (0, 0);
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if let Ok(m) = e.metadata() {
                size += m.len();
                files += 1;
            }
        }
    }
    (size, files)
}

fn under(a: &Path, b: &Path) -> bool {
    let a = crate::protect::norm(&a.to_string_lossy());
    let b = crate::protect::norm(&b.to_string_lossy());
    !b.is_empty() && (a == b || (a.starts_with(&b) && a.as_bytes().get(b.len()) == Some(&b'/')))
}

/// Phần còn sót của một phần mềm đã gỡ trên Windows. `roots` là AppData\Roaming,
/// AppData\Local, ProgramData; `others` là các phần mềm còn cài.
pub fn leftovers_windows(app: &InstalledApp, roots: &[PathBuf], others: &[InstalledApp], prot: &Protector) -> Vec<Leftover> {
    let name = norm_name(&app.name);
    let publisher = norm_name(&app.publisher);
    let mut cands: Vec<PathBuf> = vec![];
    if !app.install_location.trim().is_empty() {
        let p = PathBuf::from(app.install_location.trim().trim_matches('"'));
        if p.exists() && p.components().count() > 2 {
            cands.push(p);
        }
    }
    if name.len() >= 3 && !SHARED.contains(&name.as_str()) {
        for r in roots {
            let Ok(rd) = std::fs::read_dir(r) else { continue };
            for e in rd.flatten() {
                if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let dn = norm_name(&e.file_name().to_string_lossy());
                if dn == name {
                    cands.push(e.path());
                } else if !publisher.is_empty() && dn == publisher {
                    // Thư mục của nhà phát hành: chỉ lấy thư mục con mang đúng tên phần mềm.
                    if let Ok(sub) = std::fs::read_dir(e.path()) {
                        for s in sub.flatten() {
                            if s.file_type().map(|t| t.is_dir()).unwrap_or(false) && norm_name(&s.file_name().to_string_lossy()) == name {
                                cands.push(s.path());
                            }
                        }
                    }
                }
            }
        }
    }
    finish(cands, others, prot)
}

/// Phần còn sót của một ứng dụng macOS trong ~/Library theo mã định danh gói và tên.
pub fn leftovers_mac(app: &InstalledApp, library: &Path, others: &[InstalledApp], prot: &Protector) -> Vec<Leftover> {
    let id = app.bundle_id.to_lowercase();
    let name = norm_name(&app.name);
    let mut cands: Vec<PathBuf> = vec![];
    let subs = ["Application Support", "Caches", "Containers", "Saved Application State", "Logs", "HTTPStorages", "WebKit", "Preferences", "Cookies"];
    for s in subs {
        let dir = library.join(s);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_lowercase();
            let by_id = !id.is_empty()
                && id.contains('.')
                && (fname == id || fname.starts_with(&format!("{id}.")) || fname == format!("{id}.savedstate") || fname == format!("{id}.plist"));
            let by_name = s == "Application Support" && name.len() >= 3 && !SHARED.contains(&name.as_str()) && norm_name(&fname) == name;
            if by_id || by_name {
                cands.push(e.path());
            }
        }
    }
    finish(cands, others, prot)
}

fn finish(mut cands: Vec<PathBuf>, others: &[InstalledApp], prot: &Protector) -> Vec<Leftover> {
    cands.sort();
    cands.dedup();
    let mut out = vec![];
    'next: for c in cands {
        let fname = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let cn = norm_name(&fname);
        if SHARED.contains(&cn.as_str()) {
            continue;
        }
        for o in others {
            let loc = o.install_location.trim().trim_matches('"');
            if !loc.is_empty() && (under(Path::new(loc), &c) || under(&c, Path::new(loc))) {
                continue 'next;
            }
            if !cn.is_empty() && norm_name(&o.name) == cn {
                continue 'next;
            }
            if !o.bundle_id.is_empty() && fname.to_lowercase().starts_with(&o.bundle_id.to_lowercase()) {
                continue 'next;
            }
        }
        let (size, files) = dir_size(&c);
        let reason = match prot.check(&c) {
            None | Some(ProtectReason::UserData) => None,
            Some(r) => Some(format!("{}: PCGX Cleaner không xóa ở đây, anh tự xóa nếu chắc chắn", r.label())),
        };
        out.push(Leftover { path: c.to_string_lossy().into_owned(), size, files, removable: reason.is_none(), reason });
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

/// Kiểm lại một phần còn sót ngay trước khi chuyển vào thùng rác.
pub fn leftover_trash_allowed(path: &Path, prot: &Protector) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path).map_err(|_| "Không còn ở vị trí này.".to_string())?;
    if md.file_type().is_symlink() {
        return Err("Đây là liên kết.".into());
    }
    match prot.check(path) {
        None | Some(ProtectReason::UserData) => {}
        Some(r) => return Err(format!("{}: không xóa.", r.label())),
    }
    if md.is_dir() {
        let mut stack = vec![path.to_path_buf()];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if let Some(r) = prot.check(&p) {
                    if r != ProtectReason::UserData {
                        return Err(format!("Bên trong có tệp cần giữ ({}): {}", r.label(), p.display()));
                    }
                }
                if e.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                    stack.push(p);
                }
            }
        }
    }
    Ok(())
}

/// macOS: có được chuyển một gói .app vào Thùng rác không. Đây là ngoại lệ hẹp của vùng cấm
/// /Applications, chỉ dùng cho trang Gỡ phần mềm: đúng một gói .app nằm ngay trong
/// /Applications hoặc ~/Applications, không phải ứng dụng của Apple.
pub fn mac_bundle_removable(bundle: &Path, bundle_id: &str, home: &Path) -> Result<(), String> {
    let s = bundle.to_string_lossy();
    if !s.to_lowercase().ends_with(".app") {
        return Err("Không phải gói ứng dụng .app.".into());
    }
    let parent = bundle.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let ok_parent = parent == Path::new("/Applications") || parent == home.join("Applications");
    if !ok_parent {
        return Err("Chỉ gỡ ứng dụng nằm ngay trong thư mục Applications.".into());
    }
    if bundle_id.to_lowercase().starts_with("com.apple.") {
        return Err("Ứng dụng của Apple, PCGX Cleaner không gỡ.".into());
    }
    let md = std::fs::symlink_metadata(bundle).map_err(|_| "Ứng dụng không còn ở vị trí này.".to_string())?;
    if !md.is_dir() || md.file_type().is_symlink() {
        return Err("Không phải gói ứng dụng.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;
    use crate::protect::ProtectSpec;

    fn app(name: &str, publisher: &str, loc: &str) -> InstalledApp {
        InstalledApp { name: name.into(), publisher: publisher.into(), install_location: loc.into(), uninstall: "x".into(), ..Default::default() }
    }

    #[test]
    fn names() {
        assert_eq!(norm_name("Zalo 24.10.2"), "zalo");
        assert_eq!(norm_name("Notepad++ (64-bit x64)"), "notepad");
        assert_eq!(norm_name("VLC media player"), "vlcmediaplayer");
        assert_eq!(norm_name("UniKey v4.6"), "unikey");
        assert!(visible(&app("A", "", "")));
        let mut sys = app("A", "", "");
        sys.system_component = true;
        assert!(!visible(&sys));
        assert!(!visible(&InstalledApp { name: "B".into(), ..Default::default() }));
    }

    #[test]
    fn leftovers_are_conservative() {
        let d = tempfile::tempdir().unwrap();
        let roaming = d.path().join("Roaming");
        let local = d.path().join("Local");
        let pd = d.path().join("ProgramData");
        let mk = |p: PathBuf| {
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("f.bin"), vec![0u8; 10]).unwrap();
        };
        mk(roaming.join("ZaloData")); // không khớp đúng tên
        mk(roaming.join("Zalo"));
        mk(local.join("VNG").join("Zalo"));
        mk(local.join("VNG").join("ZingMP3")); // phần mềm khác cùng hãng
        mk(local.join("Microsoft").join("Zalo")); // thư mục chung: chỉ lấy con đúng tên khi publisher là Microsoft
        mk(pd.join("Zalo"));
        mk(roaming.join("Adobe"));
        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec { roots: vec![pd.to_string_lossy().to_string()], ..Default::default() };
        let prot = Protector::from_spec(&spec, &env);
        let zalo = app("Zalo 24.10", "VNG", "");
        let others = vec![app("Zing MP3", "VNG", &local.join("VNG").join("ZingMP3").to_string_lossy())];
        let found = leftovers_windows(&zalo, &[roaming.clone(), local.clone(), pd.clone()], &others, &prot);
        let paths: Vec<String> = found.iter().map(|l| l.path.clone()).collect();
        assert!(paths.iter().any(|p| p.ends_with("Roaming/Zalo") || p.ends_with("Roaming\\Zalo")));
        assert!(paths.iter().any(|p| p.contains("VNG") && p.ends_with("Zalo")));
        assert!(!paths.iter().any(|p| p.ends_with("ZaloData")));
        assert!(!paths.iter().any(|p| p.ends_with("ZingMP3")));
        assert!(!paths.iter().any(|p| p.contains("Microsoft")));
        let pdz = found.iter().find(|l| l.path.contains("ProgramData")).unwrap();
        assert!(!pdz.removable && pdz.reason.is_some(), "phần sót trong vùng cấm chỉ được liệt kê");
        // Phần mềm tên chung chung không quét theo tên.
        assert!(leftovers_windows(&app("Adobe", "Adobe", ""), &[roaming], &[], &prot).is_empty());
    }

    #[test]
    fn mac_leftovers_and_bundle_rule() {
        let d = tempfile::tempdir().unwrap();
        let lib = d.path().join("Library");
        for p in [
            "Application Support/Slack",
            "Caches/com.tinyspeck.slackmacgap",
            "Caches/com.tinyspeck.slackmacgap.ShipIt",
            "Saved Application State/com.tinyspeck.slackmacgap.savedState",
            "Caches/com.other.app",
        ] {
            std::fs::create_dir_all(lib.join(p)).unwrap();
        }
        std::fs::create_dir_all(lib.join("Preferences")).unwrap();
        std::fs::write(lib.join("Preferences/com.tinyspeck.slackmacgap.plist"), b"x").unwrap();
        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec { roots: vec!["~/Library/Preferences".into()], ..Default::default() };
        let prot = Protector::from_spec(&spec, &env);
        let slack = InstalledApp { name: "Slack".into(), bundle_id: "com.tinyspeck.slackmacgap".into(), uninstall: "x".into(), ..Default::default() };
        let found = leftovers_mac(&slack, &lib, &[], &prot);
        assert_eq!(found.len(), 5, "{:?}", found.iter().map(|f| &f.path).collect::<Vec<_>>());
        assert!(found.iter().any(|f| f.path.ends_with(".plist") && !f.removable));
        assert!(!found.iter().any(|f| f.path.contains("com.other.app")));
        let home = d.path();
        assert!(mac_bundle_removable(Path::new("/Applications/Slack.app"), "com.tinyspeck.slackmacgap", home).is_err(), "không có thật thì từ chối");
        assert!(mac_bundle_removable(Path::new("/Applications/Safari.app"), "com.apple.Safari", home).is_err());
        assert!(mac_bundle_removable(Path::new("/System/Applications/Notes.app"), "com.x", home).is_err());
        std::fs::create_dir_all(home.join("Applications/Foo.app")).unwrap();
        assert!(mac_bundle_removable(&home.join("Applications/Foo.app"), "com.foo", home).is_ok());
    }
}
