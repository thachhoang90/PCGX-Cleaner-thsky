//! Trang Ứng dụng chạy ngầm: đọc tiến trình của tài khoản đang đăng nhập,
//! gộp theo ứng dụng, gửi lệnh đóng và buộc tắt.
//!
//! Quy tắc gộp và danh sách cấm nằm ở `pcgx_core::procs` (có kiểm thử).
//! Mọi lệnh đóng hay buộc tắt đọc lại tiến trình và kiểm tra lại danh sách cấm
//! ngay trước khi tác động.

use pcgx_core::procs::{self as rules, Os, Protection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(windows)]
use std::collections::HashSet;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Một tiến trình, nhận diện bằng số hiệu và thời điểm khởi động để tránh nhầm khi số hiệu bị dùng lại.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct ProcRef {
    pub pid: u32,
    pub start: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppGroup {
    pub key: String,
    pub name: String,
    /// Tệp chạy chính (hoặc gói .app trên macOS).
    pub exe: String,
    /// Có cửa sổ nhìn thấy (Windows) hoặc là ứng dụng có giao diện (macOS).
    pub has_window: bool,
    pub window_count: u32,
    pub procs: Vec<ProcRef>,
    pub memory: u64,
    /// Phần trăm CPU của cả máy.
    pub cpu: f32,
    /// Thời điểm tiến trình sớm nhất bắt đầu (giây).
    pub started_at: u64,
    pub protection: Option<Protection>,
    pub protection_label: Option<String>,
    pub keep_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppsReport {
    pub apps: Vec<AppGroup>,
    /// Số tiến trình của tài khoản khác hoặc của hệ thống, không đọc và không hiện.
    pub other_users: u32,
    pub read_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionResult {
    /// sent: đã gửi lệnh đóng; no_window: không có cửa sổ để gửi lệnh đóng;
    /// killed: đã buộc tắt; dry_run: chạy thử, không làm gì; gone: ứng dụng đã tự tắt.
    pub status: String,
    pub message: String,
    pub done: u32,
    pub failed: u32,
}

fn os() -> Os {
    Os::current()
}

fn windir() -> Option<String> {
    std::env::var("WINDIR")
        .ok()
        .or_else(|| std::env::var("SystemRoot").ok())
}

fn self_exe() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

fn refresh_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_memory()
        .with_cpu()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet)
}

fn exe_of(p: &sysinfo::Process) -> String {
    p.exe()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Tiến trình phụ (WebView2) được tính về ứng dụng cha gần nhất không phải tiến trình phụ.
fn host_of(sys: &System, pid: Pid) -> Option<Pid> {
    let mut cur = pid;
    for _ in 0..16 {
        let p = sys.process(cur)?;
        let parent = p.parent()?;
        let pp = sys.process(parent)?;
        if !rules::is_embedded_helper(os(), &exe_of(pp)) {
            return Some(parent);
        }
        cur = parent;
    }
    None
}

/// Khóa gộp, tệp chạy đại diện của nhóm và việc tiến trình có thuộc chính app không.
fn assign(sys: &System, pid: Pid, me: Pid) -> (String, String) {
    let p = match sys.process(pid) {
        Some(p) => p,
        None => return (String::new(), String::new()),
    };
    let exe = exe_of(p);
    if rules::is_embedded_helper(os(), &exe) {
        if let Some(h) = host_of(sys, pid) {
            if h == me {
                let e = self_exe().unwrap_or_default();
                return (rules::group_key(os(), &e), e);
            }
            if let Some(hp) = sys.process(h) {
                let he = exe_of(hp);
                return (rules::group_key(os(), &he), he);
            }
        }
    }
    (rules::group_key(os(), &exe), exe)
}

fn main_path(os: Os, exe: &str) -> String {
    // macOS: hiện gói .app thay vì tệp bên trong.
    if os == Os::Mac {
        let lower = exe.to_lowercase();
        if let Some(i) = lower.find(".app/") {
            return exe[..i + 4].to_string();
        }
    }
    exe.to_string()
}

pub fn list_apps() -> AppsReport {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind());
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind());
    let ncpu = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as f32;

    let me = sysinfo::get_current_pid().unwrap_or(Pid::from_u32(0));
    let my_uid = sys.process(me).and_then(|p| p.user_id().cloned());
    let windows = window_owners();
    let wd = windir();
    let selfe = self_exe();

    let mut groups: HashMap<String, AppGroup> = HashMap::new();
    let mut other = 0u32;
    for (pid, p) in sys.processes() {
        // Bỏ luồng con (Linux) và tiến trình của tài khoản khác.
        if p.thread_kind().is_some() {
            continue;
        }
        if my_uid.is_none() || p.user_id() != my_uid.as_ref() {
            other += 1;
            continue;
        }
        let (key, gexe) = assign(&sys, *pid, me);
        let name = p.name().to_string_lossy().into_owned();
        let pexe = exe_of(p);
        let key = if key.is_empty() {
            format!("?{}", name.to_lowercase())
        } else {
            key
        };
        let wins = windows.get(&pid.as_u32()).copied().unwrap_or(0);
        let g = groups.entry(key.clone()).or_insert_with(|| {
            let shown = main_path(os(), &gexe);
            let display = if gexe.is_empty() {
                name.clone()
            } else {
                rules::display_name(os(), &gexe)
            };
            let prot = rules::protection(os(), &gexe, &name, wd.as_deref(), selfe.as_deref());
            AppGroup {
                key: key.clone(),
                name: display,
                exe: shown.clone(),
                has_window: false,
                window_count: 0,
                procs: vec![],
                memory: 0,
                cpu: 0.0,
                started_at: u64::MAX,
                protection_label: prot.map(|x| x.label().to_string()),
                protection: prot,
                keep_hint: rules::keep_hint(&gexe).map(str::to_string),
            }
        });
        // Tiến trình bị khóa thì cả ứng dụng bị khóa.
        if g.protection.is_none() && !pexe.is_empty() {
            if let Some(px) = rules::protection(os(), &pexe, &name, wd.as_deref(), selfe.as_deref())
            {
                g.protection = Some(px);
                g.protection_label = Some(px.label().to_string());
            }
        }
        g.procs.push(ProcRef {
            pid: pid.as_u32(),
            start: p.start_time(),
        });
        g.memory += p.memory();
        g.cpu += p.cpu_usage() / ncpu;
        g.started_at = g.started_at.min(p.start_time());
        g.window_count += wins;
    }
    let mut apps: Vec<AppGroup> = groups
        .into_values()
        .map(|mut g| {
            g.has_window = if os() == Os::Mac {
                mac_has_ui(&g.exe)
            } else {
                g.window_count > 0
            };
            if g.started_at == u64::MAX {
                g.started_at = 0;
            }
            g
        })
        .collect();
    apps.sort_by(|a, b| b.memory.cmp(&a.memory));
    AppsReport {
        apps,
        other_users: other,
        read_at: pcgx_core::fsmeta::now_secs(),
    }
}

/// Đọc lại các tiến trình được yêu cầu, chỉ giữ tiến trình còn đúng (số hiệu, thời điểm khởi động),
/// cùng tài khoản, và kiểm tra lại danh sách cấm. Trả lỗi nếu có tiến trình bị khóa.
fn verify(key: &str, procs: &[ProcRef]) -> Result<(System, Vec<Pid>), String> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind());
    let me = sysinfo::get_current_pid().unwrap_or(Pid::from_u32(0));
    let my_uid = sys.process(me).and_then(|p| p.user_id().cloned());
    let wd = windir();
    let selfe = self_exe();
    let mut ok = vec![];
    for r in procs {
        let pid = Pid::from_u32(r.pid);
        let Some(p) = sys.process(pid) else { continue };
        if p.start_time() != r.start {
            continue;
        }
        if pid == me || my_uid.is_none() || p.user_id() != my_uid.as_ref() {
            return Err("Có tiến trình không thuộc tài khoản của anh, tôi không đụng tới.".into());
        }
        let (k, gexe) = assign(&sys, pid, me);
        if k != key {
            continue;
        }
        let name = p.name().to_string_lossy().into_owned();
        let pexe = exe_of(p);
        let mut checks = vec![gexe.as_str()];
        if !pexe.is_empty() {
            checks.push(pexe.as_str());
        }
        for e in checks {
            if let Some(px) = rules::protection(os(), e, &name, wd.as_deref(), selfe.as_deref()) {
                return Err(format!(
                    "Ứng dụng này được bảo vệ ({}), không đóng được từ PCGX Cleaner.",
                    px.label().to_lowercase()
                ));
            }
        }
        ok.push(pid);
    }
    Ok((sys, ok))
}

/// Số tiến trình trong danh sách còn chạy.
pub fn alive(procs: &[ProcRef]) -> u32 {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    procs
        .iter()
        .filter(|r| {
            sys.process(Pid::from_u32(r.pid))
                .map(|p| p.start_time() == r.start)
                .unwrap_or(false)
        })
        .count() as u32
}

/// Đóng lịch sự: Windows gửi WM_CLOSE tới cửa sổ nhìn thấy; macOS gửi lệnh thoát chuẩn
/// cho ứng dụng có giao diện, hoặc tín hiệu dừng chuẩn (SIGTERM) cho tiến trình nền.
pub fn close(
    key: &str,
    name: &str,
    procs: &[ProcRef],
    dry_run: bool,
) -> Result<ActionResult, String> {
    let (sys, pids) = verify(key, procs)?;
    if pids.is_empty() {
        return Ok(result("gone", format!("{name} đã tắt."), 0, 0));
    }
    if dry_run {
        return Ok(result(
            "dry_run",
            format!("Chạy thử: lẽ ra đã gửi lệnh đóng tới {name}."),
            0,
            0,
        ));
    }
    close_impl(&sys, key, name, &pids)
}

#[cfg(windows)]
fn close_impl(_sys: &System, _key: &str, name: &str, pids: &[Pid]) -> Result<ActionResult, String> {
    let set: HashSet<u32> = pids.iter().map(|p| p.as_u32()).collect();
    let targets: Vec<isize> = win::visible_windows()
        .into_iter()
        .filter(|(pid, _)| set.contains(pid))
        .map(|(_, h)| h)
        .collect();
    if targets.is_empty() {
        return Ok(result(
            "no_window",
            format!("{name} không có cửa sổ để nhận lệnh đóng. Muốn tắt thì dùng Buộc tắt."),
            0,
            0,
        ));
    }
    let mut sent = 0;
    for h in &targets {
        if win::post_close(*h) {
            sent += 1;
        }
    }
    Ok(result("sent", format!("Đã gửi lệnh đóng tới {sent} cửa sổ của {name}. Nếu ứng dụng hỏi lưu, anh trả lời trên cửa sổ đó."), sent, targets.len() as u32 - sent))
}

#[cfg(target_os = "macos")]
fn close_impl(sys: &System, key: &str, name: &str, pids: &[Pid]) -> Result<ActionResult, String> {
    if key.ends_with(".app") && mac_has_ui(key) {
        if let Some(id) = mac_bundle_id(key) {
            let script = format!("tell application id \"{id}\" to quit");
            let out = std::process::Command::new("osascript")
                .arg("-e")
                .arg(&script)
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                return Ok(result("sent", format!("Đã gửi lệnh thoát tới {name}. Nếu ứng dụng hỏi lưu, anh trả lời trên cửa sổ đó."), 1, 0));
            }
            // macOS có thể hỏi quyền điều khiển ứng dụng; anh từ chối thì rơi xuống tín hiệu dừng.
        }
    }
    let mut done = 0;
    let mut failed = 0;
    for pid in pids {
        match sys
            .process(*pid)
            .and_then(|p| p.kill_with(sysinfo::Signal::Term))
        {
            Some(true) => done += 1,
            _ => failed += 1,
        }
    }
    Ok(result(
        "sent",
        format!("Đã gửi tín hiệu dừng tới {done} tiến trình của {name}."),
        done,
        failed,
    ))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn close_impl(sys: &System, _key: &str, name: &str, pids: &[Pid]) -> Result<ActionResult, String> {
    let mut done = 0;
    let mut failed = 0;
    for pid in pids {
        match sys
            .process(*pid)
            .and_then(|p| p.kill_with(sysinfo::Signal::Term))
        {
            Some(true) => done += 1,
            _ => failed += 1,
        }
    }
    Ok(result(
        "sent",
        format!("Đã gửi tín hiệu dừng tới {done} tiến trình của {name}."),
        done,
        failed,
    ))
}

/// Buộc tắt mọi tiến trình của ứng dụng. Không hoàn tác được.
pub fn force_kill(
    key: &str,
    name: &str,
    procs: &[ProcRef],
    dry_run: bool,
) -> Result<ActionResult, String> {
    let (sys, pids) = verify(key, procs)?;
    if pids.is_empty() {
        return Ok(result("gone", format!("{name} đã tắt."), 0, 0));
    }
    if dry_run {
        return Ok(result(
            "dry_run",
            format!(
                "Chạy thử: lẽ ra đã buộc tắt {} tiến trình của {name}.",
                pids.len()
            ),
            0,
            0,
        ));
    }
    let mut done = 0;
    let mut failed = 0;
    for pid in &pids {
        if sys.process(*pid).map(|p| p.kill()).unwrap_or(false) {
            done += 1;
        } else {
            failed += 1;
        }
    }
    let msg = if failed == 0 {
        format!("Đã buộc tắt {name} ({done} tiến trình).")
    } else {
        format!("Đã buộc tắt {done} tiến trình của {name}, {failed} tiến trình không tắt được (có thể cần quyền quản trị).")
    };
    Ok(result("killed", msg, done, failed))
}

fn result(status: &str, message: String, done: u32, failed: u32) -> ActionResult {
    ActionResult {
        status: status.into(),
        message,
        done,
        failed,
    }
}

/// Số cửa sổ nhìn thấy của mỗi tiến trình.
fn window_owners() -> HashMap<u32, u32> {
    #[allow(unused_mut)]
    let mut m = HashMap::new();
    #[cfg(windows)]
    for (pid, _) in win::visible_windows() {
        *m.entry(pid).or_insert(0) += 1;
    }
    m
}

/// macOS: ứng dụng có giao diện khi là gói .app và không khai báo chạy nền (LSUIElement, LSBackgroundOnly).
#[cfg(target_os = "macos")]
fn mac_has_ui(path: &str) -> bool {
    if !path.to_lowercase().ends_with(".app") {
        return false;
    }
    let info = std::path::Path::new(path).join("Contents/Info.plist");
    let Ok(v) = plist::Value::from_file(&info) else {
        return true;
    };
    let Some(d) = v.as_dictionary() else {
        return true;
    };
    let flag = |k: &str| match d.get(k) {
        Some(plist::Value::Boolean(b)) => *b,
        Some(plist::Value::String(s)) => {
            s == "1" || s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("yes")
        }
        Some(plist::Value::Integer(i)) => i.as_signed() == Some(1),
        _ => false,
    };
    !(flag("LSUIElement") || flag("LSBackgroundOnly"))
}

#[cfg(not(target_os = "macos"))]
fn mac_has_ui(_path: &str) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn mac_bundle_id(bundle: &str) -> Option<String> {
    let info = std::path::Path::new(bundle).join("Contents/Info.plist");
    let v = plist::Value::from_file(&info).ok()?;
    let id = v
        .as_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()?
        .to_string();
    // Chỉ nhận ký tự an toàn để đưa vào AppleScript.
    if !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        Some(id)
    } else {
        None
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, TRUE};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId,
        IsWindowVisible, PostMessageW, GWL_EXSTYLE, GW_OWNER, WM_CLOSE, WS_EX_TOOLWINDOW,
    };

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam as *mut Vec<(u32, isize)>);
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
            return TRUE;
        }
        if GetWindowTextLengthW(hwnd) == 0
            || (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW) != 0
        {
            return TRUE;
        }
        // Cửa sổ bị "che" (ứng dụng Store đang treo nền) không tính là nhìn thấy.
        let mut cloaked: u32 = 0;
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut _,
            4,
        );
        if hr == 0 && cloaked != 0 {
            return TRUE;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != 0 {
            out.push((pid, hwnd as isize));
        }
        TRUE
    }

    /// Cửa sổ chính nhìn thấy được trên màn hình, kèm số hiệu tiến trình sở hữu.
    pub fn visible_windows() -> Vec<(u32, isize)> {
        let mut out: Vec<(u32, isize)> = Vec::new();
        unsafe {
            EnumWindows(Some(collect), &mut out as *mut _ as LPARAM);
        }
        out
    }

    /// Gửi yêu cầu đóng như khi người dùng bấm nút X.
    pub fn post_close(h: isize) -> bool {
        unsafe { PostMessageW(h as HWND, WM_CLOSE, 0, 0) != 0 }
    }
}
