// Gọi các lệnh của lõi Rust. Kiểu dữ liệu khớp với struct trong pcgx-core.
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";

export type Level = "safe" | "review" | "danger";

export interface SystemInfo {
  os: "windows" | "macos" | "linux";
  app_version: string;
  rules_version: string;
  rules_count: number;
  elevated: boolean;
  full_disk_access: boolean | null;
}

export interface DriveInfo {
  mount: string;
  name: string;
  file_system: string;
  total: number;
  available: number;
  removable: boolean;
  is_system: boolean;
}

export interface FileEntry {
  path: string;
  size: number;
  modified: number;
}

export interface Skipped {
  count: number;
  size: number;
}

export interface GroupResult {
  rule_id: string;
  name: string;
  group: string;
  description: string;
  base_level: Level;
  level: Level;
  needs_admin: boolean;
  uncertain: boolean;
  clean_disabled: string | null;
  size: number;
  file_count: number;
  paths: string[];
  top_files: FileEntry[];
  owner_running: string[];
  skipped_recent: Skipped;
  skipped_documents: Skipped;
  skipped_protected: Skipped;
  skipped_links: number;
  access_errors: number;
  notes: string[];
}

export interface LevelTotal {
  size: number;
  file_count: number;
  groups: number;
}

export interface ScanReport {
  rules_version: string;
  groups: GroupResult[];
  safe: LevelTotal;
  review: LevelTotal;
  danger: LevelTotal;
  duration_ms: number;
  cancelled: boolean;
}

export interface ScanProgress {
  index: number;
  total: number;
  rule_name: string;
}

export type FileSafety =
  | { kind: "protected"; reason: string }
  | { kind: "junk"; rule_id: string; rule_name: string; level: Level }
  | { kind: "user_file" }
  | { kind: "view_only" };

export interface BigFile {
  name: string;
  path: string;
  size: number;
  modified: number;
  category: string;
  category_label: string;
  safety: FileSafety;
}

export interface CategoryStat {
  key: string;
  label: string;
  count: number;
  size: number;
}

export interface DirStat {
  path: string;
  parent: string;
  depth: number;
  size: number;
  files: number;
}

export interface DiskReport {
  root: string;
  total_files: number;
  total_size: number;
  categories: CategoryStat[];
  top_files: BigFile[];
  tree: DirStat[];
  access_errors: number;
  skipped_links: number;
  duration_ms: number;
  cancelled: boolean;
}

export interface AnalyzeProgress {
  files: number;
  size: number;
  current: string;
}

export interface Rule {
  id: string;
  name: string;
  group: string;
  paths: string[];
  level: Level;
  needs_admin: boolean;
  owner_processes: string[];
  description: string;
  uncertain: boolean;
}

export interface RuleSet {
  version: string;
  os: string;
  rules: Rule[];
}

export type SafeAction = "delete" | "quarantine";

export interface Settings {
  safe_action: SafeAction;
  quarantine_days: number;
  dry_run: boolean;
  expert_mode: boolean;
  keep_dirs: string[];
  delete_locked_on_reboot: boolean;
  auto_update_rules: boolean;
  rules_last_check: number;
  schedule: Schedule;
  low_disk_gb: number;
}

export interface Schedule {
  enabled: boolean;
  freq: "daily" | "weekly" | "monthly";
  weekday: number;
  month_day: number;
  hour: number;
  minute: number;
}

export interface AutoRun {
  at: number;
  status: "done" | "dry_run" | "skipped" | "error";
  message: string;
  freed: number;
  low_disk: string[];
}

export interface ScheduleStatus {
  supported: boolean;
  installed: boolean;
  description: string;
  last: AutoRun | null;
}

export interface RulesInfo {
  can_update: boolean;
  source: "builtin" | "downloaded";
  version: string;
  builtin_version: string;
  count: number;
  json_url: string;
  sig_url: string;
}

export interface CleanRequest {
  rule_ids: string[];
  allow_running: string[];
  danger_ack: string[];
}

export interface CleanGroup {
  rule_id: string;
  name: string;
  level: Level | null;
  deleted_count: number;
  deleted_size: number;
  quarantined_count: number;
  quarantined_size: number;
  locked: number;
  changed: number;
  failed: number;
  skipped_reason: string | null;
}

export interface CleanReport {
  session_id: string;
  dry_run: boolean;
  deleted_count: number;
  deleted_size: number;
  quarantined_count: number;
  quarantined_size: number;
  locked: number;
  failed: number;
  reboot_count: number;
  reboot_size: number;
  groups: CleanGroup[];
  cancelled: boolean;
  journal_error: string | null;
}

export interface CleanProgress {
  rule_name: string;
  index: number;
  total: number;
  files_done: number;
}

export interface SessionSummary {
  id: string;
  started_at: number;
  dry_run: boolean;
  deleted_size: number;
  deleted_count: number;
  quarantined_size: number;
  quarantined_count: number;
  skipped_count: number;
  trashed_size: number;
  trashed_count: number;
  reboot_count: number;
  reboot_size: number;
  task: string | null;
  note: string | null;
  in_quarantine_size: number;
  in_quarantine_count: number;
  expires_at: number;
}

export interface QuarantineItem {
  session_id: string;
  index: number;
  rule_id: string;
  path: string;
  size: number;
  expires_at: number;
}

export interface RestoreReport {
  restored: number;
  restored_size: number;
  conflicts: string[];
  failed: string[];
}

export interface DupGroup {
  size: number;
  id: string;
  files: FileEntry[];
  wasted: number;
}

export interface DupReport {
  root: string;
  groups: DupGroup[];
  wasted: number;
  files_scanned: number;
  files_hashed: number;
  duration_ms: number;
  cancelled: boolean;
}

export interface DupProgress {
  stage: "liet_ke" | "so_sanh_nhanh" | "so_sanh_day_du";
  done: number;
  total: number;
}

export interface TrashReport {
  trashed: number;
  trashed_size: number;
  refused: { path: string; reason: string }[];
}

export interface SysStatus {
  supported: boolean;
  elevated: boolean;
  wu_path: string;
  wu_size: number;
  wu_files: number;
  wu_busy: string | null;
  winold_path: string;
  winold_exists: boolean;
  winold_size: number;
  cleanmgr_available: boolean;
  full_disk_access: boolean | null;
  tm_snapshots: string[];
  syslog_size: number;
  syslog_files: number;
}

export type SysTaskId = "wu" | "dism" | "winold" | "mac_logs" | "tm_snapshots";

export interface SysReport {
  task: string;
  ok: boolean;
  dry_run: boolean;
  message: string;
  freed: number;
  details: string[];
}

export interface SysProgress {
  task: SysTaskId;
  step: string;
  percent: number | null;
}

export interface DismAnalysis {
  lines: [string, string][];
  recommended: boolean | null;
}

export interface SavedAnalysis {
  path: string;
  analyzed_at: number;
  report: DiskReport;
}

export interface ProcRef {
  pid: number;
  start: number;
}

export type Protection = "system" | "security" | "driver" | "self_app" | "unreadable";

export interface AppGroup {
  key: string;
  name: string;
  exe: string;
  has_window: boolean;
  window_count: number;
  procs: ProcRef[];
  memory: number;
  cpu: number;
  started_at: number;
  protection: Protection | null;
  protection_label: string | null;
  keep_hint: string | null;
}

export interface AppsReport {
  apps: AppGroup[];
  other_users: number;
  read_at: number;
}

export interface AppAction {
  status: "sent" | "no_window" | "killed" | "dry_run" | "gone";
  message: string;
  done: number;
  failed: number;
}

export interface InstalledApp {
  id: string;
  name: string;
  publisher: string;
  version: string;
  install_date: string;
  size: number;
  install_location: string;
  uninstall: string;
  scope: "user" | "machine" | string;
  bundle_id: string;
  system_component: boolean;
  is_update: boolean;
  no_remove: boolean;
}

export interface InstalledList {
  supported: boolean;
  apps: InstalledApp[];
  notes: string[];
}

export interface LaunchResult {
  launched: boolean;
  message: string;
  app: InstalledApp | null;
}

export interface OldInstaller {
  path: string;
  name: string;
  size: number;
  modified: number;
  archive: boolean;
}

export interface RecycleBin {
  root: string;
  label: string;
  size: number;
  items: number;
  readable: boolean;
}

export interface Leftover {
  path: string;
  size: number;
  files: number;
  removable: boolean;
  reason: string | null;
}

export interface LeftoverReport {
  still_installed: boolean;
  items: Leftover[];
  registry: string[];
}

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  exe: string;
  source: "run" | "run32" | "startup_folder" | "runonce" | "task" | "service" | "launch_agent" | "launch_daemon";
  scope: "user" | "machine";
  location: string;
  enabled: boolean;
  can_toggle: boolean;
  needs_admin: boolean;
  hint: string | null;
  running: boolean;
}

export interface StartupReport {
  supported: boolean;
  items: StartupItem[];
  elevated: boolean;
  notes: string[];
}

export interface Holder {
  pid: number;
  name: string;
  kind: "app" | "service" | "other";
}

export interface Diagnosis {
  path: string;
  exists: boolean;
  is_dir: boolean;
  size: number;
  file_count: number;
  protected: string | null;
  read_only: boolean;
  long_path: boolean;
  holders: Holder[];
  complete: boolean;
  notes: string[];
}

export type RemoveMethod = "trash" | "readonly_trash" | "reboot" | "long_delete";

export interface PreviewDir {
  path: string;
  kind: "premiere_video" | "premiere_audio" | "lightroom";
  size: number;
  files: number;
}

export const api = {
  systemInfo: () => invoke<SystemInfo>("system_info"),
  rules: () => invoke<RuleSet>("get_rules"),
  drives: () => invoke<DriveInfo[]>("list_drives"),
  quickScan: () => invoke<ScanReport>("run_quick_scan"),
  analyze: (path: string) => invoke<DiskReport>("run_analyze", { path }),
  cancel: () => invoke<void>("cancel_job"),
  reveal: (path: string) => invoke<void>("reveal_path", { path }),
  openDir: (path: string) => invoke<void>("open_dir", { path }),
  listApps: () => invoke<AppsReport>("list_apps"),
  appsAlive: (procs: ProcRef[]) => invoke<number>("apps_alive", { procs }),
  closeApp: (a: AppGroup) => invoke<AppAction>("close_app", { key: a.key, name: a.name, procs: a.procs }),
  startupList: () => invoke<StartupReport>("startup_list"),
  startupSet: (it: StartupItem, enabled: boolean) =>
    invoke<string>("startup_set", { id: it.id, name: it.name, location: it.location, enabled }),
  stubbornCheck: (paths: string[]) => invoke<Diagnosis[]>("stubborn_check", { paths }),
  stubbornRemove: (path: string, method: RemoveMethod) => invoke<string>("stubborn_remove", { path, method }),
  appOfPid: (pid: number) => invoke<AppGroup | null>("app_of_pid", { pid }),
  findPreviews: (dir: string) => invoke<PreviewDir[]>("find_previews", { dir }),
  trashPreviews: (paths: string[]) => invoke<TrashReport>("trash_previews", { paths }),
  scheduleStatus: () => invoke<ScheduleStatus>("schedule_status"),
  setSchedule: (schedule: Schedule) => invoke<ScheduleStatus>("set_schedule", { schedule }),
  oldInstallers: () => invoke<OldInstaller[]>("old_installers"),
  trashInstallers: (paths: string[]) => invoke<TrashReport>("trash_installers", { paths }),
  recycleBins: () => invoke<RecycleBin[]>("recycle_bins"),
  emptyBin: (root: string) => invoke<string>("empty_bin", { root }),
  openLoginItems: () => invoke<void>("open_login_items"),
  lowDisks: () => invoke<string[]>("low_disks"),
  uninstallList: () => invoke<InstalledList>("uninstall_list"),
  uninstallRun: (id: string) => invoke<LaunchResult>("uninstall_run", { id }),
  uninstallLeftovers: (id: string) => invoke<LeftoverReport>("uninstall_leftovers", { id }),
  openStoreApps: () => invoke<void>("open_store_apps"),
  trashLeftovers: (name: string, paths: string[]) => invoke<TrashReport>("trash_leftovers", { name, paths }),
  killApp: (a: AppGroup) => invoke<AppAction>("kill_app", { key: a.key, name: a.name, procs: a.procs, ack: true }),
  lastAnalysis: (path: string) => invoke<SavedAnalysis | null>("last_analysis", { path }),
  clean: (request: CleanRequest) => invoke<CleanReport>("run_clean", { request }),
  settings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  history: () => invoke<SessionSummary[]>("list_history"),
  quarantine: () => invoke<QuarantineItem[]>("list_quarantine"),
  restore: (sessionId: string, indexes: number[]) => invoke<RestoreReport>("restore_items", { sessionId, indexes }),
  purge: (sessionId: string, indexes: number[]) => invoke<number>("purge_items", { sessionId, indexes }),
  duplicates: (path: string, minSizeMb: number) => invoke<DupReport>("run_duplicates", { path, minSizeMb }),
  trash: (paths: string[]) => invoke<TrashReport>("trash_files", { paths }),
  sysStatus: () => invoke<SysStatus>("system_tasks_status"),
  relaunchAsAdmin: () => invoke<void>("relaunch_as_admin"),
  runSysTask: (task: SysTaskId, ack: boolean, dates?: string[]) =>
    invoke<SysReport>("run_system_task", { task, ack, dates: dates ?? null }),
  openFullDiskAccess: () => invoke<void>("open_full_disk_access"),
  rulesInfo: () => invoke<RulesInfo>("rules_info"),
  applyRulesUpdate: (json: string, sig: string) => invoke<string>("apply_rules_update", { json, sig }),
  resetRules: () => invoke<void>("reset_rules"),
  dismAnalyze: () => invoke<DismAnalysis>("dism_analyze"),
  onSysProgress: (cb: (p: SysProgress) => void): Promise<UnlistenFn> =>
    listen<SysProgress>("systask-progress", (e) => cb(e.payload)),
  onDupesProgress: (cb: (p: DupProgress) => void): Promise<UnlistenFn> =>
    listen<DupProgress>("dupes-progress", (e) => cb(e.payload)),
  onCleanProgress: (cb: (p: CleanProgress) => void): Promise<UnlistenFn> =>
    listen<CleanProgress>("clean-progress", (e) => cb(e.payload)),
  onScanProgress: (cb: (p: ScanProgress) => void): Promise<UnlistenFn> =>
    listen<ScanProgress>("scan-progress", (e) => cb(e.payload)),
  onAnalyzeProgress: (cb: (p: AnalyzeProgress) => void): Promise<UnlistenFn> =>
    listen<AnalyzeProgress>("analyze-progress", (e) => cb(e.payload)),
};
