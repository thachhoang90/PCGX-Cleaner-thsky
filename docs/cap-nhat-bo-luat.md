# Cập nhật bộ luật qua mạng

Bộ luật (rules/windows.json, rules/macos.json) là danh sách thư mục rác mà PCGX Cleaner biết. Từ bản 0.6, app có thể nhận bộ luật mới mà không cần cài lại.

## App nhận bộ luật mới thế nào

1. Mỗi ngày một lần khi mở app (nếu bật "Tự kiểm tra bộ luật mới" trong Cài đặt), hoặc khi bấm "Kiểm tra ngay", app tải hai tệp từ nhánh main của kho:
   - `rules/<hệ điều hành>.json`
   - `rules/<hệ điều hành>.json.sig` (chữ ký)
2. Lõi Rust kiểm bộ luật tải về theo thứ tự, sai một bước là bỏ cả bộ:
   - Chữ ký ed25519 khớp khóa công khai gắn trong app lúc đóng gói (rules/update-pubkey.txt).
   - Đọc được, đúng hệ điều hành, không trùng mã luật, luật nào cũng có đường dẫn.
   - Số phiên bản lớn hơn bộ luật đang dùng.
   - Không luật nào có thư mục gốc nằm trong vùng cấm.
   - Các mục chỉ dọn bằng công cụ của hệ điều hành (Windows Update, Windows.old, nhật ký hệ thống của Mac) vẫn bị khóa dọn thường.
3. Bộ luật đạt được lưu kèm chữ ký trong thư mục dữ liệu của app và được kiểm lại mỗi lần dùng. Trong Cài đặt có nút "Dùng lại bộ luật đi kèm".

Vùng cấm (rules/protected.json) không bao giờ tải qua mạng. Nó chỉ đổi khi cài bản app mới. Ngoài ra, lúc dọn lõi vẫn kiểm lại vùng cấm cho từng tệp, nên kể cả một luật lọt qua cũng không xóa được tệp trong vùng cấm.

App chỉ được phép kết nối tới raw.githubusercontent.com (khai báo trong CSP của tauri.conf.json).

## Việc của chủ kho, làm một lần: tạo khóa

Cần Node.js (đã có nếu từng chạy `npm ci`).

```
node scripts/rules-sign.mjs keygen ~/pcgx-rules.private.pem
```

- Khóa riêng lưu ở `~/pcgx-rules.private.pem`. Giữ tệp này ngoài kho, sao lưu cẩn thận, không gửi cho ai. Ai có tệp này là ký được bộ luật cho mọi máy đang cài app.
- Khóa công khai được ghi vào `rules/update-pubkey.txt`. Đưa tệp này lên kho. Từ bản app đóng gói sau đó, app mới nhận bộ luật tải về. Các bản đóng gói trước khi có khóa sẽ báo "chưa có khóa kiểm chữ ký".
- `.gitignore` đã chặn các tệp tên `*.private.pem` và `rules-signing-key*`, phòng khi lỡ lưu khóa trong thư mục kho.

Mất khóa riêng thì không ký thêm được nữa: tạo khóa mới, đưa khóa công khai mới lên kho và đóng gói lại app. Máy đang cài bản cũ phải cài bản mới mới nhận bộ luật ký bằng khóa mới.

## Mỗi lần sửa bộ luật

1. Sửa rules/windows.json hoặc rules/macos.json.
2. Tăng `version` (dạng năm.tháng.ngày.số, ví dụ 2027.1.15.1). App chỉ nhận bản có số lớn hơn.
3. Chạy kiểm thử: `cargo test -p pcgx-core`. Có bài kiểm tra luật trỏ vào vùng cấm.
4. Ký:

```
node scripts/rules-sign.mjs sign ~/pcgx-rules.private.pem rules/windows.json rules/macos.json
```

5. Đưa cả tệp .json và .json.sig lên kho, gộp vào main. Bước kiểm thử trên GitHub Actions cũng kiểm lại chữ ký.

Sửa tệp .json sau khi ký thì chữ ký không còn khớp và app sẽ bỏ qua. Phải ký lại.
