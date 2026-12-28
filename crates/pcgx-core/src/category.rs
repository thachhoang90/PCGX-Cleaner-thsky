//! Phân loại tệp theo phần mở rộng cho màn hình Phân tích ổ đĩa.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Image,
    Audio,
    Document,
    Video,
    Archive,
    Application,
    System,
    AppData,
    Other,
}

pub const ALL: [Category; 9] = [
    Category::Image,
    Category::Audio,
    Category::Document,
    Category::Video,
    Category::Archive,
    Category::Application,
    Category::System,
    Category::AppData,
    Category::Other,
];

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Image => "Hình ảnh",
            Category::Audio => "Nhạc",
            Category::Document => "Tài liệu",
            Category::Video => "Video",
            Category::Archive => "Tập tin nén",
            Category::Application => "Ứng dụng",
            Category::System => "Hệ thống và ổ đĩa ảo",
            Category::AppData => "Dữ liệu phần mềm",
            Category::Other => "Khác",
        }
    }
}

pub fn categorize(ext: &str) -> Category {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "heif" | "tif" | "tiff" | "svg" | "ico" | "raw"
        | "cr2" | "cr3" | "nef" | "arw" | "dng" | "psd" | "avif" => Category::Image,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" | "opus" | "aiff" | "mid" => Category::Audio,
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "rtf" | "odt" | "ods" | "odp" | "csv"
        | "md" | "pages" | "numbers" | "epub" => Category::Document,
        "mp4" | "mkv" | "mov" | "avi" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "ts" | "3gp" => {
            Category::Video
        }
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "cab" | "iso" => Category::Archive,
        "exe" | "msi" | "msix" | "appx" | "dll" | "dmg" | "pkg" | "app" | "apk" | "jar" | "bat" | "cmd" | "ps1" => {
            Category::Application
        }
        "sys" | "vhdx" | "vhd" | "vmdk" | "vdi" | "qcow2" | "drv" | "mui" | "efi" | "evtx" | "etl" | "dat" | "img" => {
            Category::System
        }
        "bin" | "db" | "sqlite" | "ldb" | "log" | "json" | "xml" | "pak" | "cache" | "tmp" | "idx" | "pdb"
        | "asar" | "node" | "pyc" | "class" | "lock" => Category::AppData,
        _ => Category::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_files() {
        assert_eq!(categorize("SYS"), Category::System);
        assert_eq!(categorize("vhdx"), Category::System);
        assert_eq!(categorize("zst"), Category::Archive);
        assert_eq!(categorize("7z"), Category::Archive);
        assert_eq!(categorize("mp4"), Category::Video);
        assert_eq!(categorize("bin"), Category::AppData);
        assert_eq!(categorize("exe"), Category::Application);
        assert_eq!(categorize("xyz"), Category::Other);
    }
}
