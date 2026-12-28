//! Dọn rác. Không tin danh sách tệp từ giao diện: lõi tự quét lại theo luật
//! ngay lúc dọn, áp lại mọi bộ lọc, kiểm tra lại từng tệp ngay trước khi xóa.
//!
//! Cách xử lý (theo lựa chọn đã chốt):
//! - Mức An toàn: xóa hẳn (hoặc cách ly nếu người dùng đổi trong Cài đặt).
//! - Mức Cần xem và Nguy hiểm: luôn cách ly, khôi phục được.
//! - Nguy hiểm chỉ dọn khi người dùng đã xác nhận riêng từng nhóm.
//! - Phần mềm chủ đang chạy: bỏ qua cả nhóm, trừ khi người dùng cho phép dọn phần không bị khóa.

use crate::env::Env;
use crate::fsmeta::{modified_secs, now_secs, skip_kind};
use crate::history::{move_file, Action, JournalEntry, Session, Store};
use crate::model::SafetyLevel;
use crate::protect::Protector;
use crate::rules::RuleSet;
use crate::scan::{effective_level, owners_running, walk_rule, WalkStats};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SafeAction {
    /// Xóa hẳn cache An toàn (mặc định đã chốt).
    #[default]
    Delete,
    /// Cách ly cả cache An toàn.
    Quarantine,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CleanRequest {
    /// Các nhóm người dùng đã chọn.
    pub rule_ids: Vec<String>,
    /// Nhóm có phần mềm chủ đang chạy mà người dùng vẫn cho dọn phần không bị khóa.
    #[serde(default)]
    pub allow_running: Vec<String>,
    /// Nhóm Nguy hiểm người dùng đã tích "Tôi hiểu".
    #[serde(default)]
    pub danger_ack: Vec<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub safe_action: SafeAction,
    /// Chế độ chuyên gia: mới cho chọn nhóm Nguy hiểm.
    #[serde(default)]
    pub expert_mode: bool,
    /// Tệp An toàn đang bị khóa thì hẹn Windows xóa khi khởi động lại (cần quyền quản trị).
    #[serde(default)]
    pub delete_locked_on_reboot: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CleanOptions {
    pub running_processes: HashSet<String>,
    pub now: i64,
    /// Mã phiên; rỗng thì tự tạo từ thời gian.
    pub session_id: String,
    /// Ứng dụng đang chạy với quyền quản trị.
    pub elevated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanProgress {
    pub rule_name: String,
    pub index: usize,
    pub total: usize,
    pub files_done: u64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct CleanGroup {
    pub rule_id: String,
    pub name: String,
    pub level: Option<SafetyLevel>,
    pub deleted_count: u64,
    pub deleted_size: u64,
    pub quarantined_count: u64,
    pub quarantined_size: u64,
    /// Tệp đang bị phần mềm khác mở hoặc thiếu quyền.
    pub locked: u64,
    /// Tệp bị khóa đã được hẹn xóa khi khởi động lại.
    pub reboot_count: u64,
    pub reboot_size: u64,
    /// Tệp đã thay đổi giữa lúc liệt kê và lúc xóa.
    pub changed: u64,
    pub failed: u64,
    /// Lý do bỏ qua cả nhóm, nếu có.
    pub skipped_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanReport {
    pub session_id: String,
    pub dry_run: bool,
    pub deleted_count: u64,
    pub deleted_size: u64,
    pub quarantined_count: u64,
    pub quarantined_size: u64,
    pub locked: u64,
    pub failed: u64,
    pub reboot_count: u64,
    pub reboot_size: u64,
    pub groups: Vec<CleanGroup>,
    pub cancelled: bool,
    pub journal_error: Option<String>,
}

pub fn new_session_id(now: i64) -> String {
    // Dạng 20261228-112430-<ngẫu nhiên>, an toàn để làm tên tệp.
    let secs = now.max(0) as u64;
    let days = secs / 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    let rem = secs % 86_400;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}-{:04x}", rem / 3600, (rem / 60) % 60, rem % 60, nanos & 0xffff)
}

/// Đổi số ngày kể từ 1970 sang năm, tháng, ngày (thuật toán của Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_locked_error(e: &io::Error) -> bool {
    if e.kind() == io::ErrorKind::PermissionDenied {
        return true;
    }
    // ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33) trên Windows.
    matches!(e.raw_os_error(), Some(32) | Some(33)) && cfg!(windows)
}

/// Kiểm tra lại ngay trước khi đụng vào tệp. Trả về false nếu không còn an toàn.
fn still_safe(path: &Path, root: &Path, size: u64, modified: i64, prot: &Protector) -> Result<bool, ()> {
    let md = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return Err(()),
    };
    if !md.is_file() || skip_kind(&md).is_some() {
        return Ok(false);
    }
    if md.len() != size || modified_secs(&md) != modified {
        return Ok(false);
    }
    if prot.check(path).is_some() {
        return Ok(false);
    }
    // Không một thư mục cha nào (giữa gốc luật và tệp) được trở thành liên kết.
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if !dir.starts_with(root) {
            break;
        }
        match fs::symlink_metadata(dir) {
            Ok(m) if skip_kind(&m).is_none() && m.is_dir() => {}
            _ => return Ok(false),
        }
        if dir == root {
            break;
        }
        cur = dir.parent();
    }
    Ok(true)
}

pub fn clean(
    rules: &RuleSet,
    env: &Env,
    prot: &Protector,
    req: &CleanRequest,
    opts: &CleanOptions,
    store: &Store,
    cancel: &AtomicBool,
    mut progress: impl FnMut(CleanProgress),
) -> CleanReport {
    let now = if opts.now > 0 { opts.now } else { now_secs() };
    let session_id = if opts.session_id.is_empty() { new_session_id(now) } else { opts.session_id.clone() };
    let qdir = store.quarantine_dir(&session_id);
    let wanted: HashSet<&str> = req.rule_ids.iter().map(|s| s.as_str()).collect();
    let allow_running: HashSet<&str> = req.allow_running.iter().map(|s| s.as_str()).collect();
    let danger_ack: HashSet<&str> = req.danger_ack.iter().map(|s| s.as_str()).collect();
    let selected: Vec<_> = rules.rules.iter().filter(|r| wanted.contains(r.id.as_str())).collect();

    let mut entries: Vec<JournalEntry> = vec![];
    let mut groups = vec![];
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut files_done = 0u64;
    let mut cancelled = false;
    let mut seq = 0usize;

    for (i, rule) in selected.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        progress(CleanProgress { rule_name: rule.name.clone(), index: i, total: selected.len(), files_done });
        let running = owners_running(rule, &opts.running_processes);
        let level = effective_level(rule, &running);
        let mut g = CleanGroup { rule_id: rule.id.clone(), name: rule.name.clone(), level: Some(level), ..Default::default() };

        if let Some(reason) = &rule.clean_disabled {
            g.skipped_reason = Some(reason.clone());
            groups.push(g);
            continue;
        }
        if rule.level == SafetyLevel::Danger && !(req.expert_mode && danger_ack.contains(rule.id.as_str())) {
            g.skipped_reason = Some("Nhóm Nguy hiểm chưa được xác nhận trong chế độ chuyên gia.".into());
            groups.push(g);
            continue;
        }
        if !running.is_empty() && !allow_running.contains(rule.id.as_str()) {
            g.skipped_reason = Some(format!("{} đang chạy, chưa được phép dọn.", running.join(", ")));
            groups.push(g);
            continue;
        }

        let quarantine = level != SafetyLevel::Safe || req.safe_action == SafeAction::Quarantine;
        let mut dirs: Vec<(PathBuf, PathBuf, i64)> = vec![];
        let mut stats = WalkStats::default();
        let dir_cutoff = now - (rule.min_age_hours.max(1) as i64) * 3600;

        walk_rule(
            rule,
            env,
            prot,
            now,
            &mut seen,
            cancel,
            &mut stats,
            &mut |c| {
                let size = c.meta.len();
                let modified = modified_secs(c.meta);
                match still_safe(c.path, c.root, size, modified, prot) {
                    Ok(true) => {}
                    Ok(false) => {
                        g.changed += 1;
                        return;
                    }
                    Err(()) => {
                        g.failed += 1;
                        return;
                    }
                }
                let path_str = c.path.to_string_lossy().into_owned();
                if req.dry_run {
                    let action = if quarantine { Action::WouldQuarantine } else { Action::WouldDelete };
                    if quarantine {
                        g.quarantined_count += 1;
                        g.quarantined_size += size;
                    } else {
                        g.deleted_count += 1;
                        g.deleted_size += size;
                    }
                    entries.push(JournalEntry { rule_id: rule.id.clone(), path: path_str, size, action, restored: false, purged: false });
                    return;
                }
                if quarantine {
                    if fs::create_dir_all(&qdir).is_err() {
                        g.failed += 1;
                        return;
                    }
                    seq += 1;
                    let stored = format!("{seq:07}");
                    match move_file(c.path, &qdir.join(&stored)) {
                        Ok(()) => {
                            g.quarantined_count += 1;
                            g.quarantined_size += size;
                            entries.push(JournalEntry {
                                rule_id: rule.id.clone(),
                                path: path_str,
                                size,
                                action: Action::Quarantined { stored },
                                restored: false,
                                purged: false,
                            });
                        }
                        Err(e) if is_locked_error(&e) => g.locked += 1,
                        Err(_) => g.failed += 1,
                    }
                } else {
                    match fs::remove_file(c.path) {
                        Ok(()) => {
                            g.deleted_count += 1;
                            g.deleted_size += size;
                            entries.push(JournalEntry {
                                rule_id: rule.id.clone(),
                                path: path_str,
                                size,
                                action: Action::Deleted,
                                restored: false,
                                purged: false,
                            });
                        }
                        Err(e) if is_locked_error(&e) => {
                            // Chỉ tệp mức An toàn (đang ở nhánh xóa hẳn) mới được hẹn xóa khi khởi động lại.
                            if req.delete_locked_on_reboot && opts.elevated && crate::admin::delete_on_reboot(c.path).is_ok() {
                                g.reboot_count += 1;
                                g.reboot_size += size;
                                entries.push(JournalEntry {
                                    rule_id: rule.id.clone(),
                                    path: path_str,
                                    size,
                                    action: Action::DeleteOnReboot,
                                    restored: false,
                                    purged: false,
                                });
                            } else {
                                g.locked += 1;
                            }
                        }
                        Err(_) => g.failed += 1,
                    }
                }
                files_done += 1;
            },
            &mut |dir, meta, root| {
                dirs.push((dir.to_path_buf(), root.to_path_buf(), modified_secs(meta)));
            },
        );

        // Dọn thư mục con rỗng (không bao giờ xóa thư mục gốc của luật), sâu nhất trước.
        if !req.dry_run && !quarantine {
            dirs.sort_by(|a, b| b.0.components().count().cmp(&a.0.components().count()));
            for (dir, root, mtime) in dirs {
                if dir == root || mtime > dir_cutoff || prot.check(&dir).is_some() {
                    continue;
                }
                if let Ok(m) = fs::symlink_metadata(&dir) {
                    if m.is_dir() && skip_kind(&m).is_none() {
                        let _ = fs::remove_dir(&dir); // chỉ thành công khi thư mục rỗng
                    }
                }
            }
        }
        groups.push(g);
    }

    let sum = |f: fn(&CleanGroup) -> u64| groups.iter().map(f).sum::<u64>();
    let mut report = CleanReport {
        session_id: session_id.clone(),
        dry_run: req.dry_run,
        deleted_count: sum(|g| g.deleted_count),
        deleted_size: sum(|g| g.deleted_size),
        quarantined_count: sum(|g| g.quarantined_count),
        quarantined_size: sum(|g| g.quarantined_size),
        locked: sum(|g| g.locked),
        failed: sum(|g| g.failed + g.changed),
        reboot_count: sum(|g| g.reboot_count),
        reboot_size: sum(|g| g.reboot_size),
        groups,
        cancelled,
        journal_error: None,
    };
    let session = Session {
        id: session_id,
        started_at: now,
        finished_at: now_secs(),
        dry_run: req.dry_run,
        deleted_size: report.deleted_size,
        deleted_count: report.deleted_count,
        quarantined_size: report.quarantined_size,
        quarantined_count: report.quarantined_count,
        skipped_count: report.locked + report.failed,
        trashed_size: 0,
        trashed_count: 0,
        reboot_count: report.reboot_count,
        reboot_size: report.reboot_size,
        task: None,
        note: None,
        entries,
    };
    if let Err(e) = store.save(&session) {
        report.journal_error = Some(format!("Không ghi được nhật ký: {e}"));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_id_is_date_based() {
        // 2026-12-28 11:24:30 UTC
        let id = new_session_id(1_798_457_070);
        assert!(id.starts_with("20261228-112430-"), "{id}");
    }
}
