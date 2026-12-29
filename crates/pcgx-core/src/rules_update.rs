//! Cập nhật bộ luật qua mạng (giai đoạn 6).
//!
//! Bộ luật quyết định app được xóa gì, nên bản tải về phải qua đủ các bước:
//! 1. Chữ ký ed25519 khớp khóa công khai gắn sẵn trong app (rules/update-pubkey.txt lúc build).
//! 2. Đọc được, đúng hệ điều hành, không trùng mã, mỗi luật có đường dẫn.
//! 3. Số phiên bản lớn hơn bộ luật đang dùng.
//! 4. Không luật nào có thư mục gốc nằm trong vùng cấm. Vùng cấm không bao giờ tải qua mạng.
//! 5. Luật nào trong bản đi kèm bị khóa dọn (Windows Update, Windows.old, nhật ký hệ thống Mac)
//!    thì bản tải về cũng phải giữ khóa đó.
//! Bản tải về được lưu kèm chữ ký và kiểm lại toàn bộ mỗi lần app mở.

use crate::env::Env;
use crate::protect::Protector;
use crate::rules::{builtin_rules, RuleSet};
use base64::Engine;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use std::path::Path;

const PUBKEY_FILE: &str = include_str!("../../../rules/update-pubkey.txt");

/// Khóa công khai gắn trong bản build, hoặc None nếu kho chưa có khóa.
pub fn embedded_pubkey() -> Option<VerifyingKey> {
    parse_pubkey(PUBKEY_FILE)
}

pub fn parse_pubkey(text: &str) -> Option<VerifyingKey> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(line).ok()?;
    let arr: [u8; 32] = bytes.try_into().ok()?;
    VerifyingKey::from_bytes(&arr).ok()
}

/// So hai số phiên bản dạng 2026.12.29.1 theo từng phần số.
pub fn version_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parse(candidate) > parse(current)
}

/// Phần cố định của đường dẫn luật, trước ký tự đại diện đầu tiên.
fn fixed_root(expanded: &str) -> String {
    expanded.split('*').next().unwrap_or("").trim_end_matches(['\\', '/']).to_string()
}

/// Kiểm một bộ luật tải về. Trả về bộ luật nếu đạt mọi điều kiện.
pub fn verify(
    json: &[u8],
    sig_b64: &str,
    key: &VerifyingKey,
    os: &str,
    current_version: &str,
    env: &Env,
    prot: &Protector,
) -> Result<RuleSet, String> {
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(sig_b64.trim())
        .map_err(|_| "Chữ ký không đọc được.".to_string())?;
    let sig = Signature::from_slice(&sig_bytes).map_err(|_| "Chữ ký sai độ dài.".to_string())?;
    key.verify(json, &sig).map_err(|_| "Chữ ký không khớp, bộ luật bị bỏ qua.".to_string())?;

    let text = std::str::from_utf8(json).map_err(|_| "Bộ luật không phải văn bản UTF-8.".to_string())?;
    let set = RuleSet::from_json(text).map_err(|e| e.to_string())?;
    if set.os != os {
        return Err(format!("Bộ luật dành cho {}, không phải {os}.", set.os));
    }
    if !version_newer(&set.version, current_version) {
        return Err(format!("Bộ luật {} không mới hơn bản đang dùng ({current_version}).", set.version));
    }
    for r in &set.rules {
        for p in &r.paths {
            let Some(exp) = env.expand(p) else { continue };
            let root = fixed_root(&exp);
            if root.is_empty() || prot.check(Path::new(&root)).is_some() {
                return Err(format!("Luật {} trỏ vào vùng cấm ({root}), bộ luật bị bỏ qua.", r.id));
            }
        }
    }
    let builtin = builtin_rules(os);
    for b in builtin.rules.iter().filter(|b| b.clean_disabled.is_some()) {
        if let Some(r) = set.rules.iter().find(|r| r.id == b.id) {
            if r.clean_disabled.is_none() {
                return Err(format!("Luật {} không được mở khóa dọn qua bản cập nhật.", r.id));
            }
        }
    }
    Ok(set)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn sign(sk: &SigningKey, data: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(sk.sign(data).to_bytes())
    }

    fn env() -> Env {
        Env::from_map([("HOME", "/Users/u")])
    }

    fn mac_rules(version: &str, path: &str) -> String {
        format!(
            r#"{{"version":"{version}","os":"macos","rules":[{{"id":"x","name":"X","group":"app","paths":["{path}"],"level":"safe","description":"d"}}]}}"#
        )
    }

    #[test]
    fn version_compare_is_numeric() {
        assert!(version_newer("2026.12.29.10", "2026.12.29.9"));
        assert!(!version_newer("2026.12.29.1", "2026.12.29.1"));
        assert!(version_newer("2027.1.1.1", "2026.12.31.5"));
    }

    #[test]
    fn accepts_signed_newer_safe_rules() {
        let sk = key();
        let e = env();
        let p = Protector::builtin_for("macos", &e);
        let json = mac_rules("2099.1.1.1", "~/Library/Caches/Foo");
        let sig = sign(&sk, json.as_bytes());
        assert!(verify(json.as_bytes(), &sig, &sk.verifying_key(), "macos", "2026.12.29.1", &e, &p).is_ok());
    }

    #[test]
    fn rejects_bad_signature_old_version_and_protected_zone() {
        let sk = key();
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let e = env();
        let p = Protector::builtin_for("macos", &e);
        let vk = sk.verifying_key();

        let json = mac_rules("2099.1.1.1", "~/Library/Caches/Foo");
        let bad = sign(&other, json.as_bytes());
        assert!(verify(json.as_bytes(), &bad, &vk, "macos", "2026.12.29.1", &e, &p).is_err());

        // Sửa một byte sau khi ký.
        let sig = sign(&sk, json.as_bytes());
        let tampered = json.replace("Foo", "Fop");
        assert!(verify(tampered.as_bytes(), &sig, &vk, "macos", "2026.12.29.1", &e, &p).is_err());

        let old = mac_rules("2026.1.1.1", "~/Library/Caches/Foo");
        assert!(verify(old.as_bytes(), &sign(&sk, old.as_bytes()), &vk, "macos", "2026.12.29.1", &e, &p).is_err());

        let evil = mac_rules("2099.1.1.1", "~/Documents");
        assert!(verify(evil.as_bytes(), &sign(&sk, evil.as_bytes()), &vk, "macos", "2026.12.29.1", &e, &p).is_err());

        let wrong_os = mac_rules("2099.1.1.1", "~/Library/Caches/Foo");
        assert!(verify(wrong_os.as_bytes(), &sign(&sk, wrong_os.as_bytes()), &vk, "windows", "2026.12.29.1", &e, &p).is_err());
    }

    #[test]
    fn cannot_unlock_system_task_rules() {
        let sk = key();
        let e = env();
        let p = Protector::builtin_for("macos", &e);
        let json = r#"{"version":"2099.1.1.1","os":"macos","rules":[{"id":"mac.logs.system","name":"L","group":"system","paths":["/Library/Logs"],"level":"safe","description":"d"}]}"#;
        let r = verify(json.as_bytes(), &sign(&sk, json.as_bytes()), &sk.verifying_key(), "macos", "2026.12.29.1", &e, &p);
        assert!(r.is_err());
    }

    #[test]
    fn pubkey_file_parsing() {
        let sk = key();
        let b64 = base64::engine::general_purpose::STANDARD.encode(sk.verifying_key().to_bytes());
        assert!(parse_pubkey(&format!("# ghi chú\n\n{b64}\n")).is_some());
        assert!(parse_pubkey("# chưa có khóa\n").is_none());
        // Tệp khóa trong kho lúc này chưa có khóa thật hoặc có khóa hợp lệ; không được làm hỏng build.
        let _ = embedded_pubkey();
    }
}
