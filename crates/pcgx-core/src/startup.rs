//! Phần thuần của trang Khởi động cùng máy: tách đường dẫn tệp chạy khỏi dòng lệnh,
//! đọc và ghi giá trị StartupApproved như Task Manager. Không đọc sổ đăng ký ở đây.
//!
//! Giá trị StartupApproved là 12 byte. Quy ước thường gặp (Microsoft không công bố tài liệu,
//! cần kiểm trên máy thật): byte đầu chẵn (02, 06) là bật, lẻ (03, 07) là tắt; 8 byte cuối
//! là thời điểm tắt dạng FILETIME. Không có giá trị nào nghĩa là bật.

/// Đường dẫn tệp chạy trong một dòng lệnh khởi động, ví dụ
/// `"C:\Program Files\Zalo\Zalo.exe" --startup` hoặc `C:\Tools\a.exe -min`.
pub fn exe_from_command(cmd: &str) -> String {
    let s = cmd.trim();
    if let Some(rest) = s.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
        return rest.to_string();
    }
    // Không có ngoặc: lấy tới hết ".exe" đầu tiên nếu có (đường dẫn có thể chứa dấu cách).
    let lower = s.to_lowercase();
    for ext in [".exe", ".bat", ".cmd", ".com", ".lnk", ".vbs", ".ps1"] {
        if let Some(i) = lower.find(ext) {
            let end = i + ext.len();
            if end == s.len() || s.as_bytes()[end] == b' ' {
                return s[..end].to_string();
            }
        }
    }
    s.split_whitespace().next().unwrap_or("").to_string()
}

/// Mục đang bật theo giá trị StartupApproved (None = không có giá trị = bật).
pub fn approved_enabled(value: Option<&[u8]>) -> bool {
    match value {
        None => true,
        Some(b) if b.is_empty() => true,
        Some(b) => b[0] & 1 == 0,
    }
}

/// Giá trị StartupApproved để ghi. `now_filetime` là thời điểm hiện tại dạng FILETIME.
pub fn approved_value(enabled: bool, now_filetime: u64) -> Vec<u8> {
    let mut v = vec![0u8; 12];
    if enabled {
        v[0] = 0x02;
    } else {
        v[0] = 0x03;
        v[4..12].copy_from_slice(&now_filetime.to_le_bytes());
    }
    v
}

/// Giây Unix sang FILETIME (số khoảng 100 ns tính từ 1601-01-01).
pub fn unix_to_filetime(secs: i64) -> u64 {
    ((secs + 11_644_473_600).max(0) as u64) * 10_000_000
}

/// Gợi ý cho một mục khởi động dựa trên đường dẫn tệp chạy.
pub fn hint(exe: &str) -> Option<&'static str> {
    use crate::procs::{protection, Os, Protection};
    let p = exe.replace('\\', "/").to_lowercase();
    match protection(Os::Windows, exe, "", None, None) {
        Some(Protection::Security) => return Some("Nên giữ: phần mềm bảo mật"),
        Some(Protection::Driver) => return Some("Nên giữ: tiện ích trình điều khiển phần cứng"),
        _ => {}
    }
    if p.contains("/windows/") || p.starts_with("c:/windows") {
        return Some("Nên giữ: thành phần của Windows");
    }
    if let Some(h) = crate::procs::keep_hint(exe) {
        return Some(if h.starts_with("Bộ gõ") { "Nên giữ: bộ gõ tiếng Việt" } else { "Nên giữ: đồng bộ đám mây" });
    }
    if p.contains("/appdata/local/temp/") || p.contains("/windows/temp/") || p.contains("/temp/") {
        return Some("Cần xem kỹ: chạy từ thư mục tạm, có thể là phần mềm không mong muốn");
    }
    if p.contains("update") || p.contains("updater") {
        return Some("Có thể tắt: trình cập nhật");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(exe_from_command(r#""C:\Program Files\Zalo\Zalo.exe" --startup"#), r"C:\Program Files\Zalo\Zalo.exe");
        assert_eq!(exe_from_command(r"C:\Program Files\X App\x.exe -min"), r"C:\Program Files\X App\x.exe");
        assert_eq!(exe_from_command(r"C:\Tools\a.exe"), r"C:\Tools\a.exe");
        assert_eq!(exe_from_command(r"rundll32.exe shell32.dll,Control"), "rundll32.exe");
        assert_eq!(exe_from_command(""), "");
    }

    #[test]
    fn approved_round_trip() {
        assert!(approved_enabled(None));
        assert!(approved_enabled(Some(&[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(approved_enabled(Some(&[0x06, 0, 0, 0])));
        assert!(!approved_enabled(Some(&[0x03, 0, 0, 0])));
        assert!(!approved_enabled(Some(&[0x07, 0, 0, 0])));
        let off = approved_value(false, unix_to_filetime(1_767_000_000));
        assert_eq!(off.len(), 12);
        assert!(!approved_enabled(Some(&off)));
        assert!(approved_enabled(Some(&approved_value(true, 0))));
        assert_eq!(unix_to_filetime(0), 116_444_736_000_000_000);
    }

    #[test]
    fn hints() {
        assert!(hint(r"C:\Program Files\BKAV\BkavHome.exe").unwrap().starts_with("Nên giữ"));
        assert!(hint(r"C:\Users\a\AppData\Local\Microsoft\OneDrive\OneDrive.exe").unwrap().contains("đồng bộ"));
        assert!(hint(r"C:\Users\a\AppData\Local\Temp\x\run.exe").unwrap().starts_with("Cần xem kỹ"));
        assert!(hint(r"C:\Program Files\Zalo\Zalo.exe").is_none());
    }
}
