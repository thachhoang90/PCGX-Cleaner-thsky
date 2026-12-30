//! Lớp ứng dụng Tauri: nối lõi pcgx-core với giao diện.
//! Giai đoạn 2: dọn rác, cách ly, lịch sử, khôi phục và cài đặt.
//! Giai đoạn 3: sơ đồ khối, thùng rác, tệp trùng. Giai đoạn 4: tác vụ hệ thống.

use pcgx_core::analyze::{analyze_disk, AnalyzeOptions, DiskReport};
use pcgx_core::clean::{clean, CleanOptions, CleanReport, CleanRequest};
use pcgx_core::dupes::{find_duplicates, DupReport};
use pcgx_core::history::{Action, JournalEntry, QuarantineItem, RestoreReport, Session, SessionSummary, Store};
use pcgx_core::trash::trash_allowed;
use pcgx_core::rules::RuleSet;
use pcgx_core::scan::{quick_scan, ScanOptions, ScanReport};
use pcgx_core::{Env, Protector};
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

mod elevation;
mod procs;
mod locks;
mod startup;
mod bins;
mod schedule;
mod uninstall;
mod settings;
mod systask;
mod rulesupd;
use settings::Settings;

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
    /// macOS: đã bật Full Disk Access chưa. None trên hệ điều hành khác hoặc không xác định được.
    full_disk_access: Option<bool>,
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
    let rules = rulesupd::current(&app);
    SystemInfo {
        os: os_name(),
        app_version: app.package_info().version.to_string(),
        rules_version: rules.version.clone(),
        rules_count: rules.rules.len(),
        elevated: elevation::is_elevated(),
        full_disk_access: full_disk_access(),
    }
}

fn full_disk_access() -> Option<bool> {
    #[cfg(target_os = "macos")]
    return systask::mac::full_disk_access();
    #[allow(unreachable_code)]
    None
}

#[tauri::command]
fn get_rules(app: AppHandle) -> RuleSet {
    rulesupd::current(&app)
}

#[tauri::command]
fn rules_info(app: AppHandle) -> rulesupd::RulesInfo {
    rulesupd::info(&app)
}

#[tauri::command]
fn apply_rules_update(app: AppHandle, json: String, sig: String) -> Result<String, String> {
    rulesupd::apply(&app, &json, &sig)
}

#[tauri::command]
fn reset_rules(app: AppHandle) -> Result<(), String> {
    rulesupd::reset(&app)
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
    let settings = Settings::load(&app);
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
        let rules = rulesupd::current(&app);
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
    let settings = Settings::load(&app);
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
        let rules = rulesupd::current(&app);
        let rep = analyze_disk(&root, &rules, &env, &prot, &AnalyzeOptions::default(), &cancel, |p| {
            let _ = app.emit("analyze-progress", &p);
        });
        // Lưu kết quả đủ để lần sau mở lại không phải phân tích lại.
        if !rep.cancelled {
            save_analysis(&app, &path, &rep);
        }
        rep
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Phân tích bị lỗi: {e}"))
}

fn analysis_file(app: &AppHandle, path: &str) -> Option<PathBuf> {
    let key: String = path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let key = if key.trim_matches('_').is_empty() { "root".to_string() } else { key };
    app.path().app_local_data_dir().ok().map(|d| d.join("analysis").join(format!("{key}.json")))
}

fn save_analysis(app: &AppHandle, path: &str, rep: &DiskReport) {
    let Some(file) = analysis_file(app, path) else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let doc = serde_json::json!({ "path": path, "analyzed_at": pcgx_core::fsmeta::now_secs(), "report": rep });
    if let Ok(bytes) = serde_json::to_vec(&doc) {
        // Ghi ra tệp tạm rồi đổi tên, để không bao giờ để lại tệp ghi dở.
        let tmp = file.with_extension("json.tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
}

/// Kết quả phân tích lần trước của một ổ hoặc thư mục, nếu có. Bỏ khỏi danh sách tệp lớn
/// những tệp đã không còn (đã xóa hay chuyển vào thùng rác sau lần phân tích).
#[tauri::command]
async fn last_analysis(app: AppHandle, path: String) -> Result<Option<serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let file = analysis_file(&app, &path)?;
        let mut doc: serde_json::Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        if doc.get("path").and_then(|p| p.as_str()) != Some(path.as_str()) {
            return None;
        }
        if let Some(files) = doc.pointer_mut("/report/top_files").and_then(|f| f.as_array_mut()) {
            files.retain(|f| f.get("path").and_then(|p| p.as_str()).map(|p| std::fs::symlink_metadata(p).is_ok()).unwrap_or(false));
        }
        Some(doc)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_clean(app: AppHandle, state: State<'_, AppState>, request: CleanRequest) -> Result<CleanReport, String> {
    let settings = Settings::load(&app);
    let store = store(&app)?;
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
        let rules = rulesupd::current(&app);
        // Các lựa chọn an toàn lấy từ Cài đặt đã lưu, không lấy từ giao diện.
        let req = CleanRequest {
            dry_run: settings.dry_run,
            safe_action: settings.safe_action,
            expert_mode: settings.expert_mode,
            danger_ack: if settings.expert_mode { request.danger_ack } else { vec![] },
            delete_locked_on_reboot: settings.delete_locked_on_reboot,
            ..request
        };
        let opts = CleanOptions {
            running_processes: running_processes(),
            now: 0,
            session_id: String::new(),
            elevated: elevation::is_elevated(),
        };
        clean(&rules, &env, &prot, &req, &opts, &store, &cancel, |p| {
            let _ = app.emit("clean-progress", &p);
        })
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Lượt dọn bị lỗi: {e}"))
}

#[tauri::command]
async fn run_duplicates(app: AppHandle, state: State<'_, AppState>, path: String, min_size_mb: u64) -> Result<DupReport, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("Không mở được {path}"));
    }
    let settings = Settings::load(&app);
    begin(&state)?;
    let cancel = state.cancel.clone();
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
        find_duplicates(&root, &prot, min_size_mb.max(1) * 1024 * 1024, &cancel, |p| {
            let _ = app.emit("dupes-progress", &p);
        })
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Tìm tệp trùng bị lỗi: {e}"))
}

#[derive(Serialize)]
struct Refused {
    path: String,
    reason: String,
}

#[derive(Serialize)]
struct TrashReport {
    trashed: u64,
    trashed_size: u64,
    refused: Vec<Refused>,
}

/// Chuyển tệp của người dùng vào thùng rác của hệ điều hành. Kiểm tra vùng cấm từng tệp.
#[tauri::command]
async fn trash_files(app: AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> Result<TrashReport, String> {
    let settings = Settings::load(&app);
    let store = store(&app)?;
    begin(&state)?;
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let env = Env::from_system();
        let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
        let mut rep = TrashReport { trashed: 0, trashed_size: 0, refused: vec![] };
        let mut entries = vec![];
        for p in paths {
            let path = PathBuf::from(&p);
            if let Err(reason) = trash_allowed(&path, &prot) {
                rep.refused.push(Refused { path: p, reason });
                continue;
            }
            let size = std::fs::symlink_metadata(&path).map(|m| m.len()).unwrap_or(0);
            match trash::delete(&path) {
                Ok(()) => {
                    rep.trashed += 1;
                    rep.trashed_size += size;
                    entries.push(JournalEntry { rule_id: "user".into(), path: p, size, action: Action::Trashed, restored: false, purged: false });
                }
                Err(e) => rep.refused.push(Refused { path: p, reason: format!("Không chuyển được: {e}") }),
            }
        }
        if !entries.is_empty() {
            let now = pcgx_core::fsmeta::now_secs();
            let _ = store.save(&Session {
                id: pcgx_core::clean::new_session_id(now),
                started_at: now,
                finished_at: now,
                dry_run: false,
                deleted_size: 0,
                deleted_count: 0,
                quarantined_size: 0,
                quarantined_count: 0,
                skipped_count: rep.refused.len() as u64,
                trashed_size: rep.trashed_size,
                trashed_count: rep.trashed,
                reboot_count: 0,
                reboot_size: 0,
                task: None,
                note: None,
                entries,
            });
        }
        rep
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Lỗi khi chuyển vào thùng rác: {e}"))
}

// ---------- Giai đoạn 4: tác vụ hệ thống ----------

const ONLY_WINDOWS: &str = "Tác vụ này chỉ có trên Windows.";
const NEED_ADMIN: &str = "Cần mở lại PCGX Cleaner với quyền quản trị trước.";

#[tauri::command]
async fn system_tasks_status() -> Result<systask::SysStatus, String> {
    #[cfg(windows)]
    {
        let elevated = elevation::is_elevated();
        return tauri::async_runtime::spawn_blocking(move || systask::win::status(elevated))
            .await
            .map_err(|e| e.to_string());
    }
    #[cfg(target_os = "macos")]
    {
        return tauri::async_runtime::spawn_blocking(systask::mac::status).await.map_err(|e| e.to_string());
    }
    #[allow(unreachable_code)]
    Ok(systask::SysStatus { elevated: elevation::is_elevated(), ..Default::default() })
}

/// macOS: mở trang Full Disk Access trong System Settings.
#[tauri::command]
fn open_full_disk_access() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return systask::mac::open_fda_settings();
    #[allow(unreachable_code)]
    Err("Chỉ có trên macOS.".into())
}

#[tauri::command]
fn relaunch_as_admin(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.busy.load(Ordering::SeqCst) {
        return Err("Đang có một tác vụ chạy, anh đợi xong rồi mở lại.".into());
    }
    #[cfg(windows)]
    {
        systask::win::relaunch_as_admin()?;
        app.exit(0);
        return Ok(());
    }
    #[allow(unreachable_code)]
    {
        let _ = app;
        Err(ONLY_WINDOWS.into())
    }
}

/// Ghi một tác vụ hệ thống vào Lịch sử.
#[allow(dead_code)]
fn journal_task(store: &Store, rep: &systask::SysReport, entries: Vec<JournalEntry>) {
    if rep.dry_run || (!rep.ok && entries.is_empty()) {
        return;
    }
    let now = pcgx_core::fsmeta::now_secs();
    let _ = store.save(&Session {
        id: pcgx_core::clean::new_session_id(now),
        started_at: now,
        finished_at: now,
        dry_run: false,
        deleted_size: rep.freed,
        deleted_count: entries.len() as u64,
        quarantined_size: 0,
        quarantined_count: 0,
        skipped_count: 0,
        trashed_size: 0,
        trashed_count: 0,
        reboot_count: 0,
        reboot_size: 0,
        task: Some(rep.task.clone()),
        note: Some(rep.message.clone()),
        entries,
    });
}

#[tauri::command]
async fn run_system_task(
    app: AppHandle,
    state: State<'_, AppState>,
    task: String,
    ack: bool,
    dates: Option<Vec<String>>,
) -> Result<systask::SysReport, String> {
    if !cfg!(windows) && !cfg!(target_os = "macos") {
        return Err(ONLY_WINDOWS.into());
    }
    // Windows: cả app phải chạy với quyền quản trị. macOS: hỏi mật khẩu từng tác vụ.
    if cfg!(windows) && !elevation::is_elevated() {
        return Err(NEED_ADMIN.into());
    }
    if task == "tm_snapshots" && !ack {
        return Err("Anh cần tích xác nhận trước khi xóa ảnh chụp của Time Machine.".into());
    }
    if task == "winold" && !ack {
        return Err("Anh cần tích xác nhận đã hiểu sẽ không quay về được bản Windows cũ.".into());
    }
    let settings = Settings::load(&app);
    let store = store(&app)?;
    begin(&state)?;
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(move || -> Result<systask::SysReport, String> {
        #[cfg(windows)]
        {
            use systask::{win, SysProgress};
            let _ = &dates;
            let emit = |name: &str, step: &str, percent: Option<f32>| {
                let _ = app.emit("systask-progress", SysProgress { task: name.into(), step: step.into(), percent });
            };
            let dry = settings.dry_run;
            return match task.as_str() {
                "wu" => {
                    let env = Env::from_system();
                    let prot = Protector::builtin(&env).with_keep(&settings.keep_dirs);
                    let (rep, entries) = win::clean_wu(&prot, dry, &|s| emit("wu", s, None));
                    journal_task(&store, &rep, entries);
                    Ok(rep)
                }
                "dism" => {
                    let rep = win::dism_cleanup(dry, &|p, line| emit("dism", line, p));
                    journal_task(&store, &rep, vec![]);
                    Ok(rep)
                }
                "winold" => {
                    let rep = win::remove_winold(dry, &|s| emit("winold", s, None));
                    journal_task(&store, &rep, vec![]);
                    Ok(rep)
                }
                _ => Err("Không có tác vụ này.".into()),
            };
        }
        #[cfg(target_os = "macos")]
        {
            use systask::mac;
            let dry = settings.dry_run;
            let _ = &app;
            return match task.as_str() {
                "mac_logs" => {
                    let rep = mac::clean_syslogs(dry);
                    journal_task(&store, &rep, vec![]);
                    Ok(rep)
                }
                "tm_snapshots" => {
                    let rep = mac::delete_snapshots(&dates.unwrap_or_default(), dry);
                    journal_task(&store, &rep, vec![]);
                    Ok(rep)
                }
                _ => Err("Không có tác vụ này.".into()),
            };
        }
        #[allow(unreachable_code)]
        {
            let _ = (app, settings, store, task, dates);
            Err(ONLY_WINDOWS.into())
        }
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| format!("Tác vụ hệ thống bị lỗi: {e}"))?
}

#[tauri::command]
async fn dism_analyze(state: State<'_, AppState>) -> Result<systask::DismAnalysis, String> {
    if !cfg!(windows) {
        return Err(ONLY_WINDOWS.into());
    }
    if !elevation::is_elevated() {
        return Err(NEED_ADMIN.into());
    }
    begin(&state)?;
    let busy = state.busy.clone();
    let res = tauri::async_runtime::spawn_blocking(|| -> Result<systask::DismAnalysis, String> {
        #[cfg(windows)]
        return systask::win::dism_analyze();
        #[allow(unreachable_code)]
        Err(ONLY_WINDOWS.into())
    })
    .await;
    busy.store(false, Ordering::SeqCst);
    res.map_err(|e| e.to_string())?
}

fn store(app: &AppHandle) -> Result<Store, String> {
    app.path()
        .app_local_data_dir()
        .map(Store::new)
        .map_err(|e| format!("Không tìm thấy thư mục dữ liệu của ứng dụng: {e}"))
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Settings {
    Settings::load(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    settings.save(&app)
}

#[tauri::command]
fn list_history(app: AppHandle) -> Result<Vec<SessionSummary>, String> {
    let s = Settings::load(&app);
    Ok(store(&app)?.summaries(s.quarantine_days))
}

#[tauri::command]
fn list_quarantine(app: AppHandle) -> Result<Vec<QuarantineItem>, String> {
    let s = Settings::load(&app);
    Ok(store(&app)?.quarantine_items(s.quarantine_days))
}

#[tauri::command]
fn restore_items(app: AppHandle, state: State<'_, AppState>, session_id: String, indexes: Vec<usize>) -> Result<RestoreReport, String> {
    begin(&state)?;
    let r = store(&app).and_then(|st| st.restore(&session_id, &indexes).map_err(|e| e.to_string()));
    state.busy.store(false, Ordering::SeqCst);
    r
}

#[tauri::command]
fn purge_items(app: AppHandle, state: State<'_, AppState>, session_id: String, indexes: Vec<usize>) -> Result<u64, String> {
    begin(&state)?;
    let r = store(&app).and_then(|st| st.purge(&session_id, &indexes).map_err(|e| e.to_string()));
    state.busy.store(false, Ordering::SeqCst);
    r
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

/// Mở một thư mục trong Explorer hoặc Finder. Chỉ nhận thư mục có thật, không mở hay chạy tệp.
#[tauri::command]
fn open_dir(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let md = std::fs::symlink_metadata(&p).map_err(|_| "Thư mục không còn tồn tại.".to_string())?;
    if !md.is_dir() {
        return Err("Đây không phải thư mục.".into());
    }
    tauri_plugin_opener::open_path(&p, None::<&str>).map_err(|e| e.to_string())
}

/// Danh sách ứng dụng của tài khoản đang đăng nhập, gộp theo ứng dụng.
#[tauri::command]
async fn list_apps() -> Result<procs::AppsReport, String> {
    tauri::async_runtime::spawn_blocking(procs::list_apps)
        .await
        .map_err(|e| e.to_string())
}

/// Số tiến trình còn chạy trong danh sách (để biết ứng dụng đã đóng chưa).
#[tauri::command]
async fn apps_alive(procs: Vec<procs::ProcRef>) -> Result<u32, String> {
    tauri::async_runtime::spawn_blocking(move || procs::alive(&procs))
        .await
        .map_err(|e| e.to_string())
}

/// Ghi lần đóng hay buộc tắt ứng dụng vào Lịch sử (không ghi lần chạy thử).
fn journal_app_action(app: &AppHandle, task: &str, r: &procs::ActionResult) {
    if r.status != "sent" && r.status != "killed" {
        return;
    }
    if let Ok(st) = store(app) {
        let now = pcgx_core::fsmeta::now_secs();
        let _ = st.save(&Session {
            id: pcgx_core::clean::new_session_id(now),
            started_at: now,
            finished_at: now,
            dry_run: false,
            deleted_size: 0,
            deleted_count: 0,
            quarantined_size: 0,
            quarantined_count: 0,
            skipped_count: 0,
            trashed_size: 0,
            trashed_count: 0,
            reboot_count: 0,
            reboot_size: 0,
            task: Some(task.to_string()),
            note: Some(r.message.clone()),
            entries: vec![],
        });
    }
}

/// Đóng lịch sự một ứng dụng. Lõi kiểm tra lại từng tiến trình trước khi gửi lệnh.
#[tauri::command]
async fn close_app(
    app: AppHandle,
    key: String,
    name: String,
    procs: Vec<procs::ProcRef>,
) -> Result<procs::ActionResult, String> {
    let dry = Settings::load(&app).dry_run;
    let r = tauri::async_runtime::spawn_blocking(move || procs::close(&key, &name, &procs, dry))
        .await
        .map_err(|e| e.to_string())??;
    journal_app_action(&app, "Đóng ứng dụng", &r);
    Ok(r)
}

/// Buộc tắt một ứng dụng. Giao diện phải hỏi xác nhận trước; `ack` là xác nhận đó.
#[tauri::command]
async fn kill_app(
    app: AppHandle,
    key: String,
    name: String,
    procs: Vec<procs::ProcRef>,
    ack: bool,
) -> Result<procs::ActionResult, String> {
    if !ack {
        return Err("Cần xác nhận trước khi buộc tắt.".into());
    }
    let dry = Settings::load(&app).dry_run;
    let r =
        tauri::async_runtime::spawn_blocking(move || procs::force_kill(&key, &name, &procs, dry))
            .await
            .map_err(|e| e.to_string())??;
    journal_app_action(&app, "Buộc tắt ứng dụng", &r);
    Ok(r)
}

// ---------- Bản 1.3: khởi động cùng máy, tệp cứng đầu, bản xem trước của dự án ----------

/// Ghi một thao tác vào Lịch sử dưới dạng tác vụ.
fn journal_simple(app: &AppHandle, task: &str, note: String, entries: Vec<JournalEntry>, trashed_size: u64, reboot_size: u64) {
    let Ok(st) = store(app) else { return };
    let now = pcgx_core::fsmeta::now_secs();
    let trashed_count = entries.iter().filter(|e| e.action == Action::Trashed).count() as u64;
    let reboot_count = entries.iter().filter(|e| e.action == Action::DeleteOnReboot).count() as u64;
    let deleted: Vec<&JournalEntry> = entries.iter().filter(|e| e.action == Action::Deleted).collect();
    let deleted_size = deleted.iter().map(|e| e.size).sum();
    let deleted_count = deleted.len() as u64;
    let _ = st.save(&Session {
        id: pcgx_core::clean::new_session_id(now),
        started_at: now,
        finished_at: now,
        dry_run: false,
        deleted_size,
        deleted_count,
        quarantined_size: 0,
        quarantined_count: 0,
        skipped_count: 0,
        trashed_size,
        trashed_count,
        reboot_count,
        reboot_size,
        task: Some(task.to_string()),
        note: Some(note),
        entries,
    });
}

#[tauri::command]
async fn startup_list() -> Result<startup::StartupReport, String> {
    let elevated = elevation::is_elevated();
    tauri::async_runtime::spawn_blocking(move || startup::list(elevated)).await.map_err(|e| e.to_string())
}

/// Bật hoặc tắt một mục khởi động (ghi StartupApproved như Task Manager, không xóa mục).
#[tauri::command]
async fn startup_set(app: AppHandle, id: String, name: String, location: String, enabled: bool) -> Result<String, String> {
    if Settings::load(&app).dry_run {
        return Ok(format!("Chạy thử: lẽ ra đã {} {name}.", if enabled { "bật" } else { "tắt" }));
    }
    let elevated = elevation::is_elevated();
    let id2 = id.clone();
    tauri::async_runtime::spawn_blocking(move || startup::set_enabled(&id2, enabled, elevated)).await.map_err(|e| e.to_string())??;
    let task = if enabled { "Bật khởi động cùng máy" } else { "Tắt khởi động cùng máy" };
    journal_simple(&app, task, format!("{name} ({location})"), vec![], 0, 0);
    Ok(format!("Đã {} {name}. Thay đổi có hiệu lực từ lần đăng nhập sau.", if enabled { "bật" } else { "tắt" }))
}

fn user_protector(app: &AppHandle) -> Protector {
    let settings = Settings::load(app);
    Protector::builtin(&Env::from_system()).with_keep(&settings.keep_dirs)
}

#[tauri::command]
async fn stubborn_check(app: AppHandle, paths: Vec<String>) -> Result<Vec<locks::Diagnosis>, String> {
    let prot = user_protector(&app);
    tauri::async_runtime::spawn_blocking(move || paths.iter().map(|p| locks::diagnose(p, &prot)).collect())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stubborn_remove(app: AppHandle, path: String, method: String) -> Result<String, String> {
    let m = locks::Method::parse(&method).ok_or("Cách xóa không hợp lệ.")?;
    let prot = user_protector(&app);
    if Settings::load(&app).dry_run {
        return Ok(format!("Chạy thử: lẽ ra đã {}: {path}", m.label()));
    }
    let elevated = elevation::is_elevated();
    let p2 = path.clone();
    let (msg, size) = tauri::async_runtime::spawn_blocking(move || {
        let size = locks::diagnose(&p2, &prot).size;
        locks::remove(&p2, m, &prot, elevated).map(|msg| (msg, size))
    })
    .await
    .map_err(|e| e.to_string())??;
    let action = match m {
        locks::Method::OnReboot => Action::DeleteOnReboot,
        locks::Method::DeleteLongPath => Action::Deleted,
        _ => Action::Trashed,
    };
    let (ts, rs) = match action {
        Action::Trashed => (size, 0),
        Action::DeleteOnReboot => (0, size),
        _ => (0, 0),
    };
    let entry = JournalEntry { rule_id: "stubborn".into(), path: path.clone(), size, action, restored: false, purged: false };
    journal_simple(&app, "Xóa tệp cứng đầu", msg.clone(), vec![entry], ts, rs);
    Ok(msg)
}

/// Ứng dụng chứa một tiến trình, để trang Tệp cứng đầu mời đóng ứng dụng đang giữ tệp.
#[tauri::command]
async fn app_of_pid(pid: u32) -> Result<Option<procs::AppGroup>, String> {
    tauri::async_runtime::spawn_blocking(move || procs::list_apps().apps.into_iter().find(|a| a.procs.iter().any(|p| p.pid == pid)))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn find_previews(app: AppHandle, dir: String) -> Result<Vec<pcgx_core::previews::PreviewDir>, String> {
    let prot = user_protector(&app);
    tauri::async_runtime::spawn_blocking(move || pcgx_core::previews::find_previews(std::path::Path::new(&dir), &prot))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn trash_previews(app: AppHandle, paths: Vec<String>) -> Result<TrashReport, String> {
    let prot = user_protector(&app);
    let dry = Settings::load(&app).dry_run;
    let rep = tauri::async_runtime::spawn_blocking(move || {
        let mut rep = TrashReport { trashed: 0, trashed_size: 0, refused: vec![] };
        let mut entries = vec![];
        for p in paths {
            let path = PathBuf::from(&p);
            if let Err(reason) = pcgx_core::previews::preview_trash_allowed(&path, &prot) {
                rep.refused.push(Refused { path: p, reason });
                continue;
            }
            let size = locks::diagnose(&p, &prot).size;
            if dry {
                rep.trashed += 1;
                rep.trashed_size += size;
                continue;
            }
            match trash::delete(&path) {
                Ok(()) => {
                    rep.trashed += 1;
                    rep.trashed_size += size;
                    entries.push(JournalEntry { rule_id: "previews".into(), path: p, size, action: Action::Trashed, restored: false, purged: false });
                }
                Err(e) => rep.refused.push(Refused { path: p, reason: format!("Không chuyển được: {e}") }),
            }
        }
        (rep, entries)
    })
    .await
    .map_err(|e| e.to_string())?;
    let (rep, entries) = rep;
    if !entries.is_empty() {
        journal_simple(&app, "Bản xem trước của dự án", format!("Chuyển {} thư mục bản xem trước vào thùng rác", entries.len()), entries, rep.trashed_size, 0);
    }
    Ok(rep)
}

#[derive(serde::Serialize)]
struct LaunchResult {
    launched: bool,
    message: String,
    app: Option<pcgx_core::uninstall::InstalledApp>,
}

#[tauri::command]
async fn uninstall_list() -> Result<uninstall::AppsList, String> {
    tauri::async_runtime::spawn_blocking(uninstall::list).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn uninstall_run(app: AppHandle, id: String) -> Result<LaunchResult, String> {
    if Settings::load(&app).dry_run {
        let name = uninstall::list().apps.into_iter().find(|a| a.id == id).map(|a| a.name).unwrap_or_default();
        return Ok(LaunchResult { launched: false, message: format!("Chạy thử: lẽ ra đã mở trình gỡ của {name}. Tắt Chạy thử trong Cài đặt để gỡ thật."), app: None });
    }
    let a = tauri::async_runtime::spawn_blocking(move || uninstall::launch(&id)).await.map_err(|e| e.to_string())??;
    let msg = format!("Đã mở trình gỡ của {}", a.name);
    journal_simple(&app, "Gỡ phần mềm", msg.clone(), vec![], 0, 0);
    Ok(LaunchResult { launched: true, message: msg, app: Some(a) })
}

#[tauri::command]
async fn uninstall_leftovers(app: AppHandle, id: String) -> Result<uninstall::LeftoverReport, String> {
    let a = uninstall::launched(&id).ok_or("Chưa mở trình gỡ của phần mềm này trong lần chạy app này.")?;
    let prot = user_protector(&app);
    tauri::async_runtime::spawn_blocking(move || uninstall::leftovers(&a, &prot)).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn open_store_apps() -> Result<(), String> {
    uninstall::open_store_settings()
}

#[tauri::command]
async fn trash_leftovers(app: AppHandle, name: String, paths: Vec<String>) -> Result<TrashReport, String> {
    let prot = user_protector(&app);
    let dry = Settings::load(&app).dry_run;
    let (rep, entries) = tauri::async_runtime::spawn_blocking(move || {
        let mut rep = TrashReport { trashed: 0, trashed_size: 0, refused: vec![] };
        let mut entries = vec![];
        for p in paths {
            let path = PathBuf::from(&p);
            if !uninstall::was_found(&p) {
                rep.refused.push(Refused { path: p, reason: "Không nằm trong danh sách phần còn sót app đã tìm.".into() });
                continue;
            }
            if let Err(reason) = pcgx_core::uninstall::leftover_trash_allowed(&path, &prot) {
                rep.refused.push(Refused { path: p, reason });
                continue;
            }
            let size = locks::diagnose(&p, &prot).size;
            if dry {
                rep.trashed += 1;
                rep.trashed_size += size;
                continue;
            }
            match trash::delete(&path) {
                Ok(()) => {
                    rep.trashed += 1;
                    rep.trashed_size += size;
                    entries.push(JournalEntry { rule_id: "leftovers".into(), path: p, size, action: Action::Trashed, restored: false, purged: false });
                }
                Err(e) => rep.refused.push(Refused { path: p, reason: format!("Không chuyển được: {e}") }),
            }
        }
        (rep, entries)
    })
    .await
    .map_err(|e| e.to_string())?;
    if !entries.is_empty() {
        journal_simple(&app, "Phần còn sót sau khi gỡ", format!("{name}: chuyển {} mục vào thùng rác", entries.len()), entries, rep.trashed_size, 0);
    }
    Ok(rep)
}

/// Lượt dọn theo lịch, không giao diện (gọi từ main khi có tham số --auto-clean).
pub fn auto_clean() -> i32 {
    schedule::run_headless()
}

#[tauri::command]
fn schedule_status(app: AppHandle) -> schedule::ScheduleStatus {
    let s = Settings::load(&app);
    let dir = app.path().app_local_data_dir().ok();
    schedule::status(dir.as_deref(), &s.schedule)
}

#[tauri::command]
async fn set_schedule(app: AppHandle, schedule: pcgx_core::schedule::Schedule) -> Result<schedule::ScheduleStatus, String> {
    let sched = schedule.normalized();
    let s2 = sched.clone();
    tauri::async_runtime::spawn_blocking(move || schedule::apply(&s2)).await.map_err(|e| e.to_string())??;
    let mut settings = Settings::load(&app);
    settings.schedule = sched.clone();
    settings.save(&app)?;
    journal_simple(&app, "Lịch dọn tự động", if sched.enabled { format!("Bật lịch: {}", sched.describe()) } else { "Tắt lịch dọn tự động".into() }, vec![], 0, 0);
    let dir = app.path().app_local_data_dir().ok();
    Ok(schedule::status(dir.as_deref(), &sched))
}

#[tauri::command]
fn open_login_items() -> Result<(), String> {
    startup::open_login_items()
}

#[tauri::command]
fn low_disks(app: AppHandle) -> Vec<String> {
    schedule::low_disks(Settings::load(&app).low_disk_gb)
}

fn downloads_dir() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join("Downloads"))
}

#[tauri::command]
async fn old_installers() -> Result<Vec<pcgx_core::installers::OldInstaller>, String> {
    let Some(dl) = downloads_dir() else { return Ok(vec![]) };
    tauri::async_runtime::spawn_blocking(move || pcgx_core::installers::find_old_installers(&dl, pcgx_core::fsmeta::now_secs()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn trash_installers(app: AppHandle, paths: Vec<String>) -> Result<TrashReport, String> {
    let prot = user_protector(&app);
    let dry = Settings::load(&app).dry_run;
    let dl = downloads_dir().ok_or("Không tìm thấy thư mục Downloads.")?;
    let (rep, entries) = tauri::async_runtime::spawn_blocking(move || {
        let now = pcgx_core::fsmeta::now_secs();
        let mut rep = TrashReport { trashed: 0, trashed_size: 0, refused: vec![] };
        let mut entries = vec![];
        for p in paths {
            let path = PathBuf::from(&p);
            if let Err(reason) = pcgx_core::installers::installer_trash_allowed(&path, &dl, now, &prot) {
                rep.refused.push(Refused { path: p, reason });
                continue;
            }
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if dry {
                rep.trashed += 1;
                rep.trashed_size += size;
                continue;
            }
            match trash::delete(&path) {
                Ok(()) => {
                    rep.trashed += 1;
                    rep.trashed_size += size;
                    entries.push(JournalEntry { rule_id: "old_installers".into(), path: p, size, action: Action::Trashed, restored: false, purged: false });
                }
                Err(e) => rep.refused.push(Refused { path: p, reason: format!("Không chuyển được: {e}") }),
            }
        }
        (rep, entries)
    })
    .await
    .map_err(|e| e.to_string())?;
    if !entries.is_empty() {
        journal_simple(&app, "Bộ cài cũ trong Downloads", format!("Chuyển {} bộ cài vào thùng rác", entries.len()), entries, rep.trashed_size, 0);
    }
    Ok(rep)
}

#[tauri::command]
async fn recycle_bins() -> Result<Vec<bins::Bin>, String> {
    tauri::async_runtime::spawn_blocking(bins::list).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn empty_bin(app: AppHandle, root: String) -> Result<String, String> {
    let r2 = root.clone();
    let bin = tauri::async_runtime::spawn_blocking(move || bins::list().into_iter().find(|b| b.root == r2)).await.map_err(|e| e.to_string())?;
    let bin = bin.ok_or("Không thấy thùng rác này.")?;
    if Settings::load(&app).dry_run {
        return Ok(format!("Chạy thử: lẽ ra đã dọn {} ({} mục).", bin.label, bin.items));
    }
    let r3 = root.clone();
    tauri::async_runtime::spawn_blocking(move || bins::empty(&r3)).await.map_err(|e| e.to_string())??;
    let now = pcgx_core::fsmeta::now_secs();
    if let Ok(st) = store(&app) {
        let _ = st.save(&Session {
            id: pcgx_core::clean::new_session_id(now),
            started_at: now,
            finished_at: now,
            dry_run: false,
            deleted_size: bin.size,
            deleted_count: bin.items,
            quarantined_size: 0,
            quarantined_count: 0,
            skipped_count: 0,
            trashed_size: 0,
            trashed_count: 0,
            reboot_count: 0,
            reboot_size: 0,
            task: Some("Dọn thùng rác".into()),
            note: Some(bin.label.clone()),
            entries: vec![],
        });
    }
    Ok(format!("Đã dọn {} ({} mục).", bin.label, bin.items))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            // Tự xóa hẳn phần cách ly đã quá số ngày giữ.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let s = Settings::load(&handle);
                if let Ok(st) = store(&handle) {
                    st.purge_expired(s.quarantine_days, pcgx_core::fsmeta::now_secs());
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            system_info,
            get_rules,
            list_drives,
            run_quick_scan,
            run_analyze,
            cancel_job,
            reveal_path,
            open_dir,
            list_apps,
            apps_alive,
            close_app,
            kill_app,
            startup_list,
            startup_set,
            stubborn_check,
            stubborn_remove,
            app_of_pid,
            find_previews,
            trash_previews,
            uninstall_list,
            schedule_status,
            set_schedule,
            low_disks,
            open_login_items,
            old_installers,
            trash_installers,
            recycle_bins,
            empty_bin,
            uninstall_run,
            uninstall_leftovers,
            open_store_apps,
            trash_leftovers,
            last_analysis,
            run_clean,
            get_settings,
            save_settings,
            list_history,
            list_quarantine,
            restore_items,
            purge_items,
            run_duplicates,
            trash_files,
            system_tasks_status,
            relaunch_as_admin,
            run_system_task,
            dism_analyze,
            open_full_disk_access,
            rules_info,
            apply_rules_update,
            reset_rules
        ])
        .run(tauri::generate_context!())
        .expect("không khởi động được PCGX Cleaner");
}
