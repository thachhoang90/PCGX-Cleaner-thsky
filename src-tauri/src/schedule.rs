//! Lịch dọn tự động: đăng ký tác vụ với hệ điều hành và lượt chạy không giao diện.
//!
//! Windows: một tác vụ Task Scheduler chạy `PCGX Cleaner --auto-clean` với quyền người dùng thường.
//! macOS: một LaunchAgent trong ~/Library/LaunchAgents. Tắt lịch là xóa đúng tác vụ hoặc tệp đó.
//! Lượt chạy chỉ dọn nhóm An toàn đã kiểm chứng, bỏ tệp sửa trong 24 giờ, bỏ cache của phần mềm
//! đang chạy, hoãn khi app đang mở hoặc khi chạy pin yếu, rồi ghi Lịch sử.

use crate::rulesupd;
use crate::settings::Settings;
use pcgx_core::clean::{clean, CleanOptions, CleanRequest};
use pcgx_core::history::Store;
use pcgx_core::schedule::{auto_rules, low_disk, skip_for_battery, Schedule};
use pcgx_core::{Env, Protector};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const IDENTIFIER: &str = "com.thsky.pcgxcleaner";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoRun {
    pub at: i64,
    /// done, dry_run, skipped, error
    pub status: String,
    pub message: String,
    pub freed: u64,
    #[serde(default)]
    pub low_disk: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScheduleStatus {
    pub supported: bool,
    pub installed: bool,
    pub description: String,
    pub last: Option<AutoRun>,
}

/// Thư mục dữ liệu của app khi chạy không có AppHandle, giống app_local_data_dir của Tauri.
pub fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
    }?;
    Some(base.join(IDENTIFIER))
}

fn last_file(dir: &Path) -> PathBuf {
    dir.join("auto-clean-last.json")
}

pub fn load_last(dir: &Path) -> Option<AutoRun> {
    std::fs::read(last_file(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save_last(dir: &Path, r: &AutoRun) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec_pretty(r) {
        let _ = std::fs::write(last_file(dir), b);
    }
}

pub fn supported() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

pub fn status(dir: Option<&Path>, s: &Schedule) -> ScheduleStatus {
    ScheduleStatus { supported: supported(), installed: installed(), description: s.describe(), last: dir.and_then(load_last) }
}

/// Đăng ký lại theo lịch mới, hoặc gỡ khi tắt.
pub fn apply(s: &Schedule) -> Result<(), String> {
    if !supported() {
        return Err("Hệ điều hành này chưa hỗ trợ lịch dọn.".into());
    }
    if s.enabled {
        register(s)
    } else {
        unregister()
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn exe() -> Result<String, String> {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn schtasks(args: &[&str]) -> std::io::Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    let sys = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    std::process::Command::new(Path::new(&sys).join("System32").join("schtasks.exe")).args(args).creation_flags(0x0800_0000).output()
}

#[cfg(windows)]
fn register(s: &Schedule) -> Result<(), String> {
    use pcgx_core::schedule::{task_xml, WIN_TASK_NAME};
    let today = chrono_today();
    let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
        (Ok(d), Ok(u)) if !d.is_empty() && !u.is_empty() => Some(format!(r"{d}\{u}")),
        _ => None,
    };
    let xml = task_xml(&exe()?, s, &today, user.as_deref());
    // schtasks đọc tệp XML dạng UTF-16 có BOM.
    let mut bytes = vec![0xFF, 0xFE];
    for u in xml.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let tmp = std::env::temp_dir().join("pcgx-cleaner-schedule.xml");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let out = schtasks(&["/Create", "/TN", WIN_TASK_NAME, "/XML", &tmp.to_string_lossy(), "/F"]).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&tmp);
    let out = out?;
    if !out.status.success() {
        return Err(format!("Task Scheduler không nhận lịch: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

#[cfg(windows)]
fn unregister() -> Result<(), String> {
    use pcgx_core::schedule::WIN_TASK_NAME;
    if !installed() {
        return Ok(());
    }
    let out = schtasks(&["/Delete", "/TN", WIN_TASK_NAME, "/F"]).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("Chưa xóa được tác vụ: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

#[cfg(windows)]
pub fn installed() -> bool {
    schtasks(&["/Query", "/TN", pcgx_core::schedule::WIN_TASK_NAME]).map(|o| o.status.success()).unwrap_or(false)
}

/// Ngày hôm nay dạng YYYY-MM-DD theo giờ máy (đủ cho StartBoundary).
#[cfg(windows)]
fn chrono_today() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

#[cfg(target_os = "macos")]
fn agent_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/LaunchAgents").join(format!("{}.plist", pcgx_core::schedule::MAC_LABEL)))
}

#[cfg(target_os = "macos")]
fn launchctl(args: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new("/bin/launchctl").args(args).output()
}

#[cfg(target_os = "macos")]
fn register(s: &Schedule) -> Result<(), String> {
    use pcgx_core::schedule::{launch_agent_plist, MAC_LABEL};
    let p = agent_path().ok_or("Không tìm thấy thư mục người dùng.")?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let uid = unsafe { libc::getuid() };
    let _ = launchctl(&["bootout", &format!("gui/{uid}/{MAC_LABEL}")]);
    std::fs::write(&p, launch_agent_plist(&exe()?, s)).map_err(|e| e.to_string())?;
    let out = launchctl(&["bootstrap", &format!("gui/{uid}"), &p.to_string_lossy()]).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("launchctl không nhận lịch: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn unregister() -> Result<(), String> {
    use pcgx_core::schedule::MAC_LABEL;
    let uid = unsafe { libc::getuid() };
    let _ = launchctl(&["bootout", &format!("gui/{uid}/{MAC_LABEL}")]);
    if let Some(p) = agent_path() {
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn installed() -> bool {
    agent_path().map(|p| p.exists()).unwrap_or(false)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn register(_s: &Schedule) -> Result<(), String> {
    Err("Chưa hỗ trợ.".into())
}
#[cfg(not(any(windows, target_os = "macos")))]
fn unregister() -> Result<(), String> {
    Ok(())
}
#[cfg(not(any(windows, target_os = "macos")))]
pub fn installed() -> bool {
    false
}

/// (đang chạy pin, phần trăm pin).
#[cfg(windows)]
fn battery() -> (bool, Option<u8>) {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return (false, None);
    }
    let on_battery = s.ACLineStatus == 0;
    let pct = (s.BatteryLifePercent <= 100).then_some(s.BatteryLifePercent);
    (on_battery, pct)
}

#[cfg(target_os = "macos")]
fn battery() -> (bool, Option<u8>) {
    let Ok(out) = std::process::Command::new("/usr/bin/pmset").args(["-g", "batt"]).output() else { return (false, None) };
    let text = String::from_utf8_lossy(&out.stdout);
    let on_battery = text.contains("'Battery Power'");
    let pct = text.split(|c: char| c.is_whitespace() || c == ';').find_map(|w| w.strip_suffix('%').and_then(|n| n.parse::<u8>().ok()));
    (on_battery, pct)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn battery() -> (bool, Option<u8>) {
    (false, None)
}

fn notify(title: &str, body: &str) {
    #[cfg(windows)]
    {
        let _ = tauri_winrt_notification::Toast::new(IDENTIFIER).title(title).text1(body).show();
    }
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("display notification \"{}\" with title \"{}\"", esc(body), esc(title));
        let _ = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).output();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (title, body);
    }
}

/// Phần mềm đang chạy (tên tiến trình chữ thường) và app có đang mở ở tiến trình khác không.
fn processes() -> (HashSet<String>, bool) {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let me = std::process::id();
    let my_exe = std::env::current_exe().ok().and_then(|p| std::fs::canonicalize(p).ok());
    let mut app_open = false;
    let names = sys
        .processes()
        .values()
        .map(|p| {
            if p.pid().as_u32() != me {
                if let (Some(mine), Some(e)) = (&my_exe, p.exe()) {
                    if std::fs::canonicalize(e).ok().as_ref() == Some(mine) {
                        app_open = true;
                    }
                }
            }
            p.name().to_string_lossy().to_lowercase()
        })
        .collect();
    (names, app_open)
}

/// Các ổ dưới ngưỡng chỗ trống.
pub fn low_disks(threshold_gb: u32) -> Vec<String> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut seen = HashSet::new();
    disks
        .list()
        .iter()
        .filter(|d| !d.is_removable() && d.total_space() > 0)
        .filter(|d| {
            let m = d.mount_point().to_string_lossy().into_owned();
            !(cfg!(target_os = "macos") && m != "/" && !m.starts_with("/Volumes/")) && seen.insert(m)
        })
        .filter(|d| low_disk(d.available_space(), threshold_gb))
        .map(|d| format!("{} còn {}", d.mount_point().display(), human(d.available_space())))
        .collect()
}

fn human(n: u64) -> String {
    let mb = n as f64 / (1024.0 * 1024.0);
    let s = if mb >= 1024.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{mb:.1} MB") };
    s.replace('.', ",")
}

/// Lượt dọn theo lịch, chạy không giao diện. Trả mã thoát.
pub fn run_headless() -> i32 {
    let Some(dir) = data_dir() else { return 1 };
    let settings = Settings::load_from(&dir);
    let now = pcgx_core::fsmeta::now_secs();
    let finish = |r: AutoRun| {
        save_last(&dir, &r);
        r
    };
    if !settings.schedule.enabled {
        return 0;
    }
    let (running, app_open) = processes();
    if app_open {
        finish(AutoRun { at: now, status: "skipped".into(), message: "Bỏ qua vì PCGX Cleaner đang mở.".into(), freed: 0, low_disk: vec![] });
        return 0;
    }
    let low = low_disks(settings.low_disk_gb);
    let (on_batt, pct) = battery();
    if skip_for_battery(on_batt, pct) {
        let r = finish(AutoRun { at: now, status: "skipped".into(), message: "Hoãn vì máy đang chạy pin yếu.".into(), freed: 0, low_disk: low });
        if !r.low_disk.is_empty() {
            notify("PCGX Cleaner: ổ sắp đầy", &r.low_disk.join(", "));
        }
        return 0;
    }

    let env = Env::from_system();
    let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
    let rules = auto_rules(&rulesupd::current_in(&dir));
    let store = Store::new(&dir);
    store.purge_expired(settings.quarantine_days, now);
    let req = CleanRequest {
        rule_ids: rules.rules.iter().map(|r| r.id.clone()).collect(),
        allow_running: vec![],
        danger_ack: vec![],
        dry_run: settings.dry_run,
        safe_action: settings.safe_action,
        expert_mode: false,
        delete_locked_on_reboot: false,
    };
    let opts = CleanOptions { running_processes: running, now: 0, session_id: String::new(), elevated: false };
    let cancel = AtomicBool::new(false);
    let rep = clean(&rules, &env, &prot, &req, &opts, &store, &cancel, |_| {});
    if let Ok(mut s) = store.load(&rep.session_id) {
        s.task = Some("Dọn tự động".into());
        s.note = Some(settings.schedule.describe());
        let _ = store.save(&s);
    }
    let freed = rep.deleted_size + rep.quarantined_size;
    let msg = if rep.dry_run {
        format!("Chạy thử: lẽ ra đã dọn {}.", human(freed))
    } else {
        format!("Đã dọn {} cache nhóm An toàn.", human(freed))
    };
    let r = finish(AutoRun { at: now, status: if rep.dry_run { "dry_run" } else { "done" }.into(), message: msg.clone(), freed, low_disk: low });
    let body = if r.low_disk.is_empty() { msg } else { format!("{msg} Ổ sắp đầy: {}.", r.low_disk.join(", ")) };
    notify("PCGX Cleaner đã dọn theo lịch", &body);
    0
}
