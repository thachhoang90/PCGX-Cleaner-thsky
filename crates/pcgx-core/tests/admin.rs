mod common;
use common::*;
use pcgx_core::admin::{clear_dir_contents, dir_size};
use std::sync::atomic::AtomicBool;

#[test]
fn clear_dir_keeps_root_protected_and_links() {
    let f = fixture();
    let temp = f.root.join("Local/Temp");
    let cancel = AtomicBool::new(false);
    let (before, _) = dir_size(&temp, &cancel);
    assert!(before > 0);
    let r = clear_dir_contents(&temp, &f.prot, "test", &cancel).unwrap();
    // Thư mục gốc còn nguyên.
    assert!(temp.is_dir());
    // Tệp thường bị xóa.
    assert!(!temp.join("old1.tmp").exists());
    assert!(!temp.join("new.tmp").exists());
    // Ổ đĩa ảo thuộc vùng cấm còn nguyên, nên thư mục vm cũng còn.
    assert!(temp.join("vm/rootfs.vhdx").exists());
    // Tài liệu bên ngoài mà symlink trỏ tới không bị đụng tới.
    assert!(f.root.join("home/Documents/luanvan.docx").exists());
    assert!(f.root.join("home/Documents/video.mp4").exists());
    assert!(r.skipped >= 1);
    assert_eq!(r.entries.len() as u64, r.deleted_count);
}

#[test]
fn clear_dir_refuses_link_root() {
    let f = fixture();
    #[cfg(unix)]
    {
        let link = f.root.join("Local/Temp/link-to-docs");
        let cancel = AtomicBool::new(false);
        assert!(clear_dir_contents(&link, &f.prot, "test", &cancel).is_err());
        assert!(f.root.join("home/Documents/luanvan.docx").exists());
    }
    let _ = f;
}
