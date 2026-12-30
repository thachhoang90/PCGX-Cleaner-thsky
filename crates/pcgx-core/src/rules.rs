//! Bộ luật dọn rác. Mỗi luật mô tả một nhóm rác: ở đâu, mức an toàn,
//! phần mềm chủ, có cần quyền quản trị không. Bộ luật là dữ liệu JSON
//! trong thư mục `rules/` để thêm phần mềm mới không cần sửa code.

use crate::model::SafetyLevel;
use serde::{Deserialize, Serialize};

const WINDOWS_JSON: &str = include_str!("../../../rules/windows.json");
const MACOS_JSON: &str = include_str!("../../../rules/macos.json");

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub name: String,
    /// system, browser, app, dev
    pub group: String,
    /// Thư mục (hoặc tệp) gốc, có thể chứa %BIEN%, ~ và ký tự đại diện *.
    pub paths: Vec<String>,
    /// Chỉ tính tệp có tên khớp các mẫu này. Rỗng = mọi tệp.
    #[serde(default)]
    pub file_patterns: Vec<String>,
    /// Bỏ qua tệp có tên khớp các mẫu này.
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default = "yes")]
    pub recursive: bool,
    /// Chỉ tính tệp cũ hơn số giờ này.
    #[serde(default)]
    pub min_age_hours: u64,
    pub level: SafetyLevel,
    #[serde(default)]
    pub needs_admin: bool,
    /// Tên tiến trình của phần mềm chủ (chữ thường). Đang chạy thì hạ mức.
    #[serde(default)]
    pub owner_processes: Vec<String>,
    pub description: String,
    /// Đường dẫn hoặc mức an toàn chưa kiểm chứng trên máy thật.
    #[serde(default)]
    pub uncertain: bool,
    /// Có giá trị = chỉ quét, chưa cho dọn (kèm lý do hiển thị cho người dùng).
    #[serde(default)]
    pub clean_disabled: Option<String>,
    /// Thư mục bên trong `paths` mà luật này không đụng (có thể chứa biến và *),
    /// ví dụ cache của Adobe được tách sang luật riêng có kiểm phần mềm đang chạy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_dirs: Vec<String>,
    /// `paths` khớp nhiều thư mục phiên bản (ví dụ 9.1.0.3879): giữ lại bản mới nhất,
    /// chỉ tính các bản cũ hơn. Thư mục không mang tên phiên bản bị bỏ qua.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep_newest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleSet {
    pub version: String,
    pub os: String,
    pub rules: Vec<Rule>,
}

#[derive(Debug, thiserror::Error)]
pub enum RuleError {
    #[error("bộ luật không đọc được: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("luật {0} trùng mã")]
    DuplicateId(String),
    #[error("luật {0} không có đường dẫn")]
    NoPath(String),
}

impl RuleSet {
    pub fn from_json(s: &str) -> Result<Self, RuleError> {
        let set: RuleSet = serde_json::from_str(s)?;
        let mut seen = std::collections::HashSet::new();
        for r in &set.rules {
            if !seen.insert(r.id.clone()) {
                return Err(RuleError::DuplicateId(r.id.clone()));
            }
            if r.paths.is_empty() {
                return Err(RuleError::NoPath(r.id.clone()));
            }
        }
        Ok(set)
    }
}

/// Bộ luật đi kèm ứng dụng cho hệ điều hành chỉ định.
pub fn builtin_rules(os: &str) -> RuleSet {
    let src = if os == "macos" { MACOS_JSON } else { WINDOWS_JSON };
    RuleSet::from_json(src).expect("bộ luật đi kèm phải hợp lệ")
}

/// Bộ luật cho hệ điều hành đang chạy.
pub fn builtin_rules_current() -> RuleSet {
    builtin_rules(if cfg!(target_os = "macos") { "macos" } else { "windows" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{env::Env, protect::Protector};
    use std::path::Path;

    #[test]
    fn builtin_rule_files_parse() {
        let w = builtin_rules("windows");
        let m = builtin_rules("macos");
        assert!(w.rules.len() >= 20);
        assert!(m.rules.len() >= 5);
    }

    #[test]
    fn no_windows_rule_points_into_protected_zone() {
        // Mỗi thư mục gốc của luật (phần trước ký tự đại diện) không được nằm trong vùng cấm.
        let env = Env::from_map([
            ("WINDIR", "C:\\Windows"),
            ("SYSTEMDRIVE", "C:"),
            ("USERPROFILE", "C:\\Users\\u"),
            ("TEMP", "C:\\Users\\u\\AppData\\Local\\Temp"),
            ("LOCALAPPDATA", "C:\\Users\\u\\AppData\\Local"),
            ("APPDATA", "C:\\Users\\u\\AppData\\Roaming"),
            ("PROGRAMDATA", "C:\\ProgramData"),
            ("PROGRAMFILES", "C:\\Program Files"),
            ("PROGRAMFILES(X86)", "C:\\Program Files (x86)"),
        ]);
        let p = Protector::builtin_for("windows", &env);
        for r in builtin_rules("windows").rules {
            for path in &r.paths {
                let exp = env.expand(path).expect("biến phải có");
                let fixed: String = exp.split('*').next().unwrap().trim_end_matches(['\\', '/']).to_string();
                assert!(
                    p.check(Path::new(&fixed)).is_none(),
                    "luật {} trỏ vào vùng cấm: {}",
                    r.id,
                    fixed
                );
            }
        }
    }

    #[test]
    fn no_macos_rule_points_into_protected_zone() {
        let env = Env::from_map([("HOME", "/Users/u")]);
        let p = Protector::builtin_for("macos", &env);
        for r in builtin_rules("macos").rules {
            for path in &r.paths {
                let exp = env.expand(path).unwrap();
                let fixed = exp.split('*').next().unwrap().trim_end_matches('/').to_string();
                assert!(p.check(Path::new(&fixed)).is_none(), "luật {} trỏ vào vùng cấm: {}", r.id, fixed);
            }
        }
    }
}
