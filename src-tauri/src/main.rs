// Ẩn cửa sổ dòng lệnh khi chạy bản phát hành trên Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Lịch dọn tự động gọi app với tham số này: dọn không giao diện rồi thoát.
    if std::env::args().any(|a| a == "--auto-clean") {
        std::process::exit(pcgx_cleaner_lib::auto_clean());
    }
    pcgx_cleaner_lib::run()
}
