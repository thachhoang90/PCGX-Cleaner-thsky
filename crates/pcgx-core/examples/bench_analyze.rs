//! Đo thời gian phân tích một thư mục: cargo run --release --example bench_analyze -- <thư mục>
use pcgx_core::analyze::{analyze_disk, AnalyzeOptions};
use pcgx_core::{builtin_rules, Env, Protector};
use std::sync::atomic::AtomicBool;

fn main() {
    let root = std::env::args().nth(1).expect("cần đường dẫn");
    let env = Env::from_system();
    let prot = Protector::builtin(&env);
    let rules = builtin_rules("windows");
    let t = std::time::Instant::now();
    let r = analyze_disk(root.as_ref(), &rules, &env, &prot, &AnalyzeOptions::default(), &AtomicBool::new(false), |_| {});
    println!("{} tệp, {} byte, {:?}", r.total_files, r.total_size, t.elapsed());
}
