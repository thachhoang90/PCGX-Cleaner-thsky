//! Quy tắc cho trang Ứng dụng chạy ngầm: gộp tiến trình theo ứng dụng
//! và danh sách cấm cứng. Không đọc hệ thống ở đây, chỉ nhận tên và đường dẫn,
//! để kiểm thử được trên mọi máy. Phần đọc tiến trình và gửi lệnh đóng nằm ở app.
//!
//! Mọi lệnh đóng hay buộc tắt đều phải gọi `protection` ngay trước khi tác động.

use serde::Serialize;

/// Hệ điều hành mà quy tắc áp dụng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Other,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Other
        }
    }
}

/// Lý do một ứng dụng bị khóa, không cho đóng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protection {
    /// Thành phần của hệ điều hành.
    System,
    /// Phần mềm diệt virus hoặc bảo mật.
    Security,
    /// Tiện ích của trình điều khiển phần cứng.
    Driver,
    /// Chính PCGX Cleaner.
    SelfApp,
    /// Không đọc được đường dẫn tệp chạy (thường do thiếu quyền).
    Unreadable,
}

impl Protection {
    pub fn label(self) -> &'static str {
        match self {
            Protection::System => "Thành phần của hệ điều hành",
            Protection::Security => "Phần mềm bảo mật",
            Protection::Driver => "Tiện ích trình điều khiển phần cứng",
            Protection::SelfApp => "Chính PCGX Cleaner",
            Protection::Unreadable => "Không đọc được tệp chạy",
        }
    }
}

/// Chuẩn hóa đường dẫn để so sánh: chữ thường, dấu gạch chéo xuôi.
pub fn norm(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Tên tệp chạy của tiến trình lõi Windows, luôn khóa dù nằm ở đâu.
const WIN_CORE: &[&str] = &[
    "system",
    "registry",
    "memory compression",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "explorer.exe",
    "sihost.exe",
    "ctfmon.exe",
    "taskhostw.exe",
    "runtimebroker.exe",
    "searchhost.exe",
    "searchapp.exe",
    "searchui.exe",
    "startmenuexperiencehost.exe",
    "shellexperiencehost.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "lockapp.exe",
    "securityhealthsystray.exe",
    "securityhealthservice.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "mpdefendercoreservice.exe",
    "smartscreen.exe",
    "audiodg.exe",
    "conhost.exe",
    "dllhost.exe",
    "wudfhost.exe",
    "spoolsv.exe",
    "userinit.exe",
    "logonui.exe",
    "consent.exe",
    "widgets.exe",
    "widgetservice.exe",
    "phoneexperiencehost.exe",
    "useroobebroker.exe",
];

/// Tên tiến trình lõi macOS, phòng khi nằm ngoài các thư mục hệ thống.
const MAC_CORE: &[&str] = &[
    "kernel_task",
    "launchd",
    "windowserver",
    "loginwindow",
    "finder",
    "dock",
    "systemuiserver",
    "controlcenter",
    "notificationcenter",
    "spotlight",
    "coreaudiod",
    "cfprefsd",
];

/// Thư mục hệ thống của macOS.
const MAC_SYSTEM_DIRS: &[&str] = &[
    "/system/",
    "/usr/",
    "/bin/",
    "/sbin/",
    "/library/apple/",
    "/private/var/",
    "/library/systemextensions/",
];

/// Đoạn đường dẫn của các hãng bảo mật phổ biến (so trên đường dẫn đã chuẩn hóa).
const SECURITY_HINTS: &[&str] = &[
    "/windows defender",
    "/microsoft/windows defender",
    "/kaspersky",
    "/avast",
    "/avg/",
    "/bitdefender",
    "/eset/",
    "/norton",
    "/mcafee",
    "/malwarebytes",
    "/sophos",
    "/trend micro",
    "/bkav",
    "/crowdstrike",
    "/sentinelone",
    "/symantec",
    "/f-secure",
    "/panda security",
    "/webroot",
    "/comodo",
    "/360/",
    "/360safe",
    "/qihoo",
    "/totalav",
    "/surfshark antivirus",
    "/littlesnitch",
    "/little snitch",
    "/lulu.app",
    "/blockblock",
    "/objective-see",
];

/// Đoạn đường dẫn của tiện ích trình điều khiển phần cứng.
const DRIVER_HINTS: &[&str] = &[
    "/realtek",
    "/synaptics",
    "/elantech",
    "/elan/",
    "/conexant",
    "/dolby",
    "/waves/maxxaudio",
    "/nvidia corporation/nvcontainer",
    "/nvidia corporation/display",
    "/intel/intel(r) management engine",
    "/intel/wireless",
    "/intel/bluetooth",
    "/amd/cnext",
    "/logitech/logi options",
    "/razer/synapse",
    "/hp/hp hotkey",
    "/lenovo/vantage",
    "/asus/armourycrate",
    "/dell/updatepackage",
];

/// Kiểm tra một tiến trình có bị khóa không.
///
/// `exe` là đường dẫn tệp chạy (rỗng nếu không đọc được), `name` là tên tiến trình,
/// `windir` là thư mục Windows (ví dụ `C:\Windows`), `self_exe` là tệp chạy của chính app.
pub fn protection(
    os: Os,
    exe: &str,
    name: &str,
    windir: Option<&str>,
    self_exe: Option<&str>,
) -> Option<Protection> {
    let lname = name.to_lowercase();
    if exe.is_empty() {
        return Some(Protection::Unreadable);
    }
    let p = norm(exe);
    if let Some(s) = self_exe {
        if !s.is_empty() && norm(s) == p {
            return Some(Protection::SelfApp);
        }
    }
    match os {
        Os::Windows => {
            let file = p.rsplit('/').next().unwrap_or("");
            if WIN_CORE.contains(&file) || WIN_CORE.contains(&lname.as_str()) {
                return Some(Protection::System);
            }
            if let Some(w) = windir {
                let w = norm(w);
                let w = w.trim_end_matches('/');
                if !w.is_empty() && (p.starts_with(&format!("{w}/")) || p == w) {
                    return Some(Protection::System);
                }
            }
            // Ổ đĩa ảo như \\?\ hay \Device\ không phải đường dẫn thường: coi như hệ thống.
            if p.starts_with("//?/") && p.contains("/windows/") {
                return Some(Protection::System);
            }
        }
        Os::Mac => {
            if MAC_SYSTEM_DIRS.iter().any(|d| p.starts_with(d)) {
                return Some(Protection::System);
            }
            if MAC_CORE.contains(&lname.as_str()) {
                return Some(Protection::System);
            }
        }
        Os::Other => {
            if p.starts_with("/usr/")
                || p.starts_with("/bin/")
                || p.starts_with("/sbin/")
                || p.starts_with("/lib")
            {
                return Some(Protection::System);
            }
        }
    }
    if SECURITY_HINTS.iter().any(|h| p.contains(h)) {
        return Some(Protection::Security);
    }
    if DRIVER_HINTS.iter().any(|h| p.contains(h)) {
        return Some(Protection::Driver);
    }
    None
}

/// Nhắc trước khi đóng những ứng dụng nên giữ chạy. Vẫn cho đóng.
pub fn keep_hint(exe: &str) -> Option<&'static str> {
    let p = norm(exe);
    let file = p.rsplit('/').next().unwrap_or("");
    let has = |s: &str| p.contains(s);
    if has("/onedrive")
        || has("/google/drive")
        || has("googledrivefs")
        || has("/dropbox")
        || has("google drive.app")
        || has("/icloud")
        || has("/box/box")
        || has("/megasync")
    {
        return Some("Đang đồng bộ tệp lên đám mây. Đóng thì việc đồng bộ dừng tới lần mở sau.");
    }
    if file.starts_with("unikey")
        || file.starts_with("evkey")
        || has("/openkey")
        || has("gotiengviet")
    {
        return Some("Bộ gõ tiếng Việt. Đóng thì không gõ được tiếng Việt cho tới khi mở lại.");
    }
    None
}

/// Tiến trình phụ mà một ứng dụng khác mở ra để vẽ giao diện web (WebView2).
/// Tiến trình này được tính về ứng dụng cha, không thành một ứng dụng riêng.
pub fn is_embedded_helper(os: Os, exe: &str) -> bool {
    match os {
        Os::Windows => norm(exe).ends_with("/msedgewebview2.exe"),
        _ => false,
    }
}

/// Khóa gộp: các tiến trình cùng khóa là một ứng dụng.
/// macOS: gói .app ngoài cùng (các Helper nằm bên trong gói của ứng dụng chính).
/// Windows: đường dẫn tệp chạy.
pub fn group_key(os: Os, exe: &str) -> String {
    let p = norm(exe);
    if os == Os::Mac {
        if let Some(i) = p.find(".app/") {
            return p[..i + 4].to_string();
        }
    }
    p
}

/// Tên hiển thị của ứng dụng từ đường dẫn tệp chạy hoặc gói .app.
pub fn display_name(os: Os, exe: &str) -> String {
    let unified = exe.replace('\\', "/");
    if os == Os::Mac {
        let lower = unified.to_lowercase();
        if let Some(i) = lower.find(".app/") {
            let bundle = &unified[..i];
            return bundle.rsplit('/').next().unwrap_or(bundle).to_string();
        }
    }
    let file = unified.rsplit('/').next().unwrap_or(&unified);
    let stem = if file.to_lowercase().ends_with(".exe") {
        &file[..file.len() - 4]
    } else {
        file
    };
    stem.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Option<&str> = Some(r"C:\Windows");

    #[test]
    fn windows_system_is_locked() {
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Windows\System32\svchost.exe",
                "svchost.exe",
                WIN,
                None
            ),
            Some(Protection::System)
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\WINDOWS\explorer.exe",
                "explorer.exe",
                WIN,
                None
            ),
            Some(Protection::System)
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Windows\SystemApps\X\y.exe",
                "y.exe",
                WIN,
                None
            ),
            Some(Protection::System)
        );
        // Tên lõi bị khóa dù đặt ở chỗ khác.
        assert_eq!(
            protection(Os::Windows, r"D:\fake\csrss.exe", "csrss.exe", WIN, None),
            Some(Protection::System)
        );
    }

    #[test]
    fn windows_folder_prefix_is_exact() {
        // C:\WindowsApps không phải C:\Windows.
        assert_eq!(
            protection(Os::Windows, r"C:\WindowsTools\a.exe", "a.exe", WIN, None),
            None
        );
    }

    #[test]
    fn security_and_drivers_are_locked() {
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\ProgramData\Microsoft\Windows Defender\Platform\4.18\MsMpEng.exe",
                "MsMpEng.exe",
                WIN,
                None
            ),
            Some(Protection::System)
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Program Files\BKAV\BkavHome.exe",
                "BkavHome.exe",
                WIN,
                None
            ),
            Some(Protection::Security)
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Program Files\ESET\ESET Security\egui.exe",
                "egui.exe",
                WIN,
                None
            ),
            Some(Protection::Security)
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Program Files\Realtek\Audio\HDA\RtkNGUI64.exe",
                "RtkNGUI64.exe",
                WIN,
                None
            ),
            Some(Protection::Driver)
        );
        assert_eq!(
            protection(
                Os::Mac,
                "/Applications/Malwarebytes.app/Contents/MacOS/Malwarebytes",
                "Malwarebytes",
                None,
                None
            ),
            Some(Protection::Security)
        );
    }

    #[test]
    fn self_and_unreadable_are_locked() {
        let me = r"C:\Program Files\PCGX Cleaner\pcgx-cleaner.exe";
        assert_eq!(
            protection(Os::Windows, me, "pcgx-cleaner.exe", WIN, Some(me)),
            Some(Protection::SelfApp)
        );
        assert_eq!(
            protection(Os::Windows, "", "x.exe", WIN, Some(me)),
            Some(Protection::Unreadable)
        );
    }

    #[test]
    fn ordinary_apps_are_allowed() {
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Users\a\AppData\Local\Programs\Zalo\Zalo.exe",
                "Zalo.exe",
                WIN,
                None
            ),
            None
        );
        assert_eq!(
            protection(
                Os::Windows,
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                "chrome.exe",
                WIN,
                None
            ),
            None
        );
        assert_eq!(
            protection(
                Os::Mac,
                "/Applications/Slack.app/Contents/MacOS/Slack",
                "Slack",
                None,
                None
            ),
            None
        );
    }

    #[test]
    fn mac_system_is_locked() {
        assert_eq!(
            protection(
                Os::Mac,
                "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder",
                "Finder",
                None,
                None
            ),
            Some(Protection::System)
        );
        assert_eq!(
            protection(Os::Mac, "/usr/libexec/trustd", "trustd", None, None),
            Some(Protection::System)
        );
    }

    #[test]
    fn keep_hints() {
        assert!(keep_hint(r"C:\Users\a\AppData\Local\Microsoft\OneDrive\OneDrive.exe").is_some());
        assert!(keep_hint(r"C:\Tools\UniKeyNT.exe").is_some());
        assert!(keep_hint(r"C:\Program Files\Google\Chrome\Application\chrome.exe").is_none());
    }

    #[test]
    fn grouping_and_names() {
        let a = group_key(Os::Mac, "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper");
        let b = group_key(
            Os::Mac,
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        );
        assert_eq!(a, b);
        assert_eq!(
            display_name(
                Os::Mac,
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
            ),
            "Google Chrome"
        );
        assert_eq!(
            display_name(Os::Windows, r"C:\Program Files\Zalo\Zalo.exe"),
            "Zalo"
        );
        assert_eq!(
            group_key(Os::Windows, r"C:\A\Chrome.EXE"),
            group_key(Os::Windows, r"c:/a/chrome.exe")
        );
        assert!(is_embedded_helper(
            Os::Windows,
            r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\131\msedgewebview2.exe"
        ));
    }
}
