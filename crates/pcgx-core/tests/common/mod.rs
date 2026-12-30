#![allow(dead_code)]
use pcgx_core::protect::{ProtectSpec, Protector};
use pcgx_core::{Env, RuleSet};
use std::fs;
use std::path::Path;

pub fn write(p: &Path, bytes: usize) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

pub fn age_dir(p: &Path, hours: i64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs((hours * 3600) as u64);
    // Windows chỉ mở được thư mục khi có cờ FILE_FLAG_BACKUP_SEMANTICS.
    #[cfg(windows)]
    let f = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(p).unwrap()
    };
    #[cfg(not(windows))]
    let f = fs::File::open(p).unwrap();
    f.set_times(fs::FileTimes::new().set_modified(t)).unwrap();
}

pub fn age(p: &Path, hours: i64) {
    let t = std::time::SystemTime::now() - std::time::Duration::from_secs((hours * 3600) as u64);
    let f = fs::OpenOptions::new().write(true).open(p).unwrap();
    f.set_times(fs::FileTimes::new().set_modified(t)).unwrap();
}


pub struct Fixture {
    pub _dir: tempfile::TempDir,
    pub root: std::path::PathBuf,
    pub env: Env,
    pub prot: Protector,
    pub rules: RuleSet,
}

pub fn fixture() -> Fixture {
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
        dir_names: vec!["adobe premiere pro auto-save".into()],
    };
    write(&local.join("System/core.bin"), 5000);
    write(&local.join("pkg-cache/a/b/pkg.tgz"), 600);
    write(&local.join("MSOCache/setup.cab"), 900);
    write(&local.join("WU/update.cab"), 700);
    fs::create_dir_all(local.join("Temp/empty-old/inner")).unwrap();
    age_dir(&local.join("Temp/empty-old/inner"), 48);
    age_dir(&local.join("Temp/empty-old"), 48);
    let prot = Protector::from_spec(&spec, &env);
    let rules = RuleSet::from_json(
        r#"{"version":"test","os":"test","rules":[
        {"id":"temp","name":"Temp","group":"system","paths":["%TEMP%","%LOCALAPPDATA%/Temp"],"level":"safe","min_age_hours":24,"description":"t"},
        {"id":"browser","name":"Browser","group":"browser","paths":["%LOCALAPPDATA%/Browser/User Data/*/Cache"],"level":"safe","owner_processes":["browser.exe"],"description":"b"},
        {"id":"evil","name":"Evil","group":"system","paths":["%LOCALAPPDATA%/System"],"level":"safe","description":"luật cố tình trỏ vào vùng cấm"},
        {"id":"missing","name":"Missing","group":"system","paths":["%APPDATA%/nothing"],"level":"safe","description":"biến không tồn tại"},
        {"id":"pkg","name":"Pkg","group":"dev","paths":["%LOCALAPPDATA%/pkg-cache"],"level":"review","description":"p"},
        {"id":"office","name":"Office","group":"system","paths":["%LOCALAPPDATA%/MSOCache"],"level":"danger","description":"d"},
        {"id":"wu","name":"WU","group":"system","paths":["%LOCALAPPDATA%/WU"],"level":"review","clean_disabled":"giai đoạn 4","description":"w"}
        ]}"#,
    )
    .unwrap();
    Fixture { _dir: dir, root, env, prot, rules }
}

pub fn snapshot(root: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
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

pub fn walk(p: &Path) -> Vec<std::path::PathBuf> {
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

