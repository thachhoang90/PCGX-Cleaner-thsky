//! Kiểm thử cho luật của phần mềm dựng phim và đồ họa (bản 1.3):
//! loại thư mục khỏi luật chung, giữ bản CapCut mới nhất, tên tiến trình có năm phiên bản,
//! và vùng cấm theo tên thư mục tự lưu.

use pcgx_core::env::Env;
use pcgx_core::protect::{ProtectReason, ProtectSpec, Protector};
use pcgx_core::rules::RuleSet;
use pcgx_core::scan::{owners_running, parse_version, quick_scan, ScanOptions};
use pcgx_core::SafetyLevel;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn write(p: &Path, n: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![0u8; n]).unwrap();
}

#[test]
fn exclude_dirs_and_keep_newest() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    write(&home.join("Library/Caches/com.apple.x/a.bin"), 100);
    write(&home.join("Library/Caches/Adobe/Bridge 2025/Cache/t.jpg"), 1000);
    write(&home.join("Library/Caches/com.adobe.Photoshop/s.tmp"), 2000);
    write(&home.join("CapCut/Apps/9.0.0.3858/a.dll"), 10);
    write(&home.join("CapCut/Apps/9.1.0.3879/a.dll"), 20);
    write(&home.join("CapCut/Apps/10.2.0.100/a.dll"), 40);
    write(&home.join("CapCut/Apps/CapCut.exe"), 5);
    write(&home.join("CapCut/Apps/notes/x.txt"), 7);
    let env = Env::from_map([("HOME", home.to_string_lossy().to_string())]);
    let prot = Protector::from_spec(&ProtectSpec::default(), &env);
    let rules = RuleSet::from_json(
        r#"{"version":"t","os":"t","rules":[
        {"id":"general","name":"g","group":"system","paths":["~/Library/Caches"],"level":"safe","description":"g",
         "exclude_dirs":["~/Library/Caches/Adobe","~/Library/Caches/com.adobe.*"]},
        {"id":"adobe","name":"a","group":"app","paths":["~/Library/Caches/Adobe","~/Library/Caches/com.adobe.*"],"level":"safe",
         "owner_processes":["adobe photoshop*"],"description":"a"},
        {"id":"capcut","name":"c","group":"app","paths":["~/CapCut/Apps/*"],"keep_newest":true,"level":"review","description":"c"}
    ]}"#,
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let r = quick_scan(&rules, &env, &prot, &ScanOptions::default(), &cancel, |_| {});
    let g = |id: &str| r.groups.iter().find(|x| x.rule_id == id).unwrap();
    assert_eq!(g("general").size, 100, "luật chung không đụng cache Adobe");
    assert_eq!(g("adobe").size, 3000);
    assert_eq!(g("capcut").size, 30, "giữ bản 10.2, bỏ qua tệp và thư mục không mang tên phiên bản");

    // Photoshop đang chạy (tên có năm phiên bản): mức An toàn hạ xuống Cần xem.
    let opts = ScanOptions { running_processes: HashSet::from(["adobe photoshop 2025".to_string()]), ..Default::default() };
    let r = quick_scan(&rules, &env, &prot, &opts, &cancel, |_| {});
    let a = r.groups.iter().find(|x| x.rule_id == "adobe").unwrap();
    assert_eq!(a.level, SafetyLevel::Review);
    assert_eq!(a.owner_running, vec!["adobe photoshop 2025".to_string()]);
}

#[test]
fn owner_wildcard_and_versions() {
    let rules = RuleSet::from_json(
        r#"{"version":"t","os":"t","rules":[{"id":"x","name":"x","group":"app","paths":["~/x"],"level":"safe",
        "owner_processes":["capcut.exe","*","adobe bridge*"],"description":"x"}]}"#,
    )
    .unwrap();
    let rule = &rules.rules[0];
    let running: HashSet<String> = ["capcut.exe", "adobe bridge 2025", "other"].iter().map(|s| s.to_string()).collect();
    let mut got = owners_running(rule, &running);
    got.sort();
    assert_eq!(got, vec!["adobe bridge 2025".to_string(), "capcut.exe".to_string()]);
    // Dấu * đứng một mình không khớp mọi tiến trình.
    let only_star = RuleSet::from_json(
        r#"{"version":"t","os":"t","rules":[{"id":"x","name":"x","group":"app","paths":["~/x"],"level":"safe","owner_processes":["*"],"description":"x"}]}"#,
    )
    .unwrap();
    assert!(owners_running(&only_star.rules[0], &running).is_empty());
    assert_eq!(parse_version("9.1.0.3879"), Some(vec![9, 1, 0, 3879]));
    assert_eq!(parse_version("notes"), None);
    assert_eq!(parse_version(""), None);
}

#[test]
fn autosave_and_project_folders_are_protected() {
    let env = Env::from_map([
        ("HOME", "/home/u".to_string()),
        ("LOCALAPPDATA", r"C:\Users\u\AppData\Local".to_string()),
        ("APPDATA", r"C:\Users\u\AppData\Roaming".to_string()),
        ("USERPROFILE", r"C:\Users\u".to_string()),
        ("WINDIR", r"C:\Windows".to_string()),
        ("SYSTEMDRIVE", "C:".to_string()),
        ("PROGRAMFILES", r"C:\Program Files".to_string()),
        ("PROGRAMDATA", r"C:\ProgramData".to_string()),
    ]);
    let win = Protector::builtin_for("windows", &env);
    let cases = [
        r"D:\Projects\Phim\Adobe Premiere Pro Auto-Save\Phim--12-30.prproj",
        r"D:\Projects\Phim\Adobe After Effects Auto-Save\x.aep",
        r"C:\Users\u\AppData\Roaming\Adobe\Adobe Photoshop 2025\AutoRecover\a.psb",
        r"C:\Users\u\AppData\Local\CapCut\User Data\Projects\com.lveditor.draft\123\draft_content.json",
        r"D:\Lightroom\Catalog Smart Previews.lrdata\a\b.dng",
        r"D:\Work\film.prproj",
    ];
    for c in cases {
        assert!(win.check(Path::new(c)).is_some(), "phải được bảo vệ: {c}");
    }
    assert_eq!(win.check(Path::new(r"D:\Projects\Phim\Adobe Premiere Pro Auto-Save\a.bin")), Some(ProtectReason::ProjectData));
    // Cache thì không bị chặn.
    assert!(win.check(Path::new(r"C:\Users\u\AppData\Local\CapCut\User Data\Cache\a.bin")).is_none());
    assert!(win.check(Path::new(r"C:\Users\u\AppData\Roaming\Adobe\Common\Media Cache Files\a.cfa")).is_none());
    let mac = Protector::builtin_for("macos", &env);
    assert!(mac.check(Path::new("/Volumes/Work/Phim/Adobe Premiere Pro Auto-Save/x.prproj")).is_some());
}

#[test]
fn builtin_rules_parse_and_have_new_ids() {
    let w = RuleSet::from_json(include_str!("../../../rules/windows.json")).unwrap();
    let m = RuleSet::from_json(include_str!("../../../rules/macos.json")).unwrap();
    for id in ["adobe.mediacache.files", "adobe.photoshop.temp", "capcut.cache", "capcut.oldversions"] {
        assert!(w.rules.iter().any(|r| r.id == id), "{id}");
    }
    assert!(w.rules.iter().find(|r| r.id == "capcut.oldversions").unwrap().keep_newest);
    let temp = w.rules.iter().find(|r| r.id == "win.temp.user").unwrap();
    assert!(temp.exclude.iter().any(|e| e == "photoshop temp*"));
    let cu = m.rules.iter().find(|r| r.id == "mac.caches.user").unwrap();
    assert!(!cu.exclude_dirs.is_empty());
    assert!(m.rules.iter().any(|r| r.id == "mac.adobe.caches"));
}
