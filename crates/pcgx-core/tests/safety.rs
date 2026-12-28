//! Kiểm thử an toàn: dựng một cây thư mục giả có cả rác lẫn tệp quan trọng,
//! chạy quét và khẳng định lõi không bao giờ tính tệp vùng cấm, không đi theo
//! liên kết, và không thay đổi bất cứ tệp nào.

use pcgx_core::analyze::{analyze_disk, AnalyzeOptions, FileSafety};
use pcgx_core::protect::{ProtectSpec, Protector};
use pcgx_core::scan::{quick_scan, ScanOptions};
use pcgx_core::{Env, RuleSet, SafetyLevel};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn write(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

fn age(p: &Path, hours: i64) {
    let t = filetime::FileTime::from_unix_time(chrono_now() - hours * 3600, 0);
    filetime::set_file_mtime(p, t).unwrap();
}

fn chrono_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

struct Fixture {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    env: Env,
    prot: Protector,
    rules: RuleSet,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let local = root.join("Local");
    let home = root.join("home");

    // Rác thật.
    write(&local.join("Temp/old1.tmp"), 1000);
    write(&local.join("Temp/old2.tmp"), 2000);
    write(&local.join("Temp/new.tmp"), 4000); // mới, không tính
    write(&local.join("Temp/hopdong.docx"), 8000); // tài liệu, tách riêng
    write(&local.join("Temp/vm/rootfs.vhdx"), 16000); // vùng cấm theo phần mở rộng
    write(&local.join("Browser/User Data/Default/Cache/data_1"), 300);
    write(&local.join("Browser/User Data/Profile 1/Cache/data_2"), 700);
    write(&local.join("Browser/User Data/Default/Login Data"), 50); // không nằm trong Cache, không khớp luật
    // Thư mục quan trọng mà một symlink trong cache trỏ tới.
    write(&home.join("Documents/luanvan.docx"), 100_000);
    write(&home.join("Documents/video.mp4"), 200_000);

    for f in ["Temp/old1.tmp", "Temp/old2.tmp", "Temp/hopdong.docx", "Temp/vm/rootfs.vhdx"] {
        age(&local.join(f), 48);
    }
    age(&local.join("Temp/new.tmp"), 1);

    #[cfg(unix)]
    std::os::unix::fs::symlink(home.join("Documents"), local.join("Temp/link-to-docs")).unwrap();

    let env = Env::from_map([
        ("LOCALAPPDATA", local.to_string_lossy().to_string()),
        ("TEMP", local.join("Temp").to_string_lossy().to_string()),
        ("HOME", home.to_string_lossy().to_string()),
    ]);
    let spec = ProtectSpec {
        roots: vec!["%LOCALAPPDATA%/System".into()],
        allow: vec![],
        user_data: vec!["~/Documents".into()],
        names: vec!["login data*".into(), "pagefile.sys".into()],
        extensions: vec!["vhdx".into()],
        document_extensions: vec!["docx".into(), "pdf".into()],
    };
    write(&local.join("System/core.bin"), 5000);
    let prot = Protector::from_spec(&spec, &env);
    let rules = RuleSet::from_json(
        r#"{"version":"test","os":"test","rules":[
        {"id":"temp","name":"Temp","group":"system","paths":["%TEMP%","%LOCALAPPDATA%/Temp"],"level":"safe","min_age_hours":24,"description":"t"},
        {"id":"browser","name":"Browser","group":"browser","paths":["%LOCALAPPDATA%/Browser/User Data/*/Cache"],"level":"safe","owner_processes":["browser.exe"],"description":"b"},
        {"id":"evil","name":"Evil","group":"system","paths":["%LOCALAPPDATA%/System"],"level":"safe","description":"luật cố tình trỏ vào vùng cấm"},
        {"id":"missing","name":"Missing","group":"system","paths":["%APPDATA%/nothing"],"level":"safe","description":"biến không tồn tại"}
        ]}"#,
    )
    .unwrap();
    Fixture { _dir: dir, root, env, prot, rules }
}

fn snapshot(root: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
    let mut v: Vec<_> = walk(root)
        .into_iter()
        .map(|p| {
            let m = fs::symlink_metadata(&p).unwrap();
            (p.to_string_lossy().to_string(), m.len(), m.modified().unwrap())
        })
        .collect();
    v.sort();
    v
}

fn walk(p: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in fs::read_dir(p).unwrap() {
        let e = e.unwrap();
        let ft = e.file_type().unwrap();
        out.push(e.path());
        if ft.is_dir() && !ft.is_symlink() {
            out.extend(walk(&e.path()));
        }
    }
    out
}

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
