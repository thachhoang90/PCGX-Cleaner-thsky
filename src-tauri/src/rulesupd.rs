//! Giai đoạn 6: bộ luật tải về. Giao diện tải tệp luật và chữ ký từ kho GitHub
//! (raw.githubusercontent.com, CSP chỉ cho phép đúng máy chủ này), lớp này kiểm và lưu.
//! Mỗi lần dùng, bản đã lưu được kiểm lại đầy đủ; hỏng hay không khớp thì quay về bộ luật đi kèm.

use pcgx_core::rules::{builtin_rules, RuleSet};
use pcgx_core::rules_update::{embedded_pubkey, verify};
use pcgx_core::{Env, Protector};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Nơi app tải bộ luật mới: nhánh main của kho.
pub const UPDATE_BASE: &str = "https://raw.githubusercontent.com/thachhoang90/PCGX-Cleaner-thsky/main/rules";

pub fn os_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else {
        "windows"
    }
}

fn dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_local_data_dir().ok().map(|d| d.join("rules"))
}

fn files(app: &AppHandle) -> Option<(PathBuf, PathBuf)> {
    let d = dir(app)?;
    let name = format!("{}.json", os_key());
    Some((d.join(&name), d.join(format!("{name}.sig"))))
}

fn check(json: &[u8], sig: &str) -> Result<RuleSet, String> {
    let key = embedded_pubkey().ok_or("Bản app này chưa có khóa kiểm chữ ký bộ luật.")?;
    let env = Env::from_system();
    let prot = Protector::builtin(&env);
    let builtin = builtin_rules(os_key());
    verify(json, sig, &key, os_key(), &builtin.version, &env, &prot)
}

/// Bộ luật đang dùng: bản tải về nếu còn hợp lệ, không thì bản đi kèm.
pub fn current(app: &AppHandle) -> RuleSet {
    match app.path().app_local_data_dir() {
        Ok(d) => current_in(&d),
        Err(_) => builtin_rules(os_key()),
    }
}

/// Như `current`, theo thư mục dữ liệu (dùng khi chạy không giao diện).
pub fn current_in(data_dir: &std::path::Path) -> RuleSet {
    let d = data_dir.join("rules");
    let name = format!("{}.json", os_key());
    let (j, s) = (d.join(&name), d.join(format!("{name}.sig")));
    if let (Ok(json), Ok(sig)) = (std::fs::read(&j), std::fs::read_to_string(&s)) {
        if let Ok(set) = check(&json, &sig) {
            return set;
        }
    }
    builtin_rules(os_key())
}

#[derive(Serialize)]
pub struct RulesInfo {
    /// App có khóa kiểm chữ ký không; không có thì không nhận bộ luật tải về.
    pub can_update: bool,
    pub source: &'static str,
    pub version: String,
    pub builtin_version: String,
    pub count: usize,
    pub json_url: String,
    pub sig_url: String,
}

pub fn info(app: &AppHandle) -> RulesInfo {
    let cur = current(app);
    let builtin = builtin_rules(os_key());
    RulesInfo {
        can_update: embedded_pubkey().is_some(),
        source: if cur.version != builtin.version { "downloaded" } else { "builtin" },
        version: cur.version.clone(),
        builtin_version: builtin.version,
        count: cur.rules.len(),
        json_url: format!("{UPDATE_BASE}/{}.json", os_key()),
        sig_url: format!("{UPDATE_BASE}/{}.json.sig", os_key()),
    }
}

/// Kiểm và lưu bộ luật tải về. Trả về số phiên bản mới.
pub fn apply(app: &AppHandle, json: &str, sig: &str) -> Result<String, String> {
    // So với bản đang dùng, không chỉ bản đi kèm, để không lùi về bản cũ hơn đã tải.
    let cur = current(app);
    let set = check(json.as_bytes(), sig)?;
    if !pcgx_core::rules_update::version_newer(&set.version, &cur.version) {
        return Err(format!("Đang dùng bộ luật mới nhất ({}).", cur.version));
    }
    let (j, s) = files(app).ok_or("Không tìm thấy thư mục dữ liệu của ứng dụng.")?;
    if let Some(d) = j.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&j, json).map_err(|e| e.to_string())?;
    std::fs::write(&s, sig).map_err(|e| e.to_string())?;
    Ok(set.version)
}

/// Bỏ bản tải về, dùng lại bộ luật đi kèm.
pub fn reset(app: &AppHandle) -> Result<(), String> {
    if let Some((j, s)) = files(app) {
        let _ = std::fs::remove_file(j);
        let _ = std::fs::remove_file(s);
    }
    Ok(())
}
