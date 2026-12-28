//! Lõi của PCGX Cleaner: bộ luật, mở rộng đường dẫn, vùng cấm,
//! quét rác (chỉ đọc) và phân tích ổ đĩa.
//!
//! Giai đoạn 1: KHÔNG có hàm xóa nào trong crate này. Mọi thao tác
//! đều chỉ đọc siêu dữ liệu tệp.

pub mod analyze;
pub mod category;
pub mod env;
pub mod fsmeta;
pub mod model;
pub mod protect;
pub mod rules;
pub mod scan;

pub use analyze::{analyze_disk, AnalyzeOptions, DiskReport};
pub use env::Env;
pub use model::SafetyLevel;
pub use protect::Protector;
pub use rules::{builtin_rules, Rule, RuleSet};
pub use scan::{quick_scan, ScanOptions, ScanReport};
