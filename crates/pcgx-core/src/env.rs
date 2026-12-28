//! Mở rộng biến môi trường trong đường dẫn của bộ luật
//! (%LOCALAPPDATA%, %APPDATA%, ~ ...) và tìm các thư mục thật đang tồn tại.

use std::collections::HashMap;
use std::path::PathBuf;

/// Các biến mà bộ luật được phép dùng. Tên viết hoa.
const KNOWN_VARS: &[&str] = &[
    "LOCALAPPDATA",
    "APPDATA",
    "TEMP",
    "USERPROFILE",
    "WINDIR",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "PROGRAMDATA",
    "PROGRAMFILES",
    "PROGRAMFILES(X86)",
    "HOME",
];

#[derive(Debug, Clone, Default)]
pub struct Env {
    vars: HashMap<String, String>,
}

impl Env {
    /// Đọc biến môi trường của máy đang chạy.
    pub fn from_system() -> Self {
        let mut vars = HashMap::new();
        for (k, v) in std::env::vars_os() {
            let k = k.to_string_lossy().to_uppercase();
            if KNOWN_VARS.contains(&k.as_str()) {
                vars.insert(k, v.to_string_lossy().into_owned());
            }
        }
        if !vars.contains_key("WINDIR") {
            if let Some(v) = vars.get("SYSTEMROOT").cloned() {
                vars.insert("WINDIR".into(), v);
            }
        }
        Self { vars }
    }

    /// Dùng cho kiểm thử: tự đặt các biến.
    pub fn from_map<I, K, V>(it: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Self {
            vars: it
                .into_iter()
                .map(|(k, v)| (k.into().to_uppercase(), v.into()))
                .collect(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.vars.get(&name.to_uppercase()).map(|s| s.as_str())
    }

    /// Thay %BIEN% và ~ ở đầu chuỗi. Giá trị biến được escape để không bị
    /// hiểu nhầm là ký tự mẫu glob (ví dụ thư mục có dấu [ ]).
    /// Trả về None nếu chuỗi dùng biến không tồn tại trên máy này.
    pub fn expand(&self, pattern: &str) -> Option<String> {
        let mut out = String::new();
        let mut rest = pattern;
        if let Some(r) = rest.strip_prefix("~/") {
            out.push_str(&glob::Pattern::escape(self.get("HOME")?));
            out.push('/');
            rest = r;
        } else if rest == "~" {
            return Some(glob::Pattern::escape(self.get("HOME")?));
        }
        loop {
            match rest.find('%') {
                None => {
                    out.push_str(rest);
                    break;
                }
                Some(i) => {
                    out.push_str(&rest[..i]);
                    let after = &rest[i + 1..];
                    let end = after.find('%')?;
                    let name = &after[..end];
                    out.push_str(&glob::Pattern::escape(self.get(name)?));
                    rest = &after[end + 1..];
                }
            }
        }
        Some(out)
    }

    /// Mở rộng một mẫu đường dẫn thành các thư mục hoặc tệp thật đang tồn tại.
    pub fn resolve(&self, pattern: &str) -> Vec<PathBuf> {
        let Some(expanded) = self.expand(pattern) else {
            return Vec::new();
        };
        let opts = glob::MatchOptions {
            case_sensitive: false,
            require_literal_separator: true,
            require_literal_leading_dot: false,
        };
        match glob::glob_with(&expanded, opts) {
            Ok(paths) => paths.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_vars_and_home() {
        let env = Env::from_map([("LOCALAPPDATA", "C:/Users/a/AppData/Local"), ("HOME", "/Users/a")]);
        assert_eq!(env.expand("%LOCALAPPDATA%/Temp").unwrap(), "C:/Users/a/AppData/Local/Temp");
        assert_eq!(env.expand("%localappdata%/x").unwrap(), "C:/Users/a/AppData/Local/x");
        assert_eq!(env.expand("~/Library/Caches").unwrap(), "/Users/a/Library/Caches");
        assert!(env.expand("%APPDATA%/x").is_none());
        assert!(env.expand("%BROKEN").is_none());
    }

    #[test]
    fn escapes_glob_chars_in_values() {
        let env = Env::from_map([("HOME", "/tmp/a[1]")]);
        assert_eq!(env.expand("~/x").unwrap(), "/tmp/a[[]1[]]/x");
    }

    #[test]
    fn resolves_globs_with_wildcard_profiles() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("User Data/Default/Cache")).unwrap();
        std::fs::create_dir_all(dir.path().join("User Data/Profile 1/Cache")).unwrap();
        let env = Env::from_map([("LOCALAPPDATA", dir.path().to_string_lossy().to_string())]);
        let mut got = env.resolve("%LOCALAPPDATA%/User Data/*/Cache");
        got.sort();
        assert_eq!(got.len(), 2);
    }
}
