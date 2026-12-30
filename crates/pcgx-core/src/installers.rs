//! Bộ cài cũ trong thư mục Downloads: tệp .exe, .msi, .msix, .dmg, .pkg, .zip nằm ngay trong
//! Downloads, sửa lần cuối cách đây ít nhất 30 ngày. Chỉ liệt kê và chuyển vào thùng rác khi anh chọn.

use crate::fsmeta::modified_secs;
use crate::protect::{ProtectReason, Protector};
use serde::Serialize;
use std::path::Path;

pub const INSTALLER_EXTS: &[&str] = &["exe", "msi", "msix", "msixbundle", "appx", "dmg", "pkg", "zip"];
pub const MIN_AGE_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize)]
pub struct OldInstaller {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: i64,
    /// zip có thể là tài liệu nén chứ không phải bộ cài: không chọn sẵn.
    pub archive: bool,
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn find_old_installers(downloads: &Path, now: i64) -> Vec<OldInstaller> {
    let cutoff = now - MIN_AGE_DAYS * 86_400;
    let Ok(rd) = std::fs::read_dir(downloads) else { return vec![] };
    let mut out: Vec<OldInstaller> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let md = std::fs::symlink_metadata(&p).ok()?;
            if !md.is_file() {
                return None;
            }
            let ext = ext_of(&p);
            if !INSTALLER_EXTS.contains(&ext.as_str()) {
                return None;
            }
            let modified = modified_secs(&md);
            if modified > cutoff {
                return None;
            }
            Some(OldInstaller { name: e.file_name().to_string_lossy().into_owned(), path: p.to_string_lossy().into_owned(), size: md.len(), modified, archive: ext == "zip" })
        })
        .collect();
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

/// Kiểm lại ngay trước khi chuyển vào thùng rác: đúng là tệp nằm ngay trong Downloads, đúng đuôi,
/// đủ cũ, không vướng vùng cấm (ngoài nhãn dữ liệu người dùng của chính Downloads).
pub fn installer_trash_allowed(path: &Path, downloads: &Path, now: i64, prot: &Protector) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path).map_err(|_| "Không còn ở vị trí này.".to_string())?;
    if !md.is_file() {
        return Err("Không phải tệp.".into());
    }
    let same_parent = path.parent().map(|p| crate::protect::norm(&p.to_string_lossy()) == crate::protect::norm(&downloads.to_string_lossy())).unwrap_or(false);
    if !same_parent {
        return Err("Chỉ nhận tệp nằm ngay trong Downloads.".into());
    }
    if !INSTALLER_EXTS.contains(&ext_of(path).as_str()) {
        return Err("Không phải bộ cài.".into());
    }
    if modified_secs(&md) > now - MIN_AGE_DAYS * 86_400 {
        return Err("Tệp mới sửa trong 30 ngày gần đây.".into());
    }
    match prot.check(path) {
        None | Some(ProtectReason::UserData) => Ok(()),
        Some(r) => Err(format!("{}: không xóa.", r.label())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;
    use crate::protect::ProtectSpec;

    #[test]
    fn finds_only_old_installers_at_top_level() {
        let d = tempfile::tempdir().unwrap();
        let dl = d.path().join("Downloads");
        std::fs::create_dir_all(dl.join("sub")).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
        let mk = |name: &str, aged: bool| {
            let p = dl.join(name);
            std::fs::write(&p, b"12345").unwrap();
            if aged {
                std::fs::File::options().write(true).open(&p).unwrap().set_times(std::fs::FileTimes::new().set_modified(old)).unwrap();
            }
            p
        };
        mk("setup.exe", true);
        mk("tool.MSI", true);
        mk("docs.zip", true);
        mk("new.exe", false);
        mk("report.pdf", true);
        mk("sub/inner.exe", true);
        mk("key.pem", true);
        let now = crate::fsmeta::now_secs();
        let found = find_old_installers(&dl, now);
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.contains(&"setup.exe") && names.contains(&"tool.MSI") && names.contains(&"docs.zip"));
        assert!(found.iter().find(|f| f.name == "docs.zip").unwrap().archive);

        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec { user_data: vec!["~/Downloads".into()], extensions: vec!["pem".into()], ..Default::default() };
        let prot = Protector::from_spec(&spec, &env);
        assert!(installer_trash_allowed(&dl.join("setup.exe"), &dl, now, &prot).is_ok());
        assert!(installer_trash_allowed(&dl.join("new.exe"), &dl, now, &prot).is_err());
        assert!(installer_trash_allowed(&dl.join("sub/inner.exe"), &dl, now, &prot).is_err());
        assert!(installer_trash_allowed(&dl.join("report.pdf"), &dl, now, &prot).is_err());
    }
}
