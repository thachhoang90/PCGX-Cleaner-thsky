//! Lõi của PCGX Cleaner: bộ luật, mở rộng đường dẫn, vùng cấm,
//! quét rác (chỉ đọc) và phân tích ổ đĩa.
//!
//! Quét và phân tích chỉ đọc. Mọi thao tác xóa nằm trong module `clean`,
//! luôn quét lại và kiểm tra lại từng tệp ngay trước khi xóa.

pub mod admin;
pub mod analyze;
pub mod category;
pub mod clean;
pub mod dupes;
pub mod env;
pub mod fastwalk;
pub mod fsmeta;
pub mod history;
pub mod installers;
pub mod model;
pub mod previews;
pub mod procs;
pub mod protect;
pub mod rules;
pub mod rules_update;
pub mod schedule;
pub mod scan;
pub mod startup;
pub mod trash;
pub mod uninstall;

pub use analyze::{analyze_disk, AnalyzeOptions, DiskReport};
pub use env::Env;
pub use model::SafetyLevel;
pub use protect::Protector;
pub use rules::{builtin_rules, Rule, RuleSet};
pub use scan::{quick_scan, ScanOptions, ScanReport};
