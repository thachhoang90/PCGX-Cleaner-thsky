//! Cài đặt của người dùng, lưu ở settings.json trong thư mục dữ liệu của ứng dụng.

use pcgx_core::clean::SafeAction;
use pcgx_core::schedule::Schedule;
use std::path::Path;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

fn default_days() -> u32 {
    7
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Cách xử lý cache An toàn. Mặc định xóa hẳn (đã chốt 1a).
    #[serde(default)]
    pub safe_action: SafeAction,
    /// Số ngày giữ mục cách ly trước khi tự xóa hẳn.
    #[serde(default = "default_days")]
    pub quarantine_days: u32,
    /// Chạy thử: chỉ báo cáo, không xóa.
    #[serde(default)]
    pub dry_run: bool,
    /// Cho chọn nhóm Nguy hiểm.
    #[serde(default)]
    pub expert_mode: bool,
    /// Thư mục người dùng muốn giữ, không bao giờ quét hay xóa.
    #[serde(default)]
    pub keep_dirs: Vec<String>,
    /// Cache An toàn đang bị khóa thì hẹn xóa khi khởi động lại (chỉ Windows, cần quyền quản trị).
    #[serde(default)]
    pub delete_locked_on_reboot: bool,
    /// Tự kiểm tra bộ luật mới mỗi ngày một lần khi mở app.
    #[serde(default = "yes")]
    pub auto_update_rules: bool,
    /// Lần kiểm tra bộ luật gần nhất (giây kể từ 1970).
    #[serde(default)]
    pub rules_last_check: i64,
    /// Lịch dọn tự động (mặc định tắt).
    #[serde(default)]
    pub schedule: Schedule,
    /// Cảnh báo khi chỗ trống của ổ dưới số GB này; 0 là tắt.
    #[serde(default = "ten")]
    pub low_disk_gb: u32,
}

fn ten() -> u32 {
    10
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self { safe_action: SafeAction::Delete, quarantine_days: 7, dry_run: false, expert_mode: false, keep_dirs: vec![], delete_locked_on_reboot: false, auto_update_rules: true, rules_last_check: 0, schedule: Schedule::default(), low_disk_gb: 10 }
    }
}

impl Settings {
    fn path(app: &AppHandle) -> Option<std::path::PathBuf> {
        app.path().app_local_data_dir().ok().map(|d| d.join("settings.json"))
    }

    pub fn load(app: &AppHandle) -> Self {
        Self::path(app)
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Đọc cài đặt từ thư mục dữ liệu, dùng khi app chạy không giao diện (lịch dọn).
    pub fn load_from(dir: &Path) -> Self {
        std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(mut self, app: &AppHandle) -> Result<Self, String> {
        self.quarantine_days = self.quarantine_days.clamp(1, 90);
        self.keep_dirs.retain(|d| !d.trim().is_empty());
        self.schedule = self.schedule.normalized();
        self.low_disk_gb = self.low_disk_gb.min(2000);
        let p = Self::path(app).ok_or("Không tìm thấy thư mục dữ liệu của ứng dụng")?;
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, serde_json::to_vec_pretty(&self).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(self)
    }
}
