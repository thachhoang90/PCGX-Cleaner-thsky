use serde::{Deserialize, Serialize};

/// Mức an toàn của một nhóm rác hoặc một tệp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum SafetyLevel {
    /// An toàn: cache, tệp tạm tự sinh lại. Được chọn sẵn.
    Safe,
    /// Cần xem: không chọn sẵn, người dùng tự quyết.
    Review,
    /// Nguy hiểm: khóa ở chế độ thường.
    Danger,
}

impl SafetyLevel {
    pub fn label(self) -> &'static str {
        match self {
            SafetyLevel::Safe => "An toàn",
            SafetyLevel::Review => "Cần xem",
            SafetyLevel::Danger => "Nguy hiểm",
        }
    }

    /// Hạ một bậc (An toàn -> Cần xem -> Nguy hiểm).
    pub fn downgrade(self) -> SafetyLevel {
        match self {
            SafetyLevel::Safe => SafetyLevel::Review,
            _ => SafetyLevel::Danger,
        }
    }
}

/// Một tệp tiêu biểu để hiển thị trong giao diện.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    /// Thời điểm sửa, giây kể từ 1970 (UTC). 0 nếu không đọc được.
    pub modified: i64,
}
