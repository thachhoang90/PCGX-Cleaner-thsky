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

export interface DiskReport {
  root: string;
  total_files: number;
  total_size: number;
  categories: CategoryStat[];
  top_files: BigFile[];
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

export const api = {
  systemInfo: () => invoke<SystemInfo>("system_info"),
  rules: () => invoke<RuleSet>("get_rules"),
  drives: () => invoke<DriveInfo[]>("list_drives"),
  quickScan: () => invoke<ScanReport>("run_quick_scan"),
  analyze: (path: string) => invoke<DiskReport>("run_analyze", { path }),
  cancel: () => invoke<void>("cancel_job"),
  reveal: (path: string) => invoke<void>("reveal_path", { path }),
  onScanProgress: (cb: (p: ScanProgress) => void): Promise<UnlistenFn> =>
    listen<ScanProgress>("scan-progress", (e) => cb(e.payload)),
  onAnalyzeProgress: (cb: (p: AnalyzeProgress) => void): Promise<UnlistenFn> =>
    listen<AnalyzeProgress>("analyze-progress", (e) => cb(e.payload)),
};
