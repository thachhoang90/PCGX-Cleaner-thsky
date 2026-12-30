//! Vùng cấm: những đường dẫn, tên tệp, phần mở rộng không bao giờ được
//! đề xuất xóa, dù bộ luật nào khớp. Vùng cấm luôn thắng mọi luật.

use crate::env::Env;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct ProtectFile {
    windows: ProtectSpec,
    macos: ProtectSpec,
}

#[derive(Debug, Deserialize, Default)]
pub struct ProtectSpec {
    /// Thư mục gốc bị cấm (mọi thứ bên trong đều cấm, trừ `allow`).
    #[serde(default)]
    pub roots: Vec<String>,
    /// Ngoại lệ bên trong `roots`, dành cho rác đã biết (ví dụ C:\Windows\Temp).
    #[serde(default)]
    pub allow: Vec<String>,
    /// Thư mục dữ liệu người dùng: không bao giờ coi là rác.
    #[serde(default)]
    pub user_data: Vec<String>,
    /// Tên tệp bị cấm ở bất cứ đâu (mẫu glob, không phân biệt hoa thường).
    #[serde(default)]
    pub names: Vec<String>,
    /// Phần mở rộng bị cấm ở bất cứ đâu (không có dấu chấm).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Phần mở rộng tài liệu: trong thư mục rác thì tách riêng, không tính là an toàn.
    #[serde(default)]
    pub document_extensions: Vec<String>,
    /// Tên thư mục bị cấm ở bất cứ đâu, cùng mọi thứ bên trong (mẫu glob, không phân biệt
    /// hoa thường), ví dụ thư mục tự lưu của Premiere Pro nằm cạnh tệp dự án.
    #[serde(default)]
    pub dir_names: Vec<String>,
}

const PROTECTED_JSON: &str = include_str!("../../../rules/protected.json");

/// Lý do một tệp được bảo vệ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectReason {
    /// Tên hoặc phần mở rộng thuộc danh sách cấm (pagefile.sys, *.vhdx, khóa, ví...).
    SensitiveName,
    /// Nằm trong thư mục hệ thống bị cấm.
    SystemFolder,
    /// Nằm trong thư mục dữ liệu người dùng.
    UserData,
    /// Nằm trong thư mục người dùng tự chọn giữ trong Cài đặt.
    UserKeep,
    /// Dự án, bản nháp hoặc tệp tự lưu của phần mềm dựng phim, đồ họa.
    ProjectData,
}

impl ProtectReason {
    pub fn label(self) -> &'static str {
        match self {
            ProtectReason::SensitiveName => "Tệp hệ thống hoặc nhạy cảm",
            ProtectReason::SystemFolder => "Thư mục hệ thống",
            ProtectReason::UserData => "Dữ liệu người dùng",
            ProtectReason::UserKeep => "Thư mục anh chọn giữ",
            ProtectReason::ProjectData => "Dự án hoặc tệp tự lưu",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Protector {
    roots: Vec<String>,
    allow: Vec<String>,
    user_data: Vec<String>,
    keep: Vec<String>,
    names: Vec<glob::Pattern>,
    dir_names: Vec<glob::Pattern>,
    extensions: HashSet<String>,
    document_extensions: HashSet<String>,
}

/// Chuẩn hóa đường dẫn để so sánh: dùng '/', chữ thường, bỏ '/' cuối.
pub fn norm(p: &str) -> String {
    let mut s = p.replace('\\', "/").to_lowercase();
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

fn under(path: &str, root: &str) -> bool {
    path == root || (path.starts_with(root) && path.as_bytes().get(root.len()) == Some(&b'/'))
}

impl Protector {
    /// Vùng cấm dựng sẵn cho hệ điều hành đang chạy.
    pub fn builtin(env: &Env) -> Self {
        let file: ProtectFile = serde_json::from_str(PROTECTED_JSON).expect("rules/protected.json hợp lệ");
        let spec = if cfg!(target_os = "macos") { file.macos } else { file.windows };
        Self::from_spec(&spec, env)
    }

    /// Vùng cấm của một hệ điều hành cụ thể ("windows" hoặc "macos").
    pub fn builtin_for(os: &str, env: &Env) -> Self {
        let file: ProtectFile = serde_json::from_str(PROTECTED_JSON).expect("rules/protected.json hợp lệ");
        let spec = if os == "macos" { file.macos } else { file.windows };
        Self::from_spec(&spec, env)
    }

    pub fn from_spec(spec: &ProtectSpec, env: &Env) -> Self {
        // Không dùng glob ở đây: vùng cấm phải là đường dẫn cố định để không bỏ sót.
        let expand = |v: &Vec<String>| -> Vec<String> {
            v.iter()
                .filter_map(|p| env.expand(p))
                .map(|p| norm(&unescape_glob(&p)))
                .collect()
        };
        Self {
            roots: expand(&spec.roots),
            allow: expand(&spec.allow),
            user_data: expand(&spec.user_data),
            keep: vec![],
            names: spec
                .names
                .iter()
                .filter_map(|n| glob::Pattern::new(&n.to_lowercase()).ok())
                .collect(),
            dir_names: spec
                .dir_names
                .iter()
                .filter_map(|n| glob::Pattern::new(&n.to_lowercase()).ok())
                .collect(),
            extensions: spec.extensions.iter().map(|e| e.to_lowercase()).collect(),
            document_extensions: spec.document_extensions.iter().map(|e| e.to_lowercase()).collect(),
        }
    }

    /// Thêm các thư mục người dùng muốn giữ (đường dẫn thật, không có biến).
    pub fn with_keep(mut self, dirs: &[String]) -> Self {
        self.keep = dirs.iter().filter(|d| !d.trim().is_empty()).map(|d| norm(d.trim())).collect();
        self
    }

    fn name_reason(&self, path: &Path) -> Option<ProtectReason> {
        let name = file_name_lower(path)?;
        if self.names.iter().any(|p| p.matches(&name)) {
            return Some(ProtectReason::SensitiveName);
        }
        if let Some(ext) = ext_of(&name) {
            if self.extensions.contains(ext) {
                return Some(ProtectReason::SensitiveName);
            }
        }
        None
    }

    /// Kiểm tra một tệp hoặc thư mục. `Some` nghĩa là không được xóa.
    pub fn check(&self, path: &Path) -> Option<ProtectReason> {
        if let Some(r) = self.name_reason(path) {
            return Some(r);
        }
        if !self.dir_names.is_empty() {
            let s = path.to_string_lossy().to_lowercase();
            if s.split(['/', '\\']).any(|c| !c.is_empty() && self.dir_names.iter().any(|p| p.matches(c))) {
                return Some(ProtectReason::ProjectData);
            }
        }
        let p = norm(&path.to_string_lossy());
        if self.keep.iter().any(|k| under(&p, k)) {
            return Some(ProtectReason::UserKeep);
        }
        if self.allow.iter().any(|a| under(&p, a)) {
            return None;
        }
        if self.roots.iter().any(|r| under(&p, r)) {
            return Some(ProtectReason::SystemFolder);
        }
        if self.user_data.iter().any(|r| under(&p, r)) {
            return Some(ProtectReason::UserData);
        }
        None
    }

    /// Một thư mục gốc của luật có được phép quét không.
    pub fn rule_dir_allowed(&self, dir: &Path) -> bool {
        self.check(dir).is_none()
    }

    pub fn is_document(&self, path: &Path) -> bool {
        file_name_lower(path)
            .and_then(|n| ext_of(&n).map(|e| self.document_extensions.contains(e)))
            .unwrap_or(false)
    }
}

/// Tên tệp chữ thường. Tách theo cả '/' và '\\' để chạy đúng với đường dẫn Windows
/// ở mọi nơi (kể cả kiểm thử chạy trên Linux).
fn file_name_lower(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let name = s.rsplit(['/', '\\']).next()?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_lowercase())
    }
}

fn ext_of(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() && !name[1..].contains('.') {
        None
    } else {
        Some(ext)
    }
}

/// Bỏ phần escape glob ([[] -> [) mà Env::expand đã thêm.
fn unescape_glob(s: &str) -> String {
    s.replace("[[]", "[").replace("[]]", "]").replace("[*]", "*").replace("[?]", "?")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win() -> Protector {
        let env = Env::from_map([
            ("WINDIR", "C:\\Windows"),
            ("SYSTEMDRIVE", "C:"),
            ("USERPROFILE", "C:\\Users\\user"),
            ("LOCALAPPDATA", "C:\\Users\\user\\AppData\\Local"),
            ("APPDATA", "C:\\Users\\user\\AppData\\Roaming"),
            ("PROGRAMDATA", "C:\\ProgramData"),
            ("PROGRAMFILES", "C:\\Program Files"),
            ("PROGRAMFILES(X86)", "C:\\Program Files (x86)"),
        ]);
        Protector::builtin_for("windows", &env)
    }

    #[test]
    fn sample_screenshot_files_are_protected() {
        let p = win();
        // Bốn tệp lớn nhất trong ảnh mẫu đều không được xóa.
        assert!(p.check(Path::new("C:\\pagefile.sys")).is_some());
        assert!(p
            .check(Path::new("C:\\Users\\user\\AppData\\Local\\Claude-Data\\x\\vm_bundles\\claudevm.bundle\\rootfs.vhdx"))
            .is_some());
        assert!(p.check(Path::new("C:\\Users\\user\\AppData\\Local\\x\\sessiondata.VHDX")).is_some());
        assert!(p.check(Path::new("C:\\System Volume Information\\{903d6b37-ffa4}")).is_some());
    }

    #[test]
    fn windows_root_blocked_but_temp_allowed() {
        let p = win();
        assert_eq!(p.check(Path::new("C:\\Windows\\System32\\kernel32.dll")), Some(ProtectReason::SystemFolder));
        assert_eq!(p.check(Path::new("C:\\Windows\\Temp\\a.tmp")), None);
        assert_eq!(p.check(Path::new("C:\\Windows\\SoftwareDistribution\\Download\\x.cab")), None);
        assert_eq!(p.check(Path::new("C:\\Windows\\SoftwareDistribution\\DataStore\\x.edb")), Some(ProtectReason::SystemFolder));
        // Không nhầm thư mục có tiền tố giống nhau.
        assert_eq!(p.check(Path::new("C:\\Windows.old\\x")), None);
    }

    #[test]
    fn user_data_and_secrets() {
        let p = win();
        assert_eq!(p.check(Path::new("C:\\Users\\user\\Documents\\bai.docx")), Some(ProtectReason::UserData));
        assert_eq!(p.check(Path::new("C:\\Users\\user\\.ssh\\id_rsa")), Some(ProtectReason::SensitiveName));
        assert_eq!(p.check(Path::new("D:\\du-an\\.env")), Some(ProtectReason::SensitiveName));
        assert_eq!(p.check(Path::new("D:\\ketoan\\vi.kdbx")), Some(ProtectReason::SensitiveName));
        assert_eq!(p.check(Path::new("C:\\Users\\user\\AppData\\Local\\Temp\\x.tmp")), None);
        assert!(p.is_document(Path::new("C:\\Users\\user\\AppData\\Local\\Temp\\hopdong.DOCX")));
    }
}
