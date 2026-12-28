//! Đọc siêu dữ liệu tệp một cách an toàn, có xử lý riêng cho Windows
//! (reparse point, tệp chỉ nằm trên đám mây).

use std::fs::Metadata;
use std::time::{SystemTime, UNIX_EPOCH};

/// Loại tệp mà máy quét phải bỏ qua, không bao giờ đi vào.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipKind {
    /// Symlink, junction, điểm gắn: có thể dẫn sang ổ khác hoặc tạo vòng lặp.
    Link,
    /// Tệp chỉ nằm trên đám mây (OneDrive Files On-Demand): đọc vào sẽ kích hoạt tải về.
    CloudOnly,
}

#[cfg(windows)]
pub fn skip_kind(meta: &Metadata) -> Option<SkipKind> {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    let a = meta.file_attributes();
    if meta.file_type().is_symlink() || a & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        // OneDrive cũng dùng reparse point cho tệp đám mây; phân biệt để thống kê.
        if a & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE) != 0 {
            return Some(SkipKind::CloudOnly);
        }
        return Some(SkipKind::Link);
    }
    if a & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE) != 0 {
        return Some(SkipKind::CloudOnly);
    }
    None
}

#[cfg(not(windows))]
pub fn skip_kind(meta: &Metadata) -> Option<SkipKind> {
    if meta.file_type().is_symlink() {
        return Some(SkipKind::Link);
    }
    None
}

/// Thời điểm sửa của tệp, giây kể từ 1970. 0 nếu không đọc được.
pub fn modified_secs(meta: &Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
