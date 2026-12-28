//! Kiểm tra trước khi chuyển tệp của người dùng vào thùng rác (màn Phân tích ổ đĩa,
//! Tệp trùng). Việc chuyển thật do lớp ứng dụng làm bằng thùng rác của hệ điều hành,
//! nên người dùng luôn lấy lại được từ Recycle Bin hoặc Trash.

use crate::fsmeta::skip_kind;
use crate::protect::{ProtectReason, Protector};
use std::path::Path;

/// `Ok(())` nếu được phép chuyển vào thùng rác, ngược lại là lý do từ chối.
pub fn trash_allowed(path: &Path, prot: &Protector) -> Result<(), String> {
    let md = std::fs::symlink_metadata(path).map_err(|_| "Tệp không còn tồn tại.".to_string())?;
    if !md.is_file() {
        return Err("Chỉ chuyển từng tệp, không chuyển cả thư mục.".into());
    }
    if skip_kind(&md).is_some() {
        return Err("Đây là liên kết hoặc tệp chỉ có trên đám mây.".into());
    }
    match prot.check(path) {
        None | Some(ProtectReason::UserData) => Ok(()),
        Some(r) => Err(format!("{}: không được xóa.", r.label())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;
    use crate::protect::ProtectSpec;

    #[test]
    fn refuses_protected_and_kept() {
        let d = tempfile::tempdir().unwrap();
        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec {
            roots: vec!["~/sys".into()],
            user_data: vec!["~/Documents".into()],
            extensions: vec!["vhdx".into()],
            ..Default::default()
        };
        let keep = d.path().join("keep").to_string_lossy().to_string();
        let prot = Protector::from_spec(&spec, &env).with_keep(&[keep]);
        for f in ["sys/a.bin", "Documents/video.mp4", "keep/b.bin", "x/disk.vhdx", "x/ok.zip"] {
            let p = d.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"x").unwrap();
        }
        assert!(trash_allowed(&d.path().join("sys/a.bin"), &prot).is_err());
        assert!(trash_allowed(&d.path().join("keep/b.bin"), &prot).is_err());
        assert!(trash_allowed(&d.path().join("x/disk.vhdx"), &prot).is_err());
        assert!(trash_allowed(&d.path().join("Documents/video.mp4"), &prot).is_ok());
        assert!(trash_allowed(&d.path().join("x/ok.zip"), &prot).is_ok());
        assert!(trash_allowed(&d.path().join("x"), &prot).is_err());
        assert!(trash_allowed(&d.path().join("missing"), &prot).is_err());
    }
}
