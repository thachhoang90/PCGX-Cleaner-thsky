# PCGX Cleaner by thsky

Ứng dụng dọn dẹp máy tính cho Windows và macOS: quét tệp rác, cache do hệ điều hành và phần mềm sinh ra, phân tích ổ đĩa theo thể loại tệp, và chỉ đề xuất xóa những gì chắc chắn an toàn.

## Trạng thái: bản 1.6.0

Hướng dẫn sử dụng đầy đủ: [docs/huong-dan-su-dung.md](docs/huong-dan-su-dung.md).

Bản 1.6.0 đưa các tính năng mới sang macOS và thêm hai tiện ích nhỏ:

- Khởi động cùng máy trên Mac: liệt kê LaunchAgent của tài khoản (~/Library/LaunchAgents) và của cả máy, LaunchDaemon. LaunchAgent của tài khoản bật, tắt bằng `launchctl disable/enable gui/<uid>/<nhãn>`, không xóa tệp; mục của cả máy chỉ để xem. Nút Mở Login Items mở đúng trang System Settings vì macOS không cho app khác tắt Login Items.
- Gỡ phần mềm trên Mac: ứng dụng trong /Applications và ~/Applications (cả thư mục con một cấp), bỏ ứng dụng của Apple. Gỡ là chuyển gói .app vào Thùng rác sau khi kiểm ứng dụng đã đóng; ứng dụng trong thư mục con có trình gỡ riêng thì mở trình gỡ đó, không có thì không gỡ. Phần còn sót tìm theo mã định danh gói trong Application Support, Caches, Containers, Saved Application State, Logs, HTTPStorages, WebKit, Cookies, Preferences (Preferences là vùng cấm nên chỉ liệt kê).
- Bộ cài cũ trong Downloads (cuối trang Dọn rác): .exe, .msi, .msix, .appx, .dmg, .pkg, .zip nằm ngay trong Downloads, không sửa trong 30 ngày; .zip không chọn sẵn. Lõi kiểm lại từng tệp trước khi chuyển vào thùng rác.
- Thùng rác của từng ổ: Windows đọc và dọn Recycle Bin từng ổ (SHQueryRecycleBinW, SHEmptyRecycleBinW); Mac đọc ~/.Trash và .Trashes của ổ gắn ngoài. Dọn là xóa hẳn, có hộp thoại xác nhận, ghi Lịch sử.

Bản 1.5.0 thêm lịch dọn tự động và cảnh báo ổ sắp đầy:

- Cài đặt có mục Lịch dọn tự động (mặc định tắt): hằng ngày, hằng tuần hoặc hằng tháng, chọn giờ. Windows: tác vụ Task Scheduler "PCGX Cleaner - Don tu dong" (quyền người dùng thường, LeastPrivilege, chạy bù khi máy bật lại, bỏ lượt mới nếu lượt trước chưa xong, dừng sau một giờ). macOS: LaunchAgent com.thsky.pcgxcleaner.autoclean. Tắt lịch là xóa đúng tác vụ hoặc tệp đó.
- Tác vụ chạy `PCGX Cleaner --auto-clean`: app dọn không giao diện rồi thoát. Lõi chọn luật (có kiểm thử): chỉ nhóm An toàn, bỏ luật Cần kiểm chứng, luật cần quyền quản trị, luật bị tắt dọn; ngưỡng tuổi tệp nâng lên ít nhất 24 giờ. Không dọn cache của phần mềm đang chạy. Bỏ qua khi app đang mở, hoãn khi chạy pin dưới 40%. Chạy thử áp dụng. Ghi Lịch sử (Dọn tự động) và hiện thông báo của hệ điều hành.
- Cảnh báo ổ sắp đầy: ngưỡng chọn trong Cài đặt (mặc định 10 GB); Tổng quan hiện cảnh báo, lượt dọn theo lịch báo bằng thông báo.

Bản 1.4.0 thêm trang Gỡ phần mềm (Windows):

- Danh sách đọc từ các khóa Uninstall trong HKLM, HKCU và nhánh WOW6432Node, ẩn thành phần hệ thống và bản cập nhật con giống Settings > Apps; tìm kiếm, sắp xếp theo tên, dung lượng, ngày cài.
- Gỡ bằng đúng trình gỡ của phần mềm: lệnh gỡ đọc lại từ sổ đăng ký ngay lúc bấm (không nhận từ giao diện), mở bằng ShellExecute để Windows tự hỏi quyền khi cần, không dùng tham số im lặng. Gói MSI mở bằng msiexec /X của Windows.
- Khi mục biến khỏi danh sách, lõi tìm phần còn sót: thư mục cài nếu còn, thư mục mang đúng tên phần mềm (kể cả nằm trong thư mục của hãng) ở AppData\Roaming, AppData\Local, AppData\Local\Programs, ProgramData. Bỏ thư mục chung (Microsoft, Google, Adobe...), thư mục mang tên hoặc chứa thư mục cài của phần mềm khác còn cài. Vùng cấm vẫn thắng: phần còn sót trong Program Files, ProgramData chỉ liệt kê. Khóa sổ đăng ký còn sót chỉ liệt kê.
- Chỉ những đường dẫn app đã tìm thấy mới được chuyển vào thùng rác, kiểm lại vùng cấm từng tệp bên trong ngay trước khi chuyển. Ghi Lịch sử; Chạy thử áp dụng.
- Ứng dụng Microsoft Store: nút mở Settings > Apps.

Bản 1.3.0 thêm:

- Dọn rác phần mềm dựng phim và đồ họa: Media Cache của Premiere Pro, After Effects, Media Encoder; tệp tạm Photoshop; cache Bridge và Camera Raw; cache và bản cũ còn sót của CapCut (luôn giữ bản mới nhất). Mỗi luật chỉ dọn khi phần mềm đó không chạy; tên tiến trình có năm phiên bản trên Mac (như Adobe Photoshop 2025) cũng được nhận ra.
- Vùng cấm mới: dự án và bản nháp CapCut, thư mục tự lưu của Premiere Pro, After Effects, AutoRecover của Photoshop, Smart Previews của Lightroom, tệp .prproj, .aep, .lrcat, .psb.
- macOS: luật Cache người dùng không còn quét cache của Adobe; phần này chuyển sang luật riêng có kiểm phần mềm đang chạy.
- Bản xem trước cạnh dự án (cuối trang Dọn rác): chọn thư mục dự án, app tìm bản xem trước của Premiere Pro và ảnh xem trước của catalog Lightroom để chuyển vào thùng rác.
- Trang Khởi động cùng máy (Windows): mục Run và thư mục Startup bật, tắt được như Task Manager (ghi StartupApproved, không xóa mục); RunOnce, tác vụ khi đăng nhập và dịch vụ tự khởi động chỉ để xem. Có nhãn Nên giữ, Có thể tắt, Cần xem kỹ.
- Trang Tệp cứng đầu: chọn tệp hoặc thư mục, app tìm phần mềm đang mở tệp (Restart Manager trên Windows, lsof trên Mac), mời đóng phần mềm đó, rồi chuyển vào thùng rác; có bỏ chỉ đọc, hẹn xóa khi khởi động lại, và xóa hẳn cho đường dẫn quá 260 ký tự.

Bản 1.2.0 thêm trang Ứng dụng chạy ngầm:

- Liệt kê ứng dụng của tài khoản đang đăng nhập, gộp theo ứng dụng (mọi tiến trình Chrome là một dòng; tiến trình WebView2 tính về ứng dụng đã mở nó), chia ba nhóm: chạy ngầm, đang mở cửa sổ (Mac: có giao diện), được bảo vệ. Hiện số tiến trình, RAM, CPU, thời điểm bắt đầu, đường dẫn tệp chạy bấm được.
- Đóng: Windows gửi lệnh đóng tới cửa sổ như bấm nút X; macOS gửi lệnh thoát chuẩn hoặc tín hiệu dừng. Sau 5 giây app kiểm tra lại; còn chạy thì mới hiện Buộc tắt.
- Buộc tắt có hộp thoại riêng, nói rõ mất dữ liệu chưa lưu và không hoàn tác được. Ứng dụng chạy ngầm trên Windows không có cửa sổ để nhận lệnh đóng nên chỉ có Buộc tắt.
- Danh sách cấm trong lõi (có kiểm thử): mọi thứ trong thư mục Windows, tiến trình lõi của hệ điều hành, phần mềm bảo mật, tiện ích trình điều khiển phần cứng, tiến trình của tài khoản khác, chính PCGX Cleaner. Trước mỗi lần đóng, lõi đọc lại tiến trình và so số hiệu cùng thời điểm khởi động để không đóng nhầm.
- Nhãn Nên giữ cho ứng dụng đồng bộ đám mây và bộ gõ tiếng Việt. Chạy thử áp dụng; lần đóng thật ghi vào Lịch sử.

Bản 1.1.0 (sau lần chạy thử đầu tiên trên máy thật):

- Dọn rác hiện vị trí của từng mục ngay dưới tên: đường dẫn chia thành từng đoạn, bấm đoạn nào thì mở đúng thư mục đó. Bấm tên mục để xem mọi thư mục của mục và bảng tệp lớn nhất, mỗi tệp có nút mở vị trí.
- Chuyển tab không còn làm mất tác vụ: các trang đã mở được giữ lại, quét, phân tích, tìm tệp trùng, dọn và tác vụ hệ thống tiếp tục chạy nền. Thanh bên có chấm xanh ở tab đang chạy, và khi chuyển tab app nhắc tác vụ nào vẫn đang chạy.
- Phân tích ổ đĩa lưu kết quả kèm ngày giờ cho từng ổ. Mở lại app là thấy ngay kết quả lần trước; chỉ phân tích mới khi bấm Phân tích lại. Tệp đã xóa sau lần phân tích được bỏ khỏi danh sách tệp lớn.

Bản 0.6 thêm:

- Cập nhật bộ luật qua mạng: mỗi ngày một lần (tắt được) hoặc bấm "Kiểm tra ngay" trong Cài đặt. App chỉ nhận bộ luật có chữ ký ed25519 khớp khóa gắn trong app, mới hơn bản đang dùng, không có luật nào trỏ vào vùng cấm và không mở khóa các mục chỉ dọn bằng công cụ hệ điều hành. Vùng cấm không bao giờ tải qua mạng. Cách tạo khóa và ký: [docs/cap-nhat-bo-luat.md](docs/cap-nhat-bo-luat.md). Kho chưa có khóa nên tính năng này chưa bật.
- Công cụ ký bộ luật `scripts/rules-sign.mjs` (chỉ cần Node.js) và ví dụ kiểm chữ ký bằng lõi `cargo run -p pcgx-core --example rules_verify`.
- Trang Hướng dẫn trong app.
- Chuẩn bị ký số: quy trình đóng gói tự ký khi chủ kho thêm secret chứng thư Windows hoặc Apple; chưa có thì đóng gói không ký như cũ. Đẩy thẻ dạng v0.6.0 thì có bản nháp phát hành. Chi tiết: [docs/ky-so.md](docs/ky-so.md).

Bản 0.5 thêm cho macOS:

- Trang Tác vụ hệ thống riêng cho Mac. App luôn chạy quyền thường; tác vụ nào cần quyền quản trị thì macOS tự hỏi mật khẩu (osascript "with administrator privileges"), app không thấy và không lưu mật khẩu.
- Kiểm tra quyền Full Disk Access, nút mở đúng mục Full Disk Access trong System Settings, các bước bật quyền. Trang Tổng quan nhắc khi chưa bật.
- Dọn nhật ký hệ thống: xóa tệp nhật ký và báo cáo lỗi trong /Library/Logs cũ hơn 7 ngày (chỉ các đuôi log, ips, crash, diag, gz, spin, hang, panic, txt; không đi theo liên kết, không sang ổ khác).
- Ảnh chụp cục bộ của Time Machine: liệt kê bằng tmutil, chọn từng ảnh chụp để xóa, phải tích xác nhận. Ngày ảnh chụp được kiểm đúng dạng trước khi đưa vào lệnh.
- Bộ luật macOS thêm 7 luật (16 luật): cache của VS Code, Slack, Discord, Claude, Code Cache và GPUCache của Chrome, Edge, Brave, cache npm, Xcode Archives. Các luật cho app Electron và trình duyệt được đánh dấu chưa kiểm trên máy Mac thật.

Chưa kiểm tra trên máy Mac thật. Lần đầu chuyển tệp vào thùng rác, macOS có thể hỏi cho phép PCGX Cleaner điều khiển Finder; cho phép thì dùng được "Put Back".

Bản 0.4 thêm trang Tác vụ hệ thống (chỉ Windows, cần quyền quản trị):

- Nút "Mở lại với quyền quản trị": Windows hỏi xác nhận, app đóng và mở lại với quyền quản trị. App không bao giờ tự nâng quyền.
- Dọn bộ đệm Windows Update: không dọn khi Windows đang cài cập nhật hoặc chờ khởi động lại; dừng dịch vụ Windows Update và BITS, xóa nội dung SoftwareDistribution\Download (không đi theo liên kết, bỏ qua vùng cấm), rồi bật lại đúng các dịch vụ đã chạy trước đó.
- Dọn thành phần cũ của Windows bằng DISM /StartComponentCleanup, có nút Phân tích (DISM /AnalyzeComponentStore) và thanh tiến độ. Không dùng /ResetBase nên vẫn gỡ được bản cập nhật đã cài.
- Gỡ Windows.old bằng Disk Cleanup của Windows (cleanmgr /sagerun, chỉ chọn mục bản Windows trước đó). Phải tích xác nhận trước. App ghi tạm một giá trị StateFlags6573 trong sổ đăng ký cho Disk Cleanup và xóa đi ngay khi xong.
- Cài đặt "Xóa khi khởi động lại": cache An toàn đang bị khóa thì hẹn Windows xóa ở lần khởi động lại tới (chỉ khi app có quyền quản trị).
- Mỗi tác vụ ghi vào Lịch sử. Chế độ Chạy thử cũng áp dụng cho các tác vụ này.

Chưa kiểm tra trên máy thật: cách gọi Disk Cleanup cho Windows.old có thể khác trên các bản Windows 11 mới; nếu máy không có Disk Cleanup, app hướng dẫn gỡ trong Settings.

Từ bản 0.3:

- Bộ duyệt thư mục mới chạy song song, lấy kích thước tệp ngay từ lúc liệt kê thư mục, không mở từng tệp. Trên Linux tốc độ ngang bản cũ; trên Windows kỳ vọng nhanh hơn nhưng chưa đo trên máy thật. Chưa đọc MFT trực tiếp.
- Sơ đồ khối: mỗi ô là một thư mục, ô càng to thư mục càng nặng, bấm vào để đi sâu (4 tầng, 40 thư mục con lớn nhất mỗi tầng), có thanh đường dẫn để quay lại.
- Chuyển tệp của anh vào thùng rác từ danh sách tệp lớn nhất. Tệp vùng cấm không chọn được; lõi kiểm tra lại từng tệp và từ chối tệp nhạy cảm, thư mục hệ thống, thư mục anh đặt giữ. Lịch sử có thêm cột "Vào thùng rác".
- Tìm tệp trùng nội dung: lọc theo kích thước, so nhanh 64 KB đầu và cuối, rồi so toàn bộ bằng mã băm BLAKE3. Mỗi nhóm luôn phải giữ lại ít nhất một bản.

Từ bản 0.2:

- Cache mức An toàn được xóa hẳn (có thể đổi sang cách ly trong Cài đặt). Mục Cần xem và Nguy hiểm luôn được cách ly 7 ngày (đổi được 3 đến 30 ngày), khôi phục về đúng chỗ cũ bằng một nút bấm.
- Lõi không tin danh sách tệp từ giao diện: lúc dọn nó quét lại theo luật, áp lại mọi bộ lọc và kiểm tra lại từng tệp ngay trước khi xóa (còn đó, chưa đổi kích thước hay giờ sửa, không thành liên kết, không thuộc vùng cấm). Tệp đang mở được bỏ qua.
- Hộp thoại xác nhận trước mỗi lần dọn: nhóm Nguy hiểm phải bật chế độ chuyên gia và tích "Tôi hiểu"; phần mềm chủ đang chạy thì nhóm đó bị bỏ qua, trừ khi anh cho dọn phần không bị khóa.
- Lịch sử và hoàn tác: nhật ký từng lần dọn, danh sách tệp đang cách ly, khôi phục hoặc xóa hẳn. Không ghi đè nếu chỗ cũ đã có tệp mới.
- Cài đặt: cách xóa, số ngày giữ cách ly, chế độ Chạy thử, chế độ chuyên gia, thư mục muốn giữ.

Từ bản 0.1:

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

Windows: chạy tệp `PCGX Cleaner_1.6.0_x64-setup.exe`. Bản chưa ký số nên Windows SmartScreen sẽ cảnh báo: bấm "More info" rồi "Run anyway". Muốn đọc đủ các thư mục cần quyền quản trị và dùng trang Tác vụ hệ thống, bấm "Mở lại với quyền quản trị" trong app, hoặc bấm chuột phải vào PCGX Cleaner và chọn "Run as administrator".

macOS: mở tệp `.dmg`, kéo PCGX Cleaner vào Applications. Bản chưa ký số nên lần đầu macOS sẽ chặn: trên macOS 14 trở về trước, bấm chuột phải vào ứng dụng, chọn Open rồi Open; trên macOS 15 trở lên, mở System Settings > Privacy & Security, kéo xuống dưới và bấm "Open Anyway". Nếu macOS báo ứng dụng "bị hỏng", mở Terminal và chạy `xattr -cr "/Applications/PCGX Cleaner.app"` rồi mở lại. Để quét đủ cache của các ứng dụng sandbox, bật Full Disk Access theo hướng dẫn ở trang Tác vụ hệ thống.

## Cấu trúc mã

```
crates/pcgx-core/   Lõi Rust: bộ luật, vùng cấm, quét rác, phân tích ổ đĩa, dọn, cách ly, lịch sử
rules/              Bộ luật JSON cho Windows, macOS và danh sách vùng cấm
src-tauri/          Lớp ứng dụng Tauri 2, các lệnh gọi từ giao diện
src/                Giao diện React + TypeScript
scripts/            Công cụ tạo khóa và ký bộ luật
docs/               Hướng dẫn sử dụng, cập nhật bộ luật, ký số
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
| 1 | Lõi quét, bộ luật Windows, giao diện, bộ cài chạy thử | Xong (0.1) |
| 2 | Xóa an toàn: kiểm tra tệp đang mở, cách ly 7 ngày, lịch sử, hoàn tác, hộp thoại cảnh báo | Xong (0.2) |
| 3 | Phân tích ổ đĩa nâng cao: duyệt song song, sơ đồ khối, chuyển tệp vào thùng rác, tệp trùng (chưa đọc MFT) | Xong (0.3) |
| 4 | Tác vụ cần quyền quản trị: Windows Update, DISM, Windows.old, xóa khi khởi động lại | Xong (0.4) |
| 5 | Hoàn thiện bản macOS: Full Disk Access, nhật ký hệ thống, ảnh chụp Time Machine, thêm luật | Xong (0.5) |
| 6 | Cập nhật bộ luật có chữ ký, chuẩn bị ký số, hướng dẫn sử dụng | Xong (0.6), chờ chứng thư và khóa của chủ kho |

## Giấy phép

MIT.
