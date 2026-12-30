# Hướng dẫn sử dụng PCGX Cleaner

PCGX Cleaner dọn tệp rác, cache do hệ điều hành và phần mềm sinh ra, và cho xem tệp nào đang chiếm chỗ. App chỉ đề xuất xóa những gì nằm trong bộ luật đã biết, và không bao giờ đụng vào vùng cấm.

Bản này dùng cho PCGX Cleaner 1.3 trên Windows 10, 11 và macOS.

## 1. Cài đặt

### Windows

1. Vào tab Actions của kho PCGX-Cleaner-thsky, mở lượt đóng gói mới nhất có dấu tích xanh, tải PCGX-Cleaner-Windows ở mục Artifacts (cần đăng nhập GitHub), giải nén.
2. Chạy tệp `PCGX Cleaner_<phiên bản>_x64-setup.exe`.
3. Bộ cài chưa ký số nên Windows SmartScreen cảnh báo. Bấm "More info" rồi "Run anyway".

### macOS

1. Tải PCGX-Cleaner-macOS ở cùng chỗ, giải nén, mở tệp .dmg, kéo PCGX Cleaner vào Applications.
2. Lần đầu mở, macOS chặn vì app chưa ký số. Trên macOS 15 trở lên: System Settings > Privacy & Security, kéo xuống dưới, bấm "Open Anyway". Bản cũ hơn: bấm chuột phải vào app, chọn Open rồi Open.
3. Nếu macOS báo app "bị hỏng", mở Terminal, chạy `xattr -cr "/Applications/PCGX Cleaner.app"` rồi mở lại.
4. Bật Full Disk Access theo hướng dẫn ở trang Tác vụ hệ thống để app đọc được cache của Mail, Safari và các app sandbox.

## 2. Các màn hình

| Màn hình | Dùng để |
|---|---|
| Tổng quan | Xem dung lượng các ổ, bấm Quét nhanh |
| Dọn rác | Xem rác theo nhóm và mức an toàn, chọn rồi dọn; bản xem trước cạnh dự án, bộ cài cũ, thùng rác |
| Phân tích ổ đĩa | Xem tệp nào chiếm chỗ: thể loại, sơ đồ khối, tệp lớn nhất, tệp trùng |
| Ứng dụng chạy ngầm | Xem ứng dụng đang chạy, đóng hoặc buộc tắt ứng dụng không cần |
| Khởi động cùng máy | Bật, tắt phần mềm tự chạy khi đăng nhập |
| Gỡ phần mềm | Gỡ phần mềm bằng trình gỡ của nó, rồi dọn phần còn sót |
| Tệp cứng đầu | Tìm lý do tệp không xóa được và xóa theo cách an toàn |
| Tác vụ hệ thống | Việc cần quyền quản trị: Windows Update, DISM, Windows.old (Windows); nhật ký hệ thống, Time Machine, Full Disk Access (Mac) |
| Lịch sử và hoàn tác | Xem từng lần dọn, khôi phục tệp đang cách ly |
| Cài đặt | Lịch dọn tự động, cảnh báo ổ sắp đầy, cách xóa, số ngày cách ly, Chạy thử, chế độ chuyên gia, thư mục muốn giữ, bộ luật |
| Hướng dẫn | Tóm tắt cách dùng ngay trong app |

## 3. Dọn lần đầu

1. Vào Cài đặt, bật Chạy thử. Ở chế độ này app chỉ ghi lại những gì nó định làm, không xóa gì.
2. Ở Tổng quan, bấm Quét nhanh. Quét chỉ đọc.
3. Sang Dọn rác. Mỗi nhóm có nhãn mức, dung lượng, số tệp và vị trí trên máy ngay dưới tên. Bấm một đoạn của đường dẫn để mở thư mục đó; bấm tên nhóm để xem mọi thư mục và các tệp lớn nhất. Nhóm An toàn được chọn sẵn.
4. Bấm Dọn, đọc hộp thoại xác nhận, bấm đồng ý.
5. Mở Lịch sử và hoàn tác để xem lần chạy thử. Thấy ổn thì tắt Chạy thử và dọn thật.

## 4. Mức an toàn

| Mức | Là gì | App xử lý thế nào |
|---|---|---|
| An toàn | Cache, tệp tạm phần mềm tự tạo lại | Chọn sẵn. Mặc định xóa hẳn; đổi được sang cách ly |
| Cần xem | Có thể còn cần, ví dụ gói cập nhật, bản đóng gói cũ | Không chọn sẵn. Luôn cách ly |
| Nguy hiểm | Ví dụ bản sao lưu iPhone | Chỉ chọn được ở chế độ chuyên gia, phải tích xác nhận. Luôn cách ly |

Thêm vài quy tắc luôn áp dụng:

- Phần mềm chủ đang chạy (ví dụ Chrome) thì nhóm cache của nó tự hạ xuống Cần xem và không dọn, trừ khi anh cho dọn phần không bị khóa. Tệp đang mở luôn được bỏ qua.
- Lúc dọn, app quét lại và kiểm lại từng tệp ngay trước khi xóa: còn đó, chưa đổi kích thước hay giờ sửa, không phải liên kết, không thuộc vùng cấm.
- App không đi theo symlink hay junction, và không đụng tệp chỉ nằm trên OneDrive để khỏi kích hoạt tải về.

## 5. Vùng cấm

Vùng cấm thắng mọi luật, kể cả bộ luật tải về:

- Thư mục hệ thống (Windows, Program Files; /System, /usr, /Applications trên Mac).
- Tài liệu của anh: Documents, Desktop, Pictures, Videos hoặc Movies, Music, Downloads, OneDrive, iCloud Drive.
- Khóa và ví: tệp .pem, .key, .pfx, khóa SSH, ví tiền mã hóa, tệp .env, mật khẩu và cookie trình duyệt.
- Ổ đĩa ảo: .vhdx, .vmdk, .vdi, .qcow2.
- Tệp tài liệu (Word, Excel, PowerPoint, PDF...) lẫn trong thư mục rác được tách riêng, không tính là rác.
- Thư mục anh thêm ở Cài đặt > Thư mục muốn giữ.

## 6. Cách ly và hoàn tác

- Tệp cách ly nằm trong thư mục dữ liệu của app, giữ 7 ngày (đổi được 3, 14 hoặc 30 ngày), rồi tự xóa hẳn khi mở app.
- Lịch sử và hoàn tác cho khôi phục từng tệp hoặc cả lần dọn về đúng chỗ cũ. Chỗ cũ đã có tệp mới cùng tên thì app không ghi đè.
- Tệp đã xóa hẳn (mức An toàn khi để mặc định) không khôi phục được. Muốn chắc ăn, chọn "Cache An toàn: cách ly trước" trong Cài đặt.

## 7. Phân tích ổ đĩa

- Chọn ổ, bấm Phân tích. Phần này chỉ đọc. Ổ hệ thống có thể mất vài phút.
- Kết quả được lưu kèm ngày giờ. Lần sau mở lại là thấy ngay; bấm Phân tích lại khi muốn số liệu mới.
- Trong lúc phân tích, anh chuyển sang tab khác được. Tác vụ vẫn chạy nền, tab đang chạy có chấm xanh ở thanh bên.
- Thanh màu và bảng thống kê chia theo 9 thể loại tệp.
- Sơ đồ khối: ô càng to, thư mục càng nặng. Bấm ô để đi sâu (tối đa 4 tầng), bấm thanh đường dẫn để quay lại, bấm ô tệp để mở thư mục chứa.
- Tệp lớn nhất: tích chọn rồi chuyển vào thùng rác. Tệp vùng cấm không chọn được. Lấy lại trong Recycle Bin hoặc Trash cho tới khi anh dọn thùng rác. Trên Mac, lần đầu macOS có thể hỏi cho phép điều khiển Finder.
- Tệp trùng: chọn kích thước tối thiểu, bấm Tìm tệp trùng. App so kích thước, rồi 64 KB đầu và cuối, rồi toàn bộ nội dung bằng mã băm BLAKE3. Mỗi nhóm luôn phải giữ lại ít nhất một bản.

## 8. Ứng dụng chạy ngầm

- Ba nhóm: Chạy ngầm (không có cửa sổ, thường ở khay hệ thống hoặc thanh menu), Đang mở cửa sổ (Mac: Có giao diện), Được bảo vệ (chỉ xem).
- Đóng: giống bấm nút thoát của ứng dụng, ứng dụng tự hỏi lưu nếu có việc dở. Sau 5 giây app kiểm tra lại; còn chạy thì hiện nút Buộc tắt.
- Buộc tắt: tắt ngay, mất dữ liệu chưa lưu, không hoàn tác được. Ứng dụng chạy ngầm trên Windows chỉ buộc tắt được vì không có cửa sổ nhận lệnh đóng.
- App không đóng: tiến trình của Windows hoặc macOS, phần mềm bảo mật, tiện ích trình điều khiển phần cứng, tiến trình của tài khoản khác, chính PCGX Cleaner.
- Nhãn Nên giữ: ứng dụng đồng bộ đám mây (OneDrive, Google Drive, Dropbox) và bộ gõ tiếng Việt (UniKey, EVKey). Đóng được nhưng app nhắc hậu quả.
- Ứng dụng có thể tự mở lại ở lần khởi động máy sau nếu nó khởi động cùng máy.

## 9. Khởi động cùng máy

- Mục trong Run và thư mục Startup: bấm Tắt hoặc Bật lại. App ghi trạng thái như Task Manager, không xóa mục, nên bật lại được bất cứ lúc nào. Có hiệu lực từ lần đăng nhập sau.
- Mục áp dụng cho cả máy cần mở app với quyền quản trị.
- Tác vụ khi đăng nhập và dịch vụ tự khởi động chỉ để xem.
- Mục có nhãn Nên giữ (phần mềm bảo mật, trình điều khiển, đồng bộ đám mây, bộ gõ tiếng Việt) sẽ hỏi lại trước khi tắt. Nhãn Cần xem kỹ là phần mềm chạy từ thư mục tạm: anh nên quét bằng Microsoft Defender.
- Mac: LaunchAgent của tài khoản anh (~/Library/LaunchAgents) bật, tắt được, giống lệnh launchctl disable, không xóa tệp. LaunchAgent và LaunchDaemon của cả máy chỉ để xem. Mục trong Login Items do macOS quản lý: bấm Mở Login Items để tắt trong System Settings.

## 10. Gỡ phần mềm

- Windows: danh sách giống Settings > Apps, có tìm kiếm và sắp xếp theo tên, dung lượng, ngày cài. Ẩn thành phần hệ thống và bản cập nhật con.
- Bấm Gỡ rồi Mở trình gỡ: app chạy đúng trình gỡ của phần mềm, Windows có thể hỏi quyền quản trị. Anh làm theo các bước của trình gỡ. App không gỡ ngầm.
- Khi phần mềm biến khỏi danh sách, app tìm phần còn sót: thư mục cài nếu còn, thư mục mang đúng tên phần mềm trong AppData và ProgramData. Thư mục chung của hãng và thư mục phần mềm khác còn dùng được bỏ qua.
- Anh bỏ chọn mục muốn giữ rồi chuyển vào thùng rác. Mục trong vùng cấm (Program Files, ProgramData) chỉ được liệt kê kèm nút Mở thư mục. Khóa sổ đăng ký còn sót chỉ để anh biết.
- Ứng dụng tải từ Microsoft Store: bấm Mở Settings > Apps.
- Mac: danh sách ứng dụng trong /Applications và ~/Applications (không gồm ứng dụng của Apple). Anh thoát ứng dụng trước, bấm Gỡ, app chuyển gói .app vào Thùng rác. Ứng dụng nằm trong thư mục con có trình gỡ riêng (thường là bộ phần mềm lớn) thì app mở trình gỡ đó. Phần còn sót tìm theo mã định danh của ứng dụng trong ~/Library; tệp cài đặt trong ~/Library/Preferences chỉ được liệt kê.

## 11. Tệp cứng đầu

1. Bấm Chọn tệp hoặc Chọn thư mục.
2. App cho biết phần mềm nào đang mở tệp, tệp có chỉ đọc hay đường dẫn quá dài không.
3. Bấm Đóng ứng dụng này cạnh phần mềm đang giữ tệp, chờ vài giây, app kiểm lại.
4. Bấm Chuyển vào thùng rác. Nếu vẫn không được: Hẹn xóa khi khởi động lại (cần quyền quản trị, không qua thùng rác), hoặc Xóa hẳn với đường dẫn quá dài.
5. Vùng cấm vẫn được giữ, kể cả ở trang này.

## 12. Bộ cài cũ và thùng rác

- Cuối trang Dọn rác, bấm Tìm bộ cài cũ: app liệt kê tệp .exe, .msi, .msix, .dmg, .pkg, .zip nằm ngay trong Downloads, không sửa trong 30 ngày. Tệp .zip không chọn sẵn vì có thể là tài liệu nén. Chọn xong, bấm Chuyển vào thùng rác.
- Bấm Xem thùng rác để xem dung lượng thùng rác của từng ổ. Bấm Dọn để xóa hẳn, app hỏi lại trước. Trên Mac, đọc thùng rác cần Full Disk Access.

## 13. Rác của CapCut và Adobe

- Quét nhanh có thêm các nhóm Adobe (Media Cache, tệp tạm Photoshop, Bridge, Camera Raw) và CapCut (cache, bản cũ). Nhóm nào có phần mềm đang chạy thì không dọn; bấm Đóng ở trang Ứng dụng chạy ngầm rồi quét lại.
- Dự án, bản nháp, tệp tự lưu của các phần mềm này luôn được giữ.
- Bản xem trước của Premiere Pro và Lightroom nằm cạnh dự án: cuối trang Dọn rác, bấm Chọn thư mục dự án.
- Trên Mac, CapCut để cache trong thư mục Movies (vùng cấm), nên app không dọn; anh xóa cache trong cài đặt của CapCut.

## 14. Tác vụ hệ thống

### Windows

1. Bấm "Mở lại với quyền quản trị". Windows hỏi xác nhận, app đóng và mở lại.
2. Bộ đệm Windows Update: app kiểm Windows không đang cài cập nhật hay chờ khởi động lại, dừng dịch vụ Windows Update và BITS, xóa gói đã tải, bật lại đúng các dịch vụ đã chạy.
3. Thành phần cũ của Windows: bấm Phân tích để xem DISM đánh giá, rồi "Dọn bằng DISM". Mất vài phút tới hơn mười phút, không tắt máy khi đang chạy. Các bản cập nhật đã cài vẫn gỡ được.
4. Windows.old: tích "Tôi hiểu sẽ không quay về được bản Windows cũ", bấm gỡ. App gọi Disk Cleanup của Windows.
5. Cài đặt > Xóa khi khởi động lại: cache An toàn bị khóa sẽ được Windows xóa ở lần khởi động lại tới (cần quyền quản trị).

### macOS

1. Full Disk Access: bấm "Mở cài đặt", bật công tắc cạnh PCGX Cleaner, mở lại app, bấm "Kiểm tra lại".
2. Nhật ký hệ thống: xóa nhật ký và báo cáo lỗi trong /Library/Logs cũ hơn 7 ngày. macOS hỏi mật khẩu quản trị.
3. Ảnh chụp cục bộ của Time Machine: chọn ảnh chụp, tích xác nhận, bấm xóa. macOS hỏi mật khẩu quản trị. Bản sao lưu trên ổ Time Machine không bị ảnh hưởng.

Mọi tác vụ đều ghi vào Lịch sử, và Chạy thử cũng áp dụng.

## 15. Lịch dọn tự động và cảnh báo ổ sắp đầy

- Vào Cài đặt, mục Lịch dọn tự động, chọn hằng ngày, hằng tuần (chọn thứ) hoặc hằng tháng (ngày 1 đến 28) và giờ, rồi bật Bật lịch dọn. Đổi giờ khi lịch đang bật thì bấm Lưu lịch.
- Windows: app tạo tác vụ "PCGX Cleaner - Don tu dong" trong Task Scheduler, chạy với quyền người dùng thường. macOS: app tạo tệp com.thsky.pcgxcleaner.autoclean.plist trong ~/Library/LaunchAgents. Tắt lịch là xóa đúng tác vụ hoặc tệp đó.
- Mỗi lượt chỉ dọn nhóm An toàn đã kiểm chứng (bỏ nhóm mang nhãn Cần kiểm chứng và nhóm cần quyền quản trị), bỏ tệp sửa trong 24 giờ gần nhất, bỏ cache của phần mềm đang chạy. Bỏ qua khi PCGX Cleaner đang mở, hoãn khi máy chạy pin dưới 40%. Máy tắt đúng giờ hẹn thì Windows chạy bù khi máy bật lại.
- Chạy thử cũng áp dụng cho lịch. Mỗi lượt ghi vào Lịch sử với tên Dọn tự động và hiện một thông báo của hệ điều hành.
- Cảnh báo ổ sắp đầy: chọn ngưỡng (mặc định 10 GB, chọn Tắt để bỏ). Trang Tổng quan báo ổ dưới ngưỡng; lượt dọn theo lịch cũng báo.
- Trước khi gỡ PCGX Cleaner, anh tắt lịch dọn để app xóa tác vụ của nó.

## 16. Bộ luật và cập nhật

- Cài đặt > Bộ luật cho biết đang dùng bản nào và nguồn của nó.
- Bật "Tự kiểm tra bộ luật mới" thì mỗi ngày app kiểm một lần khi mở. Bấm "Kiểm tra ngay" để kiểm liền.
- App chỉ nhận bộ luật có chữ ký đúng, mới hơn bản đang dùng, và không có luật nào trỏ vào vùng cấm. Chi tiết cho người quản lý kho ở docs/cap-nhat-bo-luat.md.
- "Dùng lại bộ luật đi kèm" bỏ bản tải về.

## 17. Khi có lỗi

Ghi lại màn hình nào, bấm nút nào, thông báo gì, chụp màn hình nếu được. Lịch sử và hoàn tác cho biết app đã xóa hay cách ly những gì, và tệp cách ly khôi phục được trong số ngày giữ.

Dữ liệu của app (cài đặt, lịch sử, tệp cách ly, bộ luật tải về) nằm ở:

- Windows: `%LOCALAPPDATA%\com.thsky.pcgxcleaner`
- macOS: `~/Library/Application Support/com.thsky.pcgxcleaner`

Gỡ app không xóa thư mục này; muốn xóa sạch thì xóa thủ công sau khi gỡ.
