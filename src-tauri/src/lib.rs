//! Lớp ứng dụng Tauri: nối lõi pcgx-core với giao diện.
//! Giai đoạn 1: chỉ có các lệnh đọc (quét, phân tích, mở thư mục chứa).

use pcgx_core::analyze::{analyze_disk, AnalyzeOptions, DiskReport};
use pcgx_core::rules::{builtin_rules_current, RuleSet};
use pcgx_core::scan::{quick_scan, ScanOptions, ScanReport};
use pcgx_core::{Env, Protector};
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

mod elevation;

#[derive(Default)]
struct AppState {
    cancel: Arc<AtomicBool>,
    busy: Arc<AtomicBool>,
}

#[derive(Serialize)]
struct SystemInfo {
    os: &'static str,
    app_version: String,
    rules_version: String,
    rules_count: usize,
    elevated: bool,
}

#[derive(Serialize)]
struct DriveInfo {
    mount: String,
    name: String,
    file_system: String,
    total: u64,
    available: u64,
    removable: bool,
    is_system: bool,
}

fn os_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

#[tauri::command]
fn system_info(app: AppHandle) -> SystemInfo {
    let rules = builtin_rules_current();
    SystemInfo {
        os: os_name(),
        app_version: app.package_info().version.to_string(),
        rules_version: rules.version.clone(),
        rules_count: rules.rules.len(),
        elevated: elevation::is_elevated(),
    }
}

#[tauri::command]
fn get_rules() -> RuleSet {
    builtin_rules_current()
}

#[tauri::command]
fn list_drives() -> Vec<DriveInfo> {
    let env = Env::from_system();
    let system_drive = env
        .get("SYSTEMDRIVE")
        .map(|d| format!("{}\\", d.trim_end_matches('\\')).to_lowercase())
        .unwrap_or_else(|| "/".to_string());
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut seen = HashSet::new();
    let mut out: Vec<DriveInfo> = disks
        .list()
        .iter()
        .filter_map(|d| {
            let mount = d.mount_point().to_string_lossy().into_owned();
            // macOS liệt kê nhiều phân vùng hệ thống ẩn; chỉ giữ ổ khởi động và ổ gắn ngoài.
            if cfg!(target_os = "macos") && mount != "/" && !mount.starts_with("/Volumes/") {
                return None;
            }
            if d.total_space() == 0 || !seen.insert(mount.clone()) {
                return None;
            }
            Some(DriveInfo {
                is_system: mount.to_lowercase() == system_drive,
                name: d.name().to_string_lossy().into_owned(),
                file_system: d.file_system().to_string_lossy().into_owned(),
                total: d.total_space(),
                available: d.available_space(),
                removable: d.is_removable(),
                mount,
            })
        })
        .collect();
    out.sort_by(|a, b| b.is_system.cmp(&a.is_system).then(a.mount.cmp(&b.mount)));
    out
}

fn running_processes() -> HashSet<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect()
}

/// Đánh dấu bận; trả lỗi nếu đang có một lượt quét khác.
fn begin(state: &AppState) -> Result<(), String> {
    if state.busy.swap(true, Ordering::SeqCst) {
        return Err("Đang có một lượt quét khác chạy. Anh chờ xong hoặc bấm Dừng.".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
async fn run_quick_scan(app: AppHandle, state: State<'_, AppState>) -> Result<ScanReport, String> {
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env);
        let rules = builtin_rules_current();
        let opts = ScanOptions {
            running_processes: running_processes(),
            now: 0,
            elevated: elevation::is_elevated(),
        };
        quick_scan(&rules, &env, &prot, &opts, &cancel, |p| {
            let _ = app.emit("scan-progress", &p);
        })
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Lượt quét bị lỗi: {e}"))
}

#[tauri::command]
async fn run_analyze(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<DiskReport, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("Không mở được {path}"));
    }
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env);
        let rules = builtin_rules_current();
        analyze_disk(&root, &rules, &env, &prot, &AnalyzeOptions::default(), &cancel, |p| {
            let _ = app.emit("analyze-progress", &p);
        })
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Phân tích bị lỗi: {e}"))
}

#[tauri::command]
fn cancel_job(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Mở Explorer hoặc Finder tại tệp được chọn. Không mở hay chạy tệp.
#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("Tệp hoặc thư mục không còn tồn tại.".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(&p).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            system_info,
            get_rules,
            list_drives,
            run_quick_scan,
            run_analyze,
            cancel_job,
            reveal_path
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được PCGX Cleaner");
}
