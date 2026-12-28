//! Nhật ký các lần dọn, vùng cách ly và khôi phục.
//!
//! Cấu trúc thư mục dữ liệu (thư mục của ứng dụng, ví dụ %LOCALAPPDATA%\com.thsky.pcgxcleaner):
//!   history/<phiên>.json      nhật ký từng tệp của một lần dọn
//!   quarantine/<phiên>/<số>   tệp đang cách ly của lần dọn đó

use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Đã xóa hẳn (cache An toàn).
    Deleted,
    /// Đang cách ly; `stored` là tên tệp trong thư mục cách ly của phiên.
    Quarantined { stored: String },
    /// Chạy thử: lẽ ra sẽ xóa hẳn.
    WouldDelete,
    /// Chạy thử: lẽ ra sẽ cách ly.
    WouldQuarantine,
    /// Người dùng chuyển vào thùng rác của hệ điều hành (lấy lại trong Recycle Bin hoặc Trash).
    Trashed,
    /// Tệp đang bị khóa: đã hẹn Windows xóa ở lần khởi động lại tới.
    DeleteOnReboot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub rule_id: String,
    pub path: String,
    pub size: u64,
    pub action: Action,
    #[serde(default)]
    pub restored: bool,
    #[serde(default)]
    pub purged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub dry_run: bool,
    pub deleted_size: u64,
    pub deleted_count: u64,
    pub quarantined_size: u64,
    pub quarantined_count: u64,
    pub skipped_count: u64,
    #[serde(default)]
    pub trashed_size: u64,
    #[serde(default)]
    pub trashed_count: u64,
    /// Số tệp hẹn xóa khi khởi động lại và dung lượng của chúng.
    #[serde(default)]
    pub reboot_count: u64,
    #[serde(default)]
    pub reboot_size: u64,
    /// Tên tác vụ hệ thống (Windows Update, DISM, Windows.old), rỗng với lần dọn thường.
    #[serde(default)]
    pub task: Option<String>,
    /// Ghi chú thêm của tác vụ hệ thống, ví dụ dung lượng chỉ là ước tính.
    #[serde(default)]
    pub note: Option<String>,
    pub entries: Vec<JournalEntry>,
}

/// Tóm tắt một phiên để hiển thị trong danh sách (không kèm từng tệp).
#[derive(Debug, Clone, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub started_at: i64,
    pub dry_run: bool,
    pub deleted_size: u64,
    pub deleted_count: u64,
    pub quarantined_size: u64,
    pub quarantined_count: u64,
    pub skipped_count: u64,
    pub trashed_size: u64,
    pub trashed_count: u64,
    pub reboot_count: u64,
    pub reboot_size: u64,
    pub task: Option<String>,
    pub note: Option<String>,
    /// Dung lượng còn đang cách ly (chưa khôi phục, chưa xóa hẳn).
    pub in_quarantine_size: u64,
    pub in_quarantine_count: u64,
    /// Thời điểm phần cách ly sẽ tự xóa hẳn (giây), 0 nếu không còn gì.
    pub expires_at: i64,
}

/// Một tệp đang cách ly, để hiển thị và khôi phục.
#[derive(Debug, Clone, Serialize)]
pub struct QuarantineItem {
    pub session_id: String,
    pub index: usize,
    pub rule_id: String,
    pub path: String,
    pub size: u64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct RestoreReport {
    pub restored: u64,
    pub restored_size: u64,
    /// Đường dẫn gốc đã có tệp khác: không ghi đè.
    pub conflicts: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Store {
    base: PathBuf,
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Store {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self { base: base.into() }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    fn history_dir(&self) -> PathBuf {
        self.base.join("history")
    }

    pub fn quarantine_dir(&self, session: &str) -> PathBuf {
        self.base.join("quarantine").join(session)
    }

    fn session_file(&self, id: &str) -> io::Result<PathBuf> {
        if !is_safe_id(id) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "mã phiên không hợp lệ"));
        }
        Ok(self.history_dir().join(format!("{id}.json")))
    }

    pub fn save(&self, s: &Session) -> io::Result<()> {
        fs::create_dir_all(self.history_dir())?;
        let path = self.session_file(&s.id)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(s)?)?;
        fs::rename(&tmp, &path)
    }

    pub fn load(&self, id: &str) -> io::Result<Session> {
        let data = fs::read(self.session_file(id)?)?;
        serde_json::from_slice(&data).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    pub fn session_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = fs::read_dir(self.history_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(|s| s.to_string())
            })
            .filter(|id| is_safe_id(id))
            .collect();
        ids.sort();
        ids.reverse();
        ids
    }

    pub fn summaries(&self, keep_days: u32) -> Vec<SessionSummary> {
        self.session_ids()
            .into_iter()
            .filter_map(|id| self.load(&id).ok())
            .map(|s| {
                let live: Vec<&JournalEntry> = s
                    .entries
                    .iter()
                    .filter(|e| matches!(e.action, Action::Quarantined { .. }) && !e.restored && !e.purged)
                    .collect();
                SessionSummary {
                    id: s.id.clone(),
                    started_at: s.started_at,
                    dry_run: s.dry_run,
                    deleted_size: s.deleted_size,
                    deleted_count: s.deleted_count,
                    quarantined_size: s.quarantined_size,
                    quarantined_count: s.quarantined_count,
                    skipped_count: s.skipped_count,
                    trashed_size: s.trashed_size,
                    trashed_count: s.trashed_count,
                    reboot_count: s.reboot_count,
                    reboot_size: s.reboot_size,
                    task: s.task.clone(),
                    note: s.note.clone(),
                    in_quarantine_size: live.iter().map(|e| e.size).sum(),
                    in_quarantine_count: live.len() as u64,
                    expires_at: if live.is_empty() { 0 } else { s.started_at + keep_days as i64 * 86_400 },
                }
            })
            .collect()
    }

    pub fn quarantine_items(&self, keep_days: u32) -> Vec<QuarantineItem> {
        let mut out = vec![];
        for id in self.session_ids() {
            let Ok(s) = self.load(&id) else { continue };
            for (i, e) in s.entries.iter().enumerate() {
                if matches!(e.action, Action::Quarantined { .. }) && !e.restored && !e.purged {
                    out.push(QuarantineItem {
                        session_id: s.id.clone(),
                        index: i,
                        rule_id: e.rule_id.clone(),
                        path: e.path.clone(),
                        size: e.size,
                        expires_at: s.started_at + keep_days as i64 * 86_400,
                    });
                }
            }
        }
        out
    }

    /// Trả tệp đang cách ly về chỗ cũ. `indexes` rỗng = cả phiên.
    pub fn restore(&self, session_id: &str, indexes: &[usize]) -> io::Result<RestoreReport> {
        let mut s = self.load(session_id)?;
        let qdir = self.quarantine_dir(session_id);
        let mut rep = RestoreReport::default();
        let all = indexes.is_empty();
        for (i, e) in s.entries.iter_mut().enumerate() {
            if !all && !indexes.contains(&i) {
                continue;
            }
            let Action::Quarantined { stored } = &e.action else { continue };
            if e.restored || e.purged {
                continue;
            }
            let src = qdir.join(stored);
            let dst = PathBuf::from(&e.path);
            if fs::symlink_metadata(&dst).is_ok() {
                rep.conflicts.push(e.path.clone());
                continue;
            }
            if let Some(parent) = dst.parent() {
                if fs::create_dir_all(parent).is_err() {
                    rep.failed.push(e.path.clone());
                    continue;
                }
            }
            match move_file(&src, &dst) {
                Ok(()) => {
                    e.restored = true;
                    rep.restored += 1;
                    rep.restored_size += e.size;
                }
                Err(_) => rep.failed.push(e.path.clone()),
            }
        }
        self.save(&s)?;
        Ok(rep)
    }

    /// Xóa hẳn tệp đang cách ly. `indexes` rỗng = cả phiên.
    pub fn purge(&self, session_id: &str, indexes: &[usize]) -> io::Result<u64> {
        let mut s = self.load(session_id)?;
        let qdir = self.quarantine_dir(session_id);
        let all = indexes.is_empty();
        let mut freed = 0;
        for (i, e) in s.entries.iter_mut().enumerate() {
            if !all && !indexes.contains(&i) {
                continue;
            }
            let Action::Quarantined { stored } = &e.action else { continue };
            if e.restored || e.purged {
                continue;
            }
            let f = qdir.join(stored);
            match fs::remove_file(&f) {
                Ok(()) => {
                    e.purged = true;
                    freed += e.size;
                }
                Err(err) if err.kind() == io::ErrorKind::NotFound => e.purged = true,
                Err(_) => {}
            }
        }
        self.save(&s)?;
        if s.entries.iter().all(|e| !matches!(e.action, Action::Quarantined { .. }) || e.restored || e.purged) {
            let _ = fs::remove_dir(&qdir);
        }
        Ok(freed)
    }

    /// Xóa hẳn phần cách ly đã quá số ngày giữ. Trả về dung lượng đã giải phóng.
    pub fn purge_expired(&self, keep_days: u32, now: i64) -> u64 {
        let mut freed = 0;
        for id in self.session_ids() {
            let Ok(s) = self.load(&id) else { continue };
            if s.started_at + keep_days as i64 * 86_400 <= now {
                freed += self.purge(&id, &[]).unwrap_or(0);
            }
        }
        freed
    }
}

/// Chuyển tệp; nếu khác ổ đĩa thì chép rồi xóa bản gốc.
pub fn move_file(src: &Path, dst: &Path) -> io::Result<()> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(e) if is_cross_device(&e) => {
            fs::copy(src, dst)?;
            if let Err(e) = fs::remove_file(src) {
                let _ = fs::remove_file(dst);
                return Err(e);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn is_cross_device(e: &io::Error) -> bool {
    if e.kind() == io::ErrorKind::CrossesDevices {
        return true;
    }
    // ERROR_NOT_SAME_DEVICE trên Windows, EXDEV trên Unix.
    #[cfg(windows)]
    {
        e.raw_os_error() == Some(17)
    }
    #[cfg(not(windows))]
    {
        e.raw_os_error() == Some(18)
    }
}
