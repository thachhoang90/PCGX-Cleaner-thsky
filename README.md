# PCGX Cleaner by thsky

Ứng dụng dọn dẹp máy tính cho Windows và macOS: quét tệp rác, cache do hệ điều hành và phần mềm sinh ra, phân tích ổ đĩa theo thể loại tệp, và chỉ đề xuất xóa những gì chắc chắn an toàn.

## Trạng thái: bản 0.1 (giai đoạn 1, chỉ quét)

Bản này chỉ đọc, chưa có chức năng xóa. Mục đích là kiểm tra số liệu quét trên máy thật trước khi bật chức năng dọn ở giai đoạn 2.

Đã có:

- Quét nhanh theo bộ luật: 32 luật cho Windows (tệp tạm, báo cáo lỗi, bộ đệm hình thu nhỏ, Windows Update, cache của Chrome, Edge, Brave, Cốc Cốc, Firefox, VS Code, Discord, Slack, Claude, công cụ lập trình...), 9 luật cho macOS.
- Ba mức an toàn: An toàn (chọn sẵn), Cần xem, Nguy hiểm (khóa). Phần mềm chủ đang chạy thì nhóm đó tự hạ từ An toàn xuống Cần xem.
- Vùng cấm luôn thắng mọi luật: thư mục hệ thống, pagefile.sys, hiberfil.sys, ổ đĩa ảo (vhdx, vmdk...), khóa, ví, mật khẩu trình duyệt, dữ liệu người dùng.
- Không đi theo symlink, junction; không chạm vào tệp chỉ nằm trên OneDrive để tránh kích hoạt tải về.
- Tệp tài liệu (Word, Excel, PDF...) lẫn trong thư mục rác được tách riêng, không bao giờ tính là rác.
- Phân tích ổ đĩa: thống kê theo 9 thể loại, 300 tệp lớn nhất kèm nhãn an toàn, tìm kiếm, mở thư mục chứa.

## Cài bản chạy thử

Mỗi lần có mã mới, GitHub Actions tự đóng gói bộ cài.

1. Vào tab Actions của kho, mở lượt chạy mới nhất có dấu tích xanh của "Kiểm thử và đóng gói".
2. Kéo xuống mục Artifacts, tải `PCGX-Cleaner-Windows` hoặc `PCGX-Cleaner-macOS` (cần đăng nhập GitHub).
3. Giải nén.

Windows: chạy tệp `PCGX Cleaner_0.1.0_x64-setup.exe`. Bản chưa ký số nên Windows SmartScreen sẽ cảnh báo: bấm "More info" rồi "Run anyway". Muốn đọc đủ các thư mục cần quyền quản trị, bấm chuột phải vào PCGX Cleaner và chọn "Run as administrator".

macOS: mở tệp `.dmg`, kéo PCGX Cleaner vào Applications. Bản chưa ký số nên lần đầu phải bấm chuột phải vào ứng dụng, chọn Open rồi Open. Để quét đủ cache của các ứng dụng sandbox, bật Full Disk Access cho PCGX Cleaner trong System Settings > Privacy & Security.

## Cấu trúc mã

```
crates/pcgx-core/   Lõi Rust: bộ luật, vùng cấm, quét rác, phân tích ổ đĩa (không có hàm xóa)
rules/              Bộ luật JSON cho Windows, macOS và danh sách vùng cấm
src-tauri/          Lớp ứng dụng Tauri 2, các lệnh gọi từ giao diện
src/                Giao diện React + TypeScript
.github/workflows/  Kiểm thử trên 3 hệ điều hành và đóng gói bộ cài
```

## Phát triển

Cần Rust (bản ổn định), Node.js 22. Trên Linux cần thêm thư viện WebKitGTK theo hướng dẫn của Tauri.

```
npm ci
cargo test -p pcgx-core      # kiểm thử an toàn của lõi
npm run tauri dev            # chạy ứng dụng ở chế độ phát triển
npm run tauri build          # đóng gói bộ cài cho máy đang dùng
```

## Thêm một luật dọn rác

Thêm một mục vào `rules/windows.json` hoặc `rules/macos.json`:

```json
{
  "id": "app.vidu",
  "name": "Ví dụ: cache",
  "group": "app",
  "paths": ["%APPDATA%\\ViDu\\Cache"],
  "level": "safe",
  "owner_processes": ["vidu.exe"],
  "description": "Mô tả ngắn và hậu quả khi xóa."
}
```

Kiểm thử `no_windows_rule_points_into_protected_zone` sẽ báo lỗi nếu luật mới trỏ vào vùng cấm.

## Lộ trình

| Giai đoạn | Nội dung | Trạng thái |
|---|---|---|
| 1 | Lõi quét, bộ luật Windows, giao diện, bộ cài chạy thử | Bản 0.1 |
| 2 | Xóa an toàn: kiểm tra tệp đang mở, cách ly 7 ngày, lịch sử, hoàn tác, hộp thoại cảnh báo | Chưa làm |
| 3 | Phân tích ổ đĩa nâng cao: đọc MFT, sơ đồ khối, chuyển tệp vào thùng rác | Chưa làm |
| 4 | Tác vụ cần quyền quản trị: Windows Update, DISM, Windows.old | Chưa làm |
| 5 | Hoàn thiện bản macOS | Chưa làm |
| 6 | Cập nhật bộ luật tự động, ký số, hướng dẫn sử dụng | Chưa làm |

## Giấy phép

MIT.
