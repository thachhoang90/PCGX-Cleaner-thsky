//! Bản xem trước nằm cạnh dự án: thư mục video, audio preview của Premiere Pro và
//! ảnh xem trước (không phải Smart Previews) của catalog Lightroom Classic. Chỉ tìm trong
//! thư mục anh chọn; phần mềm tự tạo lại các thư mục này khi cần.

use crate::protect::Protector;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct PreviewDir {
    pub path: String,
    /// premiere_video, premiere_audio, lightroom
    pub kind: String,
    pub size: u64,
    pub files: u64,
}

const MAX_DEPTH: usize = 8;

/// Loại bản xem trước theo tên thư mục, `None` nếu không phải.
pub fn preview_kind(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n == "adobe premiere pro video previews" {
        return Some("premiere_video");
    }
    if n == "adobe premiere pro audio previews" {
        return Some("premiere_audio");
    }
    if n.ends_with(" previews.lrdata") && !n.ends_with("smart previews.lrdata") {
        return Some("lightroom");
    }
    None
}

fn dir_size(p: &Path) -> (u64, u64) {
    let mut size = 0;
    let mut files = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if let Ok(m) = e.metadata() {
                size += m.len();
                files += 1;
            }
        }
    }
    (size, files)
}

/// Tìm các thư mục bản xem trước trong `root`. Không đi theo liên kết, không vào vùng cấm
/// (trừ dữ liệu người dùng, vì đây là thư mục anh tự chọn).
pub fn find_previews(root: &Path, prot: &Protector) -> Vec<PreviewDir> {
    let mut out = vec![];
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            let p = e.path();
            if !allowed(prot, &p) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(kind) = preview_kind(&name) {
                let (size, files) = dir_size(&p);
                out.push(PreviewDir { path: p.to_string_lossy().into_owned(), kind: kind.into(), size, files });
            } else if depth + 1 < MAX_DEPTH {
                stack.push((p, depth + 1));
            }
        }
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

fn allowed(prot: &Protector, p: &Path) -> bool {
    matches!(prot.check(p), None | Some(crate::protect::ProtectReason::UserData))
}

/// Kiểm một thư mục trước khi chuyển vào thùng rác: đúng tên bản xem trước,
/// không phải liên kết, không có gì bên trong thuộc vùng cấm.
pub fn preview_trash_allowed(p: &Path, prot: &Protector) -> Result<(), String> {
    let md = std::fs::symlink_metadata(p).map_err(|_| "Thư mục không còn tồn tại.".to_string())?;
    if !md.is_dir() || md.file_type().is_symlink() {
        return Err("Đây không phải thư mục bản xem trước.".into());
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if preview_kind(&name).is_none() {
        return Err("Đây không phải thư mục bản xem trước của Premiere Pro hay Lightroom.".into());
    }
    if !allowed(prot, p) {
        return Err("Thư mục nằm trong vùng cấm.".into());
    }
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let ep = e.path();
            if !allowed(prot, &ep) {
                return Err(format!("Bên trong có tệp cần giữ: {}", ep.display()));
            }
            if let Ok(ft) = e.file_type() {
                if ft.is_dir() && !ft.is_symlink() {
                    stack.push(ep);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;
    use crate::protect::ProtectSpec;

    #[test]
    fn finds_and_checks() {
        let d = tempfile::tempdir().unwrap();
        let w = |rel: &str, n: usize| {
            let p = d.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0u8; n]).unwrap();
        };
        w("Phim/Adobe Premiere Pro Video Previews/a.mxf", 100);
        w("Phim/Adobe Premiere Pro Audio Previews/a.cfa", 10);
        w("Phim/Adobe Premiere Pro Auto-Save/x.prproj", 5);
        w("Phim/footage/clip.mp4", 1000);
        w("LR/Catalog Previews.lrdata/1/a.lrprev", 50);
        w("LR/Catalog Smart Previews.lrdata/1/a.dng", 70);
        let env = Env::from_map([("HOME", d.path().to_string_lossy().to_string())]);
        let spec = ProtectSpec {
            dir_names: vec!["adobe premiere pro auto-save".into(), "*smart previews.lrdata".into()],
            ..Default::default()
        };
        let prot = Protector::from_spec(&spec, &env);
        let found = find_previews(d.path(), &prot);
        let kinds: Vec<&str> = found.iter().map(|f| f.kind.as_str()).collect();
        assert_eq!(found.len(), 3, "{kinds:?}");
        assert_eq!(found[0].size, 100);
        assert!(preview_trash_allowed(&d.path().join("Phim/Adobe Premiere Pro Video Previews"), &prot).is_ok());
        assert!(preview_trash_allowed(&d.path().join("Phim/footage"), &prot).is_err());
        assert!(preview_trash_allowed(&d.path().join("LR/Catalog Smart Previews.lrdata"), &prot).is_err());
        assert!(preview_trash_allowed(&d.path().join("Phim/Adobe Premiere Pro Auto-Save"), &prot).is_err());
    }
}
