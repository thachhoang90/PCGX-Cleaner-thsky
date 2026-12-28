//! Kiểm thử an toàn: dựng một cây thư mục giả có cả rác lẫn tệp quan trọng,
//! chạy quét và khẳng định lõi không bao giờ tính tệp vùng cấm, không đi theo
//! liên kết, và không thay đổi bất cứ tệp nào.

use pcgx_core::analyze::{analyze_disk, AnalyzeOptions, FileSafety};
use pcgx_core::scan::{quick_scan, ScanOptions};
use pcgx_core::SafetyLevel;
use std::sync::atomic::AtomicBool;

mod common;
use common::*;

#[test]
fn scan_counts_only_real_junk_and_changes_nothing() {
    let f = fixture();
    let before = snapshot(&f.root);
    let cancel = AtomicBool::new(false);
    let report = quick_scan(&f.rules, &f.env, &f.prot, &ScanOptions::default(), &cancel, |_| {});
    let after = snapshot(&f.root);
    assert_eq!(before, after, "quét không được thay đổi bất kỳ tệp nào");

    let temp = report.groups.iter().find(|g| g.rule_id == "temp").unwrap();
    // Chỉ old1 + old2; %TEMP% và %LOCALAPPDATA%/Temp trùng nhau nhưng chỉ tính một lần.
    assert_eq!(temp.size, 3000);
    assert_eq!(temp.file_count, 2);
    assert_eq!(temp.skipped_recent.count, 1);
    assert_eq!(temp.skipped_documents.count, 1);
    assert_eq!(temp.skipped_protected.count, 1);
    #[cfg(unix)]
    assert_eq!(temp.skipped_links, 1, "không đi theo symlink sang Documents");

    let browser = report.groups.iter().find(|g| g.rule_id == "browser").unwrap();
    assert_eq!(browser.size, 1000);
    assert_eq!(browser.level, SafetyLevel::Safe);

    // Luật trỏ vào vùng cấm không được tính gì.
    assert!(report.groups.iter().all(|g| g.rule_id != "evil" || g.size == 0));
    assert!(report.groups.iter().all(|g| g.rule_id != "missing"));
    assert_eq!(report.safe.size, 4000);
}

#[test]
fn running_owner_downgrades_level() {
    let f = fixture();
    let cancel = AtomicBool::new(false);
    let opts = ScanOptions { running_processes: ["browser.exe".to_string()].into_iter().collect(), ..Default::default() };
    let report = quick_scan(&f.rules, &f.env, &f.prot, &opts, &cancel, |_| {});
    let browser = report.groups.iter().find(|g| g.rule_id == "browser").unwrap();
    assert_eq!(browser.base_level, SafetyLevel::Safe);
    assert_eq!(browser.level, SafetyLevel::Review);
    assert!(!browser.notes.is_empty());
}

#[test]
fn analyzer_labels_big_files() {
    let f = fixture();
    let cancel = AtomicBool::new(false);
    let before = snapshot(&f.root);
    let rep = analyze_disk(&f.root, &f.rules, &f.env, &f.prot, &AnalyzeOptions::default(), &cancel, |_| {});
    assert_eq!(before, snapshot(&f.root));
    assert!(rep.total_files >= 10);
    let video = rep.top_files.iter().find(|b| b.name == "video.mp4").unwrap();
    assert_eq!(video.safety, FileSafety::UserFile);
    let vhdx = rep.top_files.iter().find(|b| b.name == "rootfs.vhdx").unwrap();
    assert!(matches!(vhdx.safety, FileSafety::Protected { .. }));
    let tmp = rep.top_files.iter().find(|b| b.name == "old2.tmp").unwrap();
    assert!(matches!(tmp.safety, FileSafety::Junk { .. }));
    // Tệp lớn nhất đứng đầu.
    assert_eq!(rep.top_files[0].name, "video.mp4");
    let docs = rep.categories.iter().find(|c| c.label == "Tài liệu").unwrap();
    assert_eq!(docs.count, 2);
}

#[test]
fn cancel_stops_scan() {
    let f = fixture();
    let cancel = AtomicBool::new(true);
    let report = quick_scan(&f.rules, &f.env, &f.prot, &ScanOptions::default(), &cancel, |_| {});
    assert!(report.cancelled);
    assert!(report.groups.is_empty());
}
