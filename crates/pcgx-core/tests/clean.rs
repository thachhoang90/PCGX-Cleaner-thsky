//! Kiểm thử an toàn cho phần xóa: chạy thử không đổi gì, không bao giờ chạm
//! vùng cấm, tài liệu, tệp mới, đích của symlink; cách ly khôi phục được.

use pcgx_core::clean::{clean, CleanOptions, CleanRequest, SafeAction};
use pcgx_core::history::Store;
use std::collections::HashSet;
use std::fs;
use std::sync::atomic::AtomicBool;

mod common;
use common::*;

fn req(ids: &[&str]) -> CleanRequest {
    CleanRequest { rule_ids: ids.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

fn exists(f: &Fixture, rel: &str) -> bool {
    fs::symlink_metadata(f.root.join(rel)).is_ok()
}

#[test]
fn dry_run_changes_nothing() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let before = snapshot(&f.root);
    let mut r = req(&["temp", "browser", "pkg", "office"]);
    r.dry_run = true;
    r.expert_mode = true;
    r.danger_ack = vec!["office".into()];
    let rep = clean(&f.rules, &f.env, &f.prot, &r, &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    // Chỉ thêm thư mục nhật ký của app, không đổi tệp nào khác.
    let after: Vec<_> = snapshot(&f.root).into_iter().filter(|(p, ..)| !p.contains("appdata")).collect();
    assert_eq!(before, after);
    assert!(rep.dry_run);
    assert_eq!(rep.deleted_size, 4000); // old1 + old2 + 2 tệp cache trình duyệt
    assert_eq!(rep.quarantined_size, 600 + 900);
}

#[test]
fn real_clean_never_touches_protected_documents_recent_or_link_targets() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["temp", "browser", "evil"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.deleted_size, 4000);
    assert!(!exists(&f, "Local/Temp/old1.tmp"));
    assert!(!exists(&f, "Local/Temp/old2.tmp"));
    assert!(!exists(&f, "Local/Browser/User Data/Default/Cache/data_1"));
    // Còn nguyên:
    assert!(exists(&f, "Local/Temp/new.tmp"), "tệp mới hơn 24 giờ");
    assert!(exists(&f, "Local/Temp/hopdong.docx"), "tài liệu lẫn trong Temp");
    assert!(exists(&f, "Local/Temp/vm/rootfs.vhdx"), "ổ đĩa ảo");
    assert!(exists(&f, "Local/Browser/User Data/Default/Login Data"), "mật khẩu trình duyệt");
    assert!(exists(&f, "Local/System/core.bin"), "luật trỏ vào vùng cấm");
    assert!(exists(&f, "home/Documents/luanvan.docx"), "đích của symlink");
    assert!(exists(&f, "home/Documents/video.mp4"), "đích của symlink");
    #[cfg(unix)]
    assert!(exists(&f, "Local/Temp/link-to-docs"), "bản thân symlink cũng giữ nguyên");
    // Thư mục gốc của luật còn, thư mục con rỗng cũ bị dọn.
    assert!(exists(&f, "Local/Temp"));
    assert!(!exists(&f, "Local/Temp/empty-old"));
    // Có nhật ký.
    let s = store.load(&rep.session_id).unwrap();
    assert_eq!(s.deleted_count, 4);
}

#[test]
fn review_rules_are_quarantined_and_restorable() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["pkg"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.quarantined_count, 1);
    assert_eq!(rep.deleted_count, 0);
    assert!(!exists(&f, "Local/pkg-cache/a/b/pkg.tgz"));
    let items = store.quarantine_items(7);
    assert_eq!(items.len(), 1);
    let r = store.restore(&rep.session_id, &[]).unwrap();
    assert_eq!(r.restored, 1);
    assert_eq!(fs::read(f.root.join("Local/pkg-cache/a/b/pkg.tgz")).unwrap().len(), 600);
    assert!(store.quarantine_items(7).is_empty());
}

#[test]
fn restore_does_not_overwrite_new_file() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["pkg"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    write(&f.root.join("Local/pkg-cache/a/b/pkg.tgz"), 5);
    let r = store.restore(&rep.session_id, &[]).unwrap();
    assert_eq!(r.restored, 0);
    assert_eq!(r.conflicts.len(), 1);
    assert_eq!(fs::read(f.root.join("Local/pkg-cache/a/b/pkg.tgz")).unwrap().len(), 5);
}

#[test]
fn danger_needs_expert_mode_and_ack() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["office"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.quarantined_count + rep.deleted_count, 0);
    assert!(exists(&f, "Local/MSOCache/setup.cab"));
    let mut r = req(&["office"]);
    r.expert_mode = true;
    r.danger_ack = vec!["office".into()];
    let rep = clean(&f.rules, &f.env, &f.prot, &r, &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.quarantined_count, 1, "nguy hiểm luôn cách ly, không xóa hẳn");
    assert_eq!(rep.deleted_count, 0);
}

#[test]
fn disabled_rule_is_never_cleaned() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["wu"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert!(rep.groups[0].skipped_reason.is_some());
    assert!(exists(&f, "Local/WU/update.cab"));
}

#[test]
fn running_owner_skips_group_unless_allowed() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let opts = CleanOptions { running_processes: HashSet::from(["browser.exe".to_string()]), ..Default::default() };
    let rep = clean(&f.rules, &f.env, &f.prot, &req(&["browser"]), &opts, &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.deleted_count + rep.quarantined_count, 0);
    assert!(exists(&f, "Local/Browser/User Data/Default/Cache/data_1"));
    let mut r = req(&["browser"]);
    r.allow_running = vec!["browser".into()];
    let rep = clean(&f.rules, &f.env, &f.prot, &r, &opts, &store, &AtomicBool::new(false), |_| {});
    // Phần mềm chủ đang chạy nên mức bị hạ xuống Cần xem: cách ly chứ không xóa hẳn.
    assert_eq!(rep.quarantined_count, 2);
}

#[test]
fn user_keep_folder_is_respected() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let keep = f.root.join("Local/Browser/User Data/Profile 1").to_string_lossy().to_string();
    let prot = f.prot.clone().with_keep(&[keep]);
    let rep = clean(&f.rules, &f.env, &prot, &req(&["browser"]), &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.deleted_count, 1);
    assert!(exists(&f, "Local/Browser/User Data/Profile 1/Cache/data_2"));
}

#[test]
fn safe_action_quarantine_and_purge_expired() {
    let f = fixture();
    let store = Store::new(f.root.join("appdata"));
    let mut r = req(&["temp"]);
    r.safe_action = SafeAction::Quarantine;
    let rep = clean(&f.rules, &f.env, &f.prot, &r, &CleanOptions::default(), &store, &AtomicBool::new(false), |_| {});
    assert_eq!(rep.quarantined_count, 2);
    assert_eq!(store.quarantine_items(7).len(), 2);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    assert_eq!(store.purge_expired(7, now), 0, "chưa hết hạn");
    let freed = store.purge_expired(7, now + 8 * 86_400);
    assert_eq!(freed, 3000);
    assert!(store.quarantine_items(7).is_empty());
    assert_eq!(store.summaries(7).len(), 1);
}
