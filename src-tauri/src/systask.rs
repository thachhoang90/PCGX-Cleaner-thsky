//! Giai đoạn 4: tác vụ hệ thống cần quyền quản trị (chỉ Windows).
//!
//! - Dọn bộ đệm tải Windows Update: dừng dịch vụ wuauserv và bits, xóa nội dung
//!   SoftwareDistribution\Download, bật lại đúng các dịch vụ đã chạy trước đó.
//! - Dọn thành phần cũ của Windows bằng DISM /StartComponentCleanup (không dùng /ResetBase,
//!   nên vẫn gỡ được bản cập nhật đã cài).
//! - Gỡ Windows.old bằng Disk Cleanup (cleanmgr) của Windows, mục "Previous Installations".
//!
//! Ứng dụng không bao giờ tự nâng quyền: người dùng bấm "Mở lại với quyền quản trị"
//! thì Windows hỏi UAC, app cũ đóng lại.
//!
//! Giai đoạn 5, macOS: app luôn chạy quyền thường. Tác vụ cần quyền quản trị gửi một lệnh
//! cố định qua osascript "with administrator privileges", macOS tự hỏi mật khẩu.
//! - Dọn nhật ký hệ thống trong /Library/Logs cũ hơn 7 ngày.
//! - Xóa ảnh chụp cục bộ của Time Machine bằng tmutil.
//! - Kiểm tra Full Disk Access và mở đúng trang Privacy & Security.

#![allow(dead_code)]

use serde::Serialize;

#[derive(Serialize, Default)]
pub struct SysStatus {
    /// Máy này có các tác vụ hệ thống không (chỉ Windows).
    pub supported: bool,
    pub elevated: bool,
    pub wu_path: String,
    pub wu_size: u64,
    pub wu_files: u64,
    /// Lý do không dọn được Windows Update lúc này, nếu có.
    pub wu_busy: Option<String>,
    pub winold_path: String,
    pub winold_exists: bool,
    pub winold_size: u64,
    pub cleanmgr_available: bool,
    /// macOS: đã bật Full Disk Access chưa (None nếu không xác định được).
    pub full_disk_access: Option<bool>,
    /// macOS: ngày của các ảnh chụp cục bộ Time Machine, dạng 2026-12-28-101500.
    pub tm_snapshots: Vec<String>,
    /// macOS: nhật ký hệ thống cũ hơn 7 ngày mà app đọc được (ước tính).
    pub syslog_size: u64,
    pub syslog_files: u64,
}

#[derive(Serialize, Default)]
pub struct SysReport {
    pub task: String,
    pub ok: bool,
    pub dry_run: bool,
    pub message: String,
    pub freed: u64,
    pub details: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct SysProgress {
    pub task: String,
    pub step: String,
    pub percent: Option<f32>,
}

#[derive(Serialize, Default)]
pub struct DismAnalysis {
    /// Các dòng "tên : giá trị" của DISM, giữ nguyên tiếng Anh.
    pub lines: Vec<(String, String)>,
    pub recommended: Option<bool>,
}

/// Tìm phần trăm cuối cùng trong một dòng tiến độ của DISM, ví dụ "[====   12.3%   ]".
pub fn parse_percent(line: &str) -> Option<f32> {
    let i = line.rfind('%')?;
    let head = &line[..i];
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map(|p| p + 1).unwrap_or(0);
    head[start..].parse::<f32>().ok().filter(|p| (0.0..=100.0).contains(p))
}

/// Tách các dòng "Tên : giá trị" trong kết quả DISM /AnalyzeComponentStore /English.
pub fn parse_dism_analysis(out: &str) -> DismAnalysis {
    let mut a = DismAnalysis::default();
    for line in out.lines() {
        let Some((k, v)) = line.split_once(" : ") else { continue };
        let (k, v) = (k.trim().to_string(), v.trim().to_string());
        if k.is_empty() || v.is_empty() {
            continue;
        }
        if k.eq_ignore_ascii_case("Component Store Cleanup Recommended") {
            a.recommended = Some(v.eq_ignore_ascii_case("yes"));
        }
        a.lines.push((k, v));
    }
    a
}

/// Lấy ngày từ kết quả `tmutil listlocalsnapshots /`, chỉ nhận ảnh chụp của Time Machine.
pub fn parse_tm_snapshots(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("com.apple.TimeMachine.")?.strip_suffix(".local").map(|d| d.to_string()))
        .filter(|d| valid_tm_date(d))
        .collect()
}

/// Ngày ảnh chụp hợp lệ: đúng dạng YYYY-MM-DD-HHMMSS, chỉ có số và gạch nối.
/// Đây là điều kiện để ghép vào lệnh chạy với quyền quản trị.
pub fn valid_tm_date(d: &str) -> bool {
    let b = d.as_bytes();
    b.len() == 17
        && b.iter().enumerate().all(|(i, c)| if matches!(i, 4 | 7 | 10) { *c == b'-' } else { c.is_ascii_digit() })
}

/// Thoát chuỗi để đặt trong dấu ngoặc kép của AppleScript.
pub fn applescript_quote(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(target_os = "macos")]
pub mod mac {
    use super::*;
    use pcgx_core::fastwalk::{walk, Item};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::AtomicBool;

    const LOG_DIR: &str = "/Library/Logs";
    const LOG_DAYS: i64 = 7;
    const LOG_EXT: &[&str] = &["log", "ips", "crash", "diag", "gz", "spin", "hang", "panic", "txt"];

    fn home() -> PathBuf {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
    }

    /// Thư mục chỉ đọc được khi đã bật Full Disk Access.
    pub fn full_disk_access() -> Option<bool> {
        for p in ["Library/Safari", "Library/Containers/com.apple.Safari", "Library/Mail"] {
            let path = home().join(p);
            if !path.exists() {
                continue;
            }
            return Some(std::fs::read_dir(&path).is_ok());
        }
        None
    }

    pub fn open_fda_settings() -> Result<(), String> {
        Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .status()
            .map_err(|e| e.to_string())
            .map(|_| ())
    }

    pub fn snapshots() -> Vec<String> {
        match Command::new("/usr/bin/tmutil").args(["listlocalsnapshots", "/"]).output() {
            Ok(o) => parse_tm_snapshots(&String::from_utf8_lossy(&o.stdout)),
            Err(_) => vec![],
        }
    }

    fn old_log(path: &Path, modified: i64, cutoff: i64) -> bool {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        modified > 0 && modified < cutoff && LOG_EXT.contains(&ext.as_str())
    }

    /// Nhật ký cũ mà tài khoản thường đọc được. Phần chỉ quản trị mới đọc được không tính vào.
    pub fn syslog_estimate() -> (u64, u64) {
        let cancel = AtomicBool::new(false);
        let cutoff = pcgx_core::fsmeta::now_secs() - LOG_DAYS * 86_400;
        let (mut size, mut files) = (0u64, 0u64);
        walk(Path::new(LOG_DIR), &cancel, |item| {
            if let Item::File { path, size: s, modified } = item {
                if old_log(&path, modified, cutoff) {
                    size += s;
                    files += 1;
                }
            }
        });
        (size, files)
    }

    pub fn status() -> SysStatus {
        let (syslog_size, syslog_files) = syslog_estimate();
        SysStatus {
            supported: true,
            full_disk_access: full_disk_access(),
            tm_snapshots: snapshots(),
            syslog_size,
            syslog_files,
            ..Default::default()
        }
    }

    /// Chạy một lệnh shell cố định với quyền quản trị; macOS hiện hộp thoại hỏi mật khẩu.
    fn run_as_admin(script: &str, prompt: &str) -> Result<(), String> {
        let apple = format!(
            "do shell script \"{}\" with prompt \"{}\" with administrator privileges",
            applescript_quote(script),
            applescript_quote(prompt)
        );
        let out = Command::new("/usr/bin/osascript").args(["-e", &apple]).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(());
        }
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("-128") {
            return Err("Anh đã bấm Hủy ở hộp thoại hỏi mật khẩu nên chưa làm gì.".into());
        }
        Err(format!("macOS báo lỗi: {}", err.trim()))
    }

    pub fn clean_syslogs(dry_run: bool) -> SysReport {
        let mut rep = SysReport { task: "Dọn nhật ký hệ thống".into(), dry_run, ..Default::default() };
        let (before, files) = syslog_estimate();
        if dry_run {
            rep.ok = true;
            rep.freed = before;
            rep.message = format!("Chạy thử: lẽ ra sẽ xóa khoảng {files} tệp nhật ký cũ hơn {LOG_DAYS} ngày. Chưa xóa gì.");
            return rep;
        }
        // find không đi theo liên kết; -type f chỉ chọn tệp thường; chỉ các đuôi nhật ký.
        let exts = LOG_EXT.join("|");
        let script = format!("/usr/bin/find -E {LOG_DIR} -xdev -type f -mtime +{LOG_DAYS} -iregex '.*\\.({exts})' -delete");
        match run_as_admin(&script, "PCGX Cleaner cần quyền quản trị để xóa nhật ký hệ thống cũ.") {
            Ok(()) => {
                let (after, _) = syslog_estimate();
                rep.ok = true;
                rep.freed = before.saturating_sub(after);
                rep.message = format!("Đã xóa nhật ký hệ thống cũ hơn {LOG_DAYS} ngày.");
                rep.details.push("Dung lượng tính theo phần app đọc được, có thể thấp hơn thực tế.".into());
            }
            Err(e) => rep.message = e,
        }
        rep
    }

    pub fn delete_snapshots(dates: &[String], dry_run: bool) -> SysReport {
        let mut rep = SysReport { task: "Xóa ảnh chụp cục bộ Time Machine".into(), dry_run, ..Default::default() };
        let current = snapshots();
        // Chỉ xóa ảnh chụp đang thật sự có trên máy và có ngày đúng dạng.
        let chosen: Vec<&String> = dates.iter().filter(|d| valid_tm_date(d) && current.contains(d)).collect();
        if chosen.is_empty() {
            rep.message = "Không có ảnh chụp nào khớp để xóa.".into();
            return rep;
        }
        if dry_run {
            rep.ok = true;
            rep.message = format!("Chạy thử: lẽ ra sẽ xóa {} ảnh chụp. Chưa xóa gì.", chosen.len());
            return rep;
        }
        let script = chosen
            .iter()
            .map(|d| format!("/usr/bin/tmutil deletelocalsnapshots {d}"))
            .collect::<Vec<_>>()
            .join("; ");
        match run_as_admin(&script, "PCGX Cleaner cần quyền quản trị để xóa ảnh chụp cục bộ của Time Machine.") {
            Ok(()) => {
                let left = snapshots();
                let gone = chosen.iter().filter(|d| !left.contains(d)).count();
                rep.ok = gone > 0;
                rep.message = format!("Đã xóa {gone} trên {} ảnh chụp.", chosen.len());
                rep.details.push("macOS giải phóng chỗ của ảnh chụp dần dần, chỗ trống có thể tăng sau vài phút.".into());
            }
            Err(e) => rep.message = e,
        }
        rep
    }
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use pcgx_core::admin::{clear_dir_contents, dir_size};
    use pcgx_core::Protector;
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::atomic::AtomicBool;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// Số hiệu riêng của PCGX Cleaner cho cleanmgr /sagerun. Giá trị chỉ tồn tại trong lúc dọn.
    const SAGE: &str = "6573";
    const VOLUME_CACHES: &str = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches";

    fn windir() -> PathBuf {
        std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
    }

    fn system_drive() -> PathBuf {
        let d = std::env::var("SYSTEMDRIVE").unwrap_or_else(|_| "C:".into());
        PathBuf::from(format!("{d}\\"))
    }

    pub fn wu_dir() -> PathBuf {
        windir().join("SoftwareDistribution").join("Download")
    }

    pub fn winold_dir() -> PathBuf {
        system_drive().join("Windows.old")
    }

    fn cleanmgr() -> PathBuf {
        windir().join("System32").join("cleanmgr.exe")
    }

    fn run(exe: &str, args: &[&str]) -> (i32, String) {
        match Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).output() {
            Ok(o) => (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned()),
            Err(e) => (-1, e.to_string()),
        }
    }

    fn service_running(name: &str) -> bool {
        let (_, out) = run("sc.exe", &["query", name]);
        out.contains("RUNNING")
    }

    fn service_stopped(name: &str) -> bool {
        let (_, out) = run("sc.exe", &["query", name]);
        out.contains("STOPPED")
    }

    /// Windows đang cập nhật hoặc chờ khởi động lại: không dọn bộ đệm.
    pub fn update_busy() -> Option<String> {
        let (code, _) = run("reg.exe", &["query", r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired"]);
        if code == 0 {
            return Some("Windows đang chờ khởi động lại để cài xong bản cập nhật. Anh khởi động lại máy rồi dọn.".into());
        }
        if service_running("TrustedInstaller") {
            return Some("Windows đang cài hoặc gỡ bản cập nhật. Anh đợi xong rồi dọn.".into());
        }
        None
    }

    pub fn status(elevated: bool) -> SysStatus {
        let cancel = AtomicBool::new(false);
        let wu = wu_dir();
        let wo = winold_dir();
        let (wu_size, wu_files) = dir_size(&wu, &cancel);
        let winold_exists = wo.is_dir();
        let winold_size = if winold_exists { dir_size(&wo, &cancel).0 } else { 0 };
        SysStatus {
            supported: true,
            elevated,
            wu_path: wu.to_string_lossy().into_owned(),
            wu_size,
            wu_files,
            wu_busy: update_busy(),
            winold_path: wo.to_string_lossy().into_owned(),
            winold_exists,
            winold_size,
            cleanmgr_available: cleanmgr().is_file(),
            ..Default::default()
        }
    }

    /// Mở lại chính ứng dụng với quyền quản trị (Windows hỏi UAC).
    pub fn relaunch_as_admin() -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let verb = wide(std::ffi::OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let h = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
        if (h as isize) <= 32 {
            return Err("Chưa mở được với quyền quản trị (có thể anh đã bấm No ở hộp thoại của Windows).".into());
        }
        Ok(())
    }

    fn free_space(path: &Path) -> Option<u64> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let w: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let mut free = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }

    /// Dọn bộ đệm tải Windows Update. Trả về báo cáo và nhật ký từng tệp đã xóa.
    pub fn clean_wu(prot: &Protector, dry_run: bool, progress: &dyn Fn(&str)) -> (SysReport, Vec<pcgx_core::history::JournalEntry>) {
        let mut rep = SysReport { task: "Dọn bộ đệm Windows Update".into(), dry_run, ..Default::default() };
        let dir = wu_dir();
        if let Some(why) = update_busy() {
            rep.message = why;
            return (rep, vec![]);
        }
        let cancel = AtomicBool::new(false);
        if dry_run {
            let (size, files) = dir_size(&dir, &cancel);
            rep.ok = true;
            rep.freed = size;
            rep.message = format!("Chạy thử: lẽ ra sẽ dừng Windows Update và xóa {files} tệp. Chưa xóa gì.");
            return (rep, vec![]);
        }
        let services = ["wuauserv", "bits"];
        let was_running: Vec<&str> = services.iter().copied().filter(|s| service_running(s)).collect();
        progress("Đang dừng dịch vụ Windows Update");
        for s in &was_running {
            run("net.exe", &["stop", s]);
        }
        let stopped = (0..30).any(|_| {
            if services.iter().all(|s| service_stopped(s)) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
            false
        });
        if !stopped {
            for s in &was_running {
                run("net.exe", &["start", s]);
            }
            rep.message = "Không dừng được dịch vụ Windows Update nên chưa xóa gì. Anh thử lại sau ít phút.".into();
            return (rep, vec![]);
        }
        progress("Đang xóa gói cập nhật đã tải");
        let result = clear_dir_contents(&dir, prot, "win.wu.download", &cancel);
        progress("Đang bật lại dịch vụ Windows Update");
        for s in &was_running {
            run("net.exe", &["start", s]);
        }
        match result {
            Ok(r) => {
                rep.ok = true;
                rep.freed = r.deleted_size;
                rep.message = format!("Đã xóa {} tệp.", r.deleted_count);
                if r.locked + r.failed > 0 {
                    rep.details.push(format!("{} tệp không xóa được vì đang bị mở hoặc thiếu quyền.", r.locked + r.failed));
                }
                if !was_running.is_empty() {
                    rep.details.push(format!("Đã bật lại dịch vụ: {}.", was_running.join(", ")));
                }
                (rep, r.entries)
            }
            Err(e) => {
                rep.message = format!("Không mở được thư mục bộ đệm: {e}");
                (rep, vec![])
            }
        }
    }

    pub fn dism_analyze() -> Result<DismAnalysis, String> {
        let (code, out) = run("dism.exe", &["/Online", "/Cleanup-Image", "/AnalyzeComponentStore", "/English"]);
        if code != 0 {
            return Err(format!("DISM báo lỗi (mã {code}). Anh kiểm tra app đang chạy với quyền quản trị."));
        }
        Ok(parse_dism_analysis(&out))
    }

    pub fn dism_cleanup(dry_run: bool, progress: &dyn Fn(Option<f32>, &str)) -> SysReport {
        let mut rep = SysReport { task: "Dọn thành phần cũ của Windows (DISM)".into(), dry_run, ..Default::default() };
        if dry_run {
            rep.ok = true;
            rep.message = "Chạy thử: lẽ ra sẽ chạy DISM /StartComponentCleanup. Chưa chạy.".into();
            return rep;
        }
        let drive = system_drive();
        let before = free_space(&drive);
        let child = Command::new("dism.exe")
            .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup", "/English"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                rep.message = format!("Không chạy được DISM: {e}");
                return rep;
            }
        };
        // DISM ghi tiến độ bằng ký tự \r, đọc từng khối và tách dòng thủ công.
        if let Some(mut out) = child.stdout.take() {
            let mut buf = [0u8; 4096];
            let mut line = String::new();
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 {
                    break;
                }
                for ch in String::from_utf8_lossy(&buf[..n]).chars() {
                    if ch == '\r' || ch == '\n' {
                        let t = line.trim();
                        if !t.is_empty() {
                            progress(parse_percent(t), t);
                        }
                        line.clear();
                    } else {
                        line.push(ch);
                    }
                }
            }
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let after = free_space(&drive);
        if code == 0 {
            rep.ok = true;
            rep.freed = match (before, after) {
                (Some(b), Some(a)) if a > b => a - b,
                _ => 0,
            };
            rep.message = "DISM đã dọn xong thành phần cũ.".into();
            rep.details.push("Dung lượng lấy lại đo bằng chỗ trống của ổ hệ thống trước và sau, chỉ là ước tính.".into());
        } else {
            rep.message = format!("DISM kết thúc với mã {code}. Không có gì bị xóa dở; anh có thể chạy lại sau khi khởi động lại máy.");
        }
        rep
    }

    fn reg_subkeys(key: &str) -> Vec<String> {
        let (_, out) = run("reg.exe", &["query", key]);
        out.lines()
            .map(|l| l.trim())
            .filter(|l| l.len() > key.len() && l.to_ascii_uppercase().starts_with("HKEY_LOCAL_MACHINE\\"))
            .map(|l| l.to_string())
            .collect()
    }

    fn clear_sage_flags() {
        for k in reg_subkeys(VOLUME_CACHES) {
            run("reg.exe", &["delete", &k, "/v", &format!("StateFlags{SAGE}"), "/f"]);
        }
    }

    pub fn remove_winold(dry_run: bool, progress: &dyn Fn(&str)) -> SysReport {
        let mut rep = SysReport { task: "Gỡ Windows.old".into(), dry_run, ..Default::default() };
        let dir = winold_dir();
        if !dir.is_dir() {
            rep.ok = true;
            rep.message = "Máy không có thư mục Windows.old.".into();
            return rep;
        }
        let cancel = AtomicBool::new(false);
        let (before, _) = dir_size(&dir, &cancel);
        if dry_run {
            rep.ok = true;
            rep.freed = before;
            rep.message = "Chạy thử: lẽ ra sẽ gỡ Windows.old bằng Disk Cleanup. Chưa xóa gì.".into();
            return rep;
        }
        if !cleanmgr().is_file() {
            rep.message = "Windows trên máy này không còn Disk Cleanup. Anh mở Settings > System > Storage > Temporary files rồi chọn mục bản Windows trước đó.".into();
            return rep;
        }
        let target = format!(r"{VOLUME_CACHES}\Previous Installations");
        if run("reg.exe", &["query", &target]).0 != 0 {
            rep.message = "Disk Cleanup trên máy này không có mục bản Windows trước đó.".into();
            return rep;
        }
        progress("Đang chuẩn bị Disk Cleanup");
        clear_sage_flags();
        run("reg.exe", &["add", &target, "/v", &format!("StateFlags{SAGE}"), "/t", "REG_DWORD", "/d", "2", "/f"]);
        progress("Disk Cleanup của Windows đang gỡ Windows.old, có thể mất vài phút");
        let cm = cleanmgr();
        let status = Command::new(&cm).arg(format!("/sagerun:{SAGE}")).status();
        // Trả lại sổ đăng ký như cũ dù thành công hay không.
        clear_sage_flags();
        if let Err(e) = status {
            rep.message = format!("Không chạy được Disk Cleanup: {e}");
            return rep;
        }
        let (after, _) = if dir.is_dir() { dir_size(&dir, &cancel) } else { (0, 0) };
        rep.freed = before.saturating_sub(after);
        if dir.is_dir() && after > 0 {
            rep.message = "Disk Cleanup đã chạy nhưng Windows.old vẫn còn một phần. Windows có thể xóa nốt sau khi khởi động lại.".into();
            rep.ok = rep.freed > 0;
        } else {
            rep.ok = true;
            rep.message = "Đã gỡ Windows.old.".into();
        }
        rep
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tm_snapshot_parsing_and_validation() {
        let out = "Snapshots for disk /:\ncom.apple.TimeMachine.2026-12-28-101500.local\ncom.apple.os.update-ABC\ncom.apple.TimeMachine.2026-12-28-1015; rm -rf /.local\n";
        assert_eq!(parse_tm_snapshots(out), vec!["2026-12-28-101500".to_string()]);
        assert!(valid_tm_date("2026-12-28-101500"));
        assert!(!valid_tm_date("2026-12-28-10150a"));
        assert!(!valid_tm_date("2026-12-28-101500 "));
    }

    #[test]
    fn applescript_quoting() {
        assert_eq!(applescript_quote(r#"a"b\c"#), r#"a\"b\\c"#);
    }

    #[test]
    fn percent_from_dism_progress() {
        assert_eq!(parse_percent("[==========                 18.4%                          ]"), Some(18.4));
        assert_eq!(parse_percent("[==========================100.0%==========================]"), Some(100.0));
        assert_eq!(parse_percent("Image Version: 10.0.26100.1"), None);
    }

    #[test]
    fn dism_analysis_lines() {
        let out = "Deployment Image Servicing and Management tool\n\nActual Size of Component Store : 7.89 GB\n\n    Shared with Windows : 5.43 GB\nNumber of Reclaimable Packages : 3\nComponent Store Cleanup Recommended : Yes\n\nThe operation completed successfully.\n";
        let a = parse_dism_analysis(out);
        assert_eq!(a.recommended, Some(true));
        assert_eq!(a.lines.len(), 4);
        assert_eq!(a.lines[0].1, "7.89 GB");
    }
}
