//! Trang Khởi động cùng máy (Windows). Đọc khóa Run, thư mục Startup, RunOnce,
//! tác vụ chạy khi đăng nhập và dịch vụ tự khởi động. Chỉ bật, tắt được mục Run và Startup,
//! bằng cách ghi trạng thái vào StartupApproved như Task Manager (không xóa mục nào).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    /// Nhận diện để bật, tắt: nguồn|phạm vi|tên.
    pub id: String,
    pub name: String,
    pub command: String,
    pub exe: String,
    /// run, run32, startup_folder, runonce, task, service
    pub source: String,
    /// user hoặc machine
    pub scope: String,
    pub location: String,
    pub enabled: bool,
    pub can_toggle: bool,
    pub needs_admin: bool,
    pub hint: Option<String>,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct StartupReport {
    pub supported: bool,
    pub items: Vec<StartupItem>,
    pub elevated: bool,
    pub notes: Vec<String>,
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn list(elevated: bool) -> StartupReport {
    StartupReport { supported: false, items: vec![], elevated, notes: vec![] }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn set_enabled(_id: &str, _enabled: bool, _elevated: bool) -> Result<String, String> {
    Err("Hệ điều hành này chưa được hỗ trợ.".into())
}

#[cfg(not(target_os = "macos"))]
pub fn open_login_items() -> Result<(), String> {
    Err("Chỉ có trên Mac.".into())
}

#[cfg(target_os = "macos")]
pub use mac::{list, open_login_items, set_enabled};

/// macOS: LaunchAgent của người dùng bật, tắt được bằng `launchctl disable/enable gui/<uid>/<nhãn>`
/// (không cần quyền quản trị, không xóa tệp). LaunchAgent và LaunchDaemon của cả máy chỉ để xem.
/// Login Items và Background Items do System Settings quản lý: app mở đúng trang đó.
#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use pcgx_core::startup::{mac_hint, parse_launchctl_disabled};
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    fn uid() -> u32 {
        unsafe { libc::getuid() }
    }

    fn home() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
    }

    fn disabled_map() -> std::collections::HashMap<String, bool> {
        std::process::Command::new("/bin/launchctl")
            .args(["print-disabled", &format!("gui/{}", uid())])
            .output()
            .map(|o| parse_launchctl_disabled(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    }

    struct Agent {
        label: String,
        program: String,
        plist_disabled: bool,
    }

    fn read_agent(p: &Path) -> Option<Agent> {
        let v: plist::Value = plist::from_file(p).ok()?;
        let d = v.as_dictionary()?;
        let label = d.get("Label")?.as_string()?.to_string();
        let program = d
            .get("Program")
            .and_then(|x| x.as_string())
            .map(str::to_string)
            .or_else(|| d.get("ProgramArguments").and_then(|a| a.as_array()).and_then(|a| a.first()).and_then(|x| x.as_string()).map(str::to_string))
            .unwrap_or_default();
        let plist_disabled = d.get("Disabled").and_then(|x| x.as_boolean()).unwrap_or(false);
        Some(Agent { label, program, plist_disabled })
    }

    fn running() -> HashSet<String> {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        sys.processes().values().filter_map(|p| p.exe().map(|e| e.to_string_lossy().into_owned())).collect()
    }

    fn user_dir() -> PathBuf {
        home().join("Library/LaunchAgents")
    }

    pub fn list(elevated: bool) -> StartupReport {
        let disabled = disabled_map();
        let run = running();
        let mut rep = StartupReport { supported: true, elevated, ..Default::default() };
        let sources: [(PathBuf, &str, &str, bool); 3] = [
            (user_dir(), "launch_agent", "user", true),
            (PathBuf::from("/Library/LaunchAgents"), "launch_agent", "machine", false),
            (PathBuf::from("/Library/LaunchDaemons"), "launch_daemon", "machine", false),
        ];
        for (dir, source, scope, toggle) in sources {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("plist") {
                    continue;
                }
                let Some(a) = read_agent(&p) else { continue };
                let enabled = !disabled.get(&a.label).copied().unwrap_or(a.plist_disabled);
                rep.items.push(StartupItem {
                    id: format!("{source}|{scope}|{}", a.label),
                    name: a.label.clone(),
                    command: a.program.clone(),
                    exe: a.program.clone(),
                    source: source.into(),
                    scope: scope.into(),
                    location: p.to_string_lossy().into_owned(),
                    enabled,
                    can_toggle: toggle,
                    needs_admin: false,
                    hint: mac_hint(&a.label, &a.program).map(str::to_string),
                    running: !a.program.is_empty() && run.contains(&a.program),
                });
            }
        }
        rep.notes.push("Mục trong Login Items và Background Items của System Settings do macOS quản lý, app khác không bật, tắt được. Bấm Mở Login Items để xem và tắt ở đó.".into());
        rep
    }

    pub fn set_enabled(id: &str, enabled: bool, _elevated: bool) -> Result<String, String> {
        let mut parts = id.splitn(3, '|');
        let (source, scope, label) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if source != "launch_agent" || scope != "user" || label.is_empty() {
            return Err("Mục này chỉ để xem.".into());
        }
        // Chỉ nhận nhãn của một tệp đang có trong ~/Library/LaunchAgents.
        let found = std::fs::read_dir(user_dir())
            .map_err(|e| e.to_string())?
            .flatten()
            .filter_map(|e| read_agent(&e.path()))
            .any(|a| a.label == label);
        if !found {
            return Err("Không còn thấy mục này trong ~/Library/LaunchAgents.".into());
        }
        let verb = if enabled { "enable" } else { "disable" };
        let out = std::process::Command::new("/bin/launchctl").args([verb, &format!("gui/{}/{label}", uid())]).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("launchctl báo lỗi: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(if enabled { format!("Đã bật lại {label}.") } else { format!("Đã tắt {label}. Có hiệu lực từ lần đăng nhập sau.") })
    }

    pub fn open_login_items() -> Result<(), String> {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.LoginItems-Settings.extension")
            .status()
            .map_err(|e| e.to_string())
            .map(|_| ())
    }
}

#[cfg(windows)]
pub use win::{list, set_enabled};

#[cfg(windows)]
mod win {
    use super::*;
    use pcgx_core::startup::{approved_enabled, approved_value, exe_from_command, hint, unix_to_filetime};
    use std::collections::HashSet;
    use std::os::windows::process::CommandExt;
    use winreg::enums::*;
    use winreg::{RegKey, RegValue};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
    const RUNONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
    const NO_WINDOW: u32 = 0x0800_0000;

    struct Src {
        source: &'static str,
        scope: &'static str,
        hive: &'static str,
        key: &'static str,
        approved: &'static str,
    }

    const SOURCES: &[Src] = &[
        Src { source: "run", scope: "user", hive: "HKCU", key: RUN, approved: "Run" },
        Src { source: "run", scope: "machine", hive: "HKLM", key: RUN, approved: "Run" },
        Src { source: "run32", scope: "machine", hive: "HKLM", key: RUN32, approved: "Run32" },
    ];

    fn root(hive: &str) -> RegKey {
        RegKey::predef(if hive == "HKLM" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER })
    }

    fn approved_of(hive: &str, sub: &str, name: &str) -> Option<Vec<u8>> {
        let k = root(hive).open_subkey_with_flags(format!(r"{APPROVED}\{sub}"), KEY_READ | KEY_WOW64_64KEY).ok()?;
        k.get_raw_value(name).ok().map(|v| v.bytes.into_owned())
    }

    fn running_names() -> HashSet<String> {
        let mut sys = sysinfo::System::new();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        sys.processes()
            .values()
            .filter_map(|p| p.exe().map(|e| e.to_string_lossy().to_lowercase()))
            .collect()
    }

    fn startup_dirs() -> Vec<(&'static str, &'static str, std::path::PathBuf)> {
        let mut v = vec![];
        if let Ok(a) = std::env::var("APPDATA") {
            v.push(("user", "HKCU", std::path::PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup")));
        }
        if let Ok(a) = std::env::var("ProgramData") {
            v.push(("machine", "HKLM", std::path::PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\StartUp")));
        }
        v
    }

    fn item(source: &str, scope: &str, name: &str, command: &str, location: String, enabled: bool, can_toggle: bool, running: &HashSet<String>) -> StartupItem {
        let exe = exe_from_command(command);
        let expanded = expand_env(&exe);
        StartupItem {
            id: format!("{source}|{scope}|{name}"),
            name: name.to_string(),
            command: command.to_string(),
            running: !expanded.is_empty() && running.contains(&expanded.to_lowercase()),
            hint: hint(&expanded).map(str::to_string),
            exe: expanded,
            source: source.into(),
            scope: scope.into(),
            location,
            enabled,
            can_toggle,
            needs_admin: scope == "machine",
        }
    }

    fn expand_env(s: &str) -> String {
        let mut out = s.to_string();
        for _ in 0..4 {
            let Some(a) = out.find('%') else { break };
            let Some(b) = out[a + 1..].find('%') else { break };
            let var = &out[a + 1..a + 1 + b];
            match std::env::var(var) {
                Ok(v) => out = format!("{}{}{}", &out[..a], v, &out[a + 2 + b..]),
                Err(_) => break,
            }
        }
        out
    }

    pub fn list(elevated: bool) -> StartupReport {
        let running = running_names();
        let mut rep = StartupReport { supported: true, elevated, ..Default::default() };
        for s in SOURCES {
            let Ok(k) = root(s.hive).open_subkey_with_flags(s.key, KEY_READ | KEY_WOW64_64KEY) else { continue };
            for (name, _) in k.enum_values().flatten() {
                let cmd: String = k.get_value(&name).unwrap_or_default();
                let on = approved_enabled(approved_of(s.hive, s.approved, &name).as_deref());
                rep.items.push(item(s.source, s.scope, &name, &cmd, format!(r"{}\{}", s.hive, s.key), on, true, &running));
            }
        }
        for (scope, hive, dir) in startup_dirs() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let on = approved_enabled(approved_of(hive, "StartupFolder", &name).as_deref());
                let path = e.path().to_string_lossy().into_owned();
                rep.items.push(item("startup_folder", scope, &name, &path, dir.to_string_lossy().into_owned(), on, true, &running));
            }
        }
        for hive in ["HKCU", "HKLM"] {
            let Ok(k) = root(hive).open_subkey_with_flags(RUNONCE, KEY_READ | KEY_WOW64_64KEY) else { continue };
            for (name, _) in k.enum_values().flatten() {
                let cmd: String = k.get_value(&name).unwrap_or_default();
                let scope = if hive == "HKLM" { "machine" } else { "user" };
                rep.items.push(item("runonce", scope, &name, &cmd, format!(r"{hive}\{RUNONCE}"), true, false, &running));
            }
        }
        match logon_tasks() {
            Ok(tasks) => {
                for (name, path, state, exec) in tasks {
                    let mut it = item("task", "machine", &name, &exec, format!("Task Scheduler {path}"), state != "Disabled", false, &running);
                    it.needs_admin = false;
                    rep.items.push(it);
                }
            }
            Err(e) => rep.notes.push(format!("Không đọc được Task Scheduler: {e}")),
        }
        match auto_services() {
            Ok(svcs) => {
                for (name, display, path) in svcs {
                    let mut it = item("service", "machine", &display, &path, format!("Dịch vụ {name}"), true, false, &running);
                    it.needs_admin = false;
                    rep.items.push(it);
                }
            }
            Err(e) => rep.notes.push(format!("Không đọc được danh sách dịch vụ: {e}")),
        }
        rep
    }

    fn powershell_json(script: &str) -> Result<serde_json::Value, String> {
        let out = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .creation_flags(NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("lỗi PowerShell").to_string());
        }
        let txt = String::from_utf8_lossy(&out.stdout);
        let txt = txt.trim();
        if txt.is_empty() {
            return Ok(serde_json::Value::Array(vec![]));
        }
        let v: serde_json::Value = serde_json::from_str(txt).map_err(|e| e.to_string())?;
        Ok(if v.is_array() { v } else { serde_json::Value::Array(vec![v]) })
    }

    /// Tác vụ đặt lịch chạy khi đăng nhập, bỏ các tác vụ của Microsoft. Chỉ xem.
    fn logon_tasks() -> Result<Vec<(String, String, String, String)>, String> {
        let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-ScheduledTask | Where-Object { $_.TaskPath -notlike '\\Microsoft\\*' -and ($_.Triggers | Where-Object { $_.CimClass.CimClassName -eq 'MSFT_TaskLogonTrigger' }) } | ForEach-Object { [pscustomobject]@{ n=$_.TaskName; p=$_.TaskPath; s=[string]$_.State; e=(($_.Actions | ForEach-Object { ($_.Execute + ' ' + $_.Arguments).Trim() }) -join '; ') } } | ConvertTo-Json -Compress";
        let v = powershell_json(script)?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|t| {
                        let g = |k: &str| t.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                        (g("n"), g("p"), g("s"), g("e"))
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Dịch vụ tự khởi động không nằm trong thư mục Windows. Chỉ xem.
    fn auto_services() -> Result<Vec<(String, String, String)>, String> {
        let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-CimInstance Win32_Service -Filter \"StartMode='Auto'\" | Where-Object { $_.PathName -and $_.PathName -notmatch '(?i)\\\\windows\\\\' } | ForEach-Object { [pscustomobject]@{ n=$_.Name; d=$_.DisplayName; p=$_.PathName } } | ConvertTo-Json -Compress";
        let v = powershell_json(script)?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|t| {
                        let g = |k: &str| t.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                        (g("n"), g("d"), g("p"))
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Bật hoặc tắt một mục Run hay Startup. Trả về tên mục.
    pub fn set_enabled(id: &str, enabled: bool, elevated: bool) -> Result<String, String> {
        let mut parts = id.splitn(3, '|');
        let (source, scope, name) = match (parts.next(), parts.next(), parts.next()) {
            (Some(a), Some(b), Some(c)) if !c.is_empty() => (a, b, c),
            _ => return Err("Mục khởi động không hợp lệ.".into()),
        };
        let (hive, sub) = match (source, scope) {
            ("run", "user") => ("HKCU", "Run"),
            ("run", "machine") => ("HKLM", "Run"),
            ("run32", "machine") => ("HKLM", "Run32"),
            ("startup_folder", "user") => ("HKCU", "StartupFolder"),
            ("startup_folder", "machine") => ("HKLM", "StartupFolder"),
            _ => return Err("Mục này chỉ xem được, chưa bật tắt từ PCGX Cleaner.".into()),
        };
        if hive == "HKLM" && !elevated {
            return Err("Mục này áp dụng cho cả máy, cần mở lại PCGX Cleaner với quyền quản trị.".into());
        }
        // Mục phải còn tồn tại đúng chỗ, tránh ghi trạng thái cho một tên lạ.
        let exists = match source {
            "startup_folder" => startup_dirs().into_iter().any(|(sc, _, d)| sc == scope && d.join(name).exists()),
            _ => {
                let key = if source == "run32" { RUN32 } else { RUN };
                root(hive)
                    .open_subkey_with_flags(key, KEY_READ | KEY_WOW64_64KEY)
                    .map(|k| k.get_raw_value(name).is_ok())
                    .unwrap_or(false)
            }
        };
        if !exists {
            return Err("Không còn thấy mục này. Anh bấm Làm mới để đọc lại danh sách.".into());
        }
        let (k, _) = root(hive)
            .create_subkey_with_flags(format!(r"{APPROVED}\{sub}"), KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY)
            .map_err(|e| format!("Không mở được khóa StartupApproved: {e}"))?;
        let bytes = approved_value(enabled, unix_to_filetime(pcgx_core::fsmeta::now_secs()));
        k.set_raw_value(name, &RegValue { bytes: bytes.into(), vtype: REG_BINARY })
            .map_err(|e| format!("Không ghi được trạng thái: {e}"))?;
        Ok(name.to_string())
    }
}
