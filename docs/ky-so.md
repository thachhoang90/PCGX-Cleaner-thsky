# Chuẩn bị ký số bộ cài

Hiện bộ cài chưa ký số (anh đã chốt dùng nội bộ). Hậu quả: Windows SmartScreen cảnh báo "không rõ nhà phát hành", macOS chặn lần mở đầu tiên. Quy trình đóng gói đã có sẵn chỗ gắn chứng thư: khi chủ kho thêm các secret dưới đây vào GitHub (Settings > Secrets and variables > Actions), lần đóng gói sau sẽ tự ký. Chưa có secret thì đóng gói không ký như cũ.

Việc mua chứng thư và tạo secret là của chủ kho. Không đưa chứng thư, mật khẩu hay khóa vào mã nguồn.

## macOS

Cần tài khoản Apple Developer Program (trả phí theo năm) để có chứng thư "Developer ID Application" và công chứng (notarize) với Apple.

| Secret | Nội dung |
|---|---|
| APPLE_CERTIFICATE | Tệp .p12 của chứng thư Developer ID Application, mã hóa base64 |
| APPLE_CERTIFICATE_PASSWORD | Mật khẩu đặt khi xuất tệp .p12 |
| APPLE_SIGNING_IDENTITY | Tên chứng thư, dạng "Developer ID Application: Tên (MÃ_NHÓM)" |
| APPLE_ID | Email tài khoản Apple Developer (để công chứng) |
| APPLE_PASSWORD | Mật khẩu dành riêng cho ứng dụng (app-specific password) tạo ở appleid.apple.com |
| APPLE_TEAM_ID | Mã nhóm 10 ký tự trong trang tài khoản Apple Developer |

Xuất .p12 ra base64 trên Mac: `base64 -i chungthu.p12 | pbcopy`, rồi dán vào secret.

Ba secret đầu là đủ để ký. Thêm ba secret sau thì Tauri công chứng luôn, macOS mở app không còn hỏi. Các tên biến này là tên Tauri đọc khi đóng gói [CẦN KIỂM CHỨNG lại trên tài liệu Tauri 2 lúc làm thật].

## Windows

| Secret | Nội dung |
|---|---|
| WINDOWS_CERTIFICATE | Tệp .pfx của chứng thư ký mã (code signing), mã hóa base64 |
| WINDOWS_CERTIFICATE_PASSWORD | Mật khẩu của tệp .pfx |

Xuất base64 trên Windows PowerShell: `[Convert]::ToBase64String([IO.File]::ReadAllBytes("chungthu.pfx")) | Set-Clipboard`.

Quy trình sẽ nhập chứng thư vào máy đóng gói, ký cả app lẫn bộ cài bằng SHA-256 và đóng dấu thời gian.

Lưu ý quan trọng: theo quy định chung của các nhà cấp chứng thư từ năm 2023, khóa riêng của chứng thư ký mã mới phải nằm trên thiết bị phần cứng (USB token) hoặc dịch vụ ký trên đám mây, nên thường không xuất được ra tệp .pfx [CẦN KIỂM CHỨNG với nhà cung cấp anh chọn]. Khi đó cách hợp với GitHub Actions là dịch vụ ký trên đám mây (ví dụ Azure Trusted Signing, hoặc dịch vụ ký từ xa của nhà cấp chứng thư). Tauri 2 hỗ trợ việc này qua tùy chọn `bundle.windows.signCommand`; tôi sẽ nối vào quy trình khi anh chọn xong dịch vụ.

## Bản phát hành

Đẩy một thẻ dạng `v0.6.0` lên kho thì quy trình đóng gói tạo thêm một bản nháp phát hành (draft release) kèm bộ cài. Bản nháp chỉ chủ kho thấy; anh xem lại rồi bấm Publish nếu muốn công khai. Kho đang ở chế độ công khai nên bản phát hành đã Publish ai cũng tải được.
