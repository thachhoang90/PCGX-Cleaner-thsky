import { SystemInfo } from "../api";

interface Props {
  info: SystemInfo | null;
}

export default function Help({ info }: Props) {
  const mac = info?.os === "macos";
  return (
    <div className="page help">
      <header className="page-head">
        <div>
          <h1>Hướng dẫn</h1>
          <p className="muted">Những điều cần biết để dọn máy mà không ảnh hưởng phần mềm đang dùng.</p>
        </div>
      </header>

      <section className="card">
        <h2>Dọn lần đầu</h2>
        <ol className="steps">
          <li>Vào Cài đặt, bật Chạy thử. Ở chế độ này app chỉ ghi lại những gì nó định xóa, chưa xóa gì.</li>
          <li>Ở Tổng quan, bấm Quét nhanh. App đọc các thư mục rác đã biết theo bộ luật, không đụng vào tệp nào.</li>
          <li>Sang Dọn rác, xem từng nhóm. Nhóm An toàn được chọn sẵn, nhóm Cần xem anh tự chọn.</li>
          <li>Bấm Dọn, đọc hộp thoại xác nhận rồi bấm đồng ý. Với Chạy thử, kết quả ghi trong Lịch sử và hoàn tác.</li>
          <li>Thấy ổn thì tắt Chạy thử và dọn thật.</li>
        </ol>
      </section>

      <section className="card">
        <h2>Ba mức an toàn và vùng cấm</h2>
        <ul className="plain stack-sm">
          <li>An toàn: cache và tệp tạm mà phần mềm tự tạo lại. Mặc định xóa hẳn, đổi được sang cách ly trong Cài đặt.</li>
          <li>Cần xem: thứ có thể còn cần, như gói cập nhật, bản đóng gói cũ. Luôn được cách ly, khôi phục được.</li>
          <li>Nguy hiểm: chỉ chọn được khi bật chế độ chuyên gia và tích xác nhận. Cũng luôn được cách ly.</li>
          <li>
            Vùng cấm luôn thắng mọi luật: thư mục hệ thống, tài liệu của anh, khóa, ví, mật khẩu trình duyệt, ổ đĩa ảo. Tài liệu Word, Excel, PDF lẫn trong
            thư mục rác được tách riêng, không bao giờ tính là rác.
          </li>
          <li>Phần mềm chủ đang chạy thì nhóm đó tự hạ xuống Cần xem, và tệp đang mở được bỏ qua.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Cách ly và hoàn tác</h2>
        <p>
          Tệp cách ly được giữ trong thư mục riêng của app, mặc định 7 ngày, rồi tự xóa hẳn. Trong Lịch sử và hoàn tác, anh khôi phục từng tệp hoặc cả lần dọn
          về đúng chỗ cũ. Nếu chỗ cũ đã có tệp mới cùng tên, app không ghi đè.
        </p>
      </section>

      <section className="card">
        <h2>Phân tích ổ đĩa</h2>
        <ul className="plain stack-sm">
          <li>Chọn ổ rồi bấm Phân tích. Phần này chỉ đọc, không xóa gì.</li>
          <li>Sơ đồ khối: ô càng to, thư mục càng nặng. Bấm vào ô để đi sâu, bấm thanh đường dẫn để quay lại.</li>
          <li>Tệp lớn nhất: tích chọn rồi chuyển vào thùng rác. Lấy lại được trong {mac ? "Trash" : "Recycle Bin"} cho tới khi anh dọn thùng rác.</li>
          <li>Tệp trùng: app so nội dung từng byte qua mã băm. Mỗi nhóm luôn phải giữ lại ít nhất một bản.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Ứng dụng chạy ngầm</h2>
        <ul className="plain stack-sm">
          <li>Đóng giống bấm nút thoát của ứng dụng: ứng dụng tự hỏi lưu nếu có việc dở. Sau 5 giây app kiểm tra lại.</li>
          <li>Buộc tắt chỉ dùng khi ứng dụng không đóng được: tắt ngay, mất dữ liệu chưa lưu, không hoàn tác được.</li>
          <li>Tiến trình của hệ điều hành, phần mềm bảo mật và trình điều khiển phần cứng được khóa, không đóng được ở đây.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Khởi động cùng máy, tệp cứng đầu, rác CapCut và Adobe</h2>
        <ul className="plain stack-sm">
          <li>Khởi động cùng máy: Windows tắt giống Task Manager, Mac tắt LaunchAgent của tài khoản anh. Mục vẫn còn và bật lại được. Có hiệu lực từ lần đăng nhập sau.</li>
          <li>Tệp cứng đầu: chọn tệp, app cho biết phần mềm nào đang giữ, đóng phần mềm đó rồi chuyển tệp vào thùng rác.</li>
          <li>Rác CapCut và Adobe chỉ dọn khi phần mềm đó đã đóng. Dự án và tệp tự lưu luôn được giữ. Bản xem trước cạnh dự án: cuối trang Dọn rác.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Gỡ phần mềm</h2>
        <ul className="plain stack-sm">
          <li>Windows: app mở trình gỡ của chính phần mềm, anh làm theo các bước của nó. App không gỡ ngầm. Mac: app chuyển gói ứng dụng vào Thùng rác, hoặc mở trình gỡ riêng nếu có.</li>
          <li>Gỡ xong, app liệt kê thư mục còn sót mang đúng tên phần mềm. Anh bỏ chọn mục muốn giữ, phần còn lại vào thùng rác.</li>
          <li>Phần còn sót trong Program Files, ProgramData, ~/Library/Preferences và khóa sổ đăng ký chỉ được liệt kê, app không xóa.</li>
          <li>Cuối trang Dọn rác còn có Bộ cài cũ trong Downloads và Thùng rác của từng ổ.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Lịch dọn tự động</h2>
        <ul className="plain stack-sm">
          <li>Bật trong Cài đặt. Lịch chỉ dọn nhóm An toàn đã kiểm chứng, bỏ tệp mới hơn 24 giờ và cache của phần mềm đang chạy.</li>
          <li>Lượt dọn bỏ qua khi PCGX Cleaner đang mở và hoãn khi pin dưới 40%. Mỗi lượt ghi vào Lịch sử.</li>
          <li>Trang Tổng quan báo khi ổ còn ít chỗ hơn ngưỡng anh chọn. Trước khi gỡ PCGX Cleaner, anh tắt lịch dọn.</li>
        </ul>
      </section>

      <section className="card">
        <h2>Tác vụ hệ thống</h2>
        {mac ? (
          <ul className="plain stack-sm">
            <li>Bật Full Disk Access để app đọc đủ cache của Mail, Safari và các app sandbox. Trang Tác vụ hệ thống có nút mở đúng chỗ.</li>
            <li>Dọn nhật ký hệ thống và xóa ảnh chụp cục bộ của Time Machine: macOS sẽ hỏi mật khẩu quản trị cho từng lần.</li>
          </ul>
        ) : (
          <ul className="plain stack-sm">
            <li>Bấm "Mở lại với quyền quản trị" trước. Windows sẽ hỏi xác nhận, app đóng và mở lại.</li>
            <li>Bộ đệm Windows Update: app tự dừng và bật lại dịch vụ. Không dọn khi Windows đang cập nhật.</li>
            <li>DISM: dọn thành phần cũ đúng cách, mất vài phút, không tắt máy khi đang chạy.</li>
            <li>Windows.old: gỡ xong sẽ không quay về được bản Windows cũ, nên app bắt tích xác nhận.</li>
          </ul>
        )}
      </section>

      <section className="card">
        <h2>Bộ luật và cập nhật</h2>
        <p>
          Bộ luật là danh sách thư mục rác app biết. Khi bật tự kiểm tra trong Cài đặt, mỗi ngày app hỏi kho một lần và chỉ nhận bộ luật mới có chữ ký đúng.
          Bộ luật tải về không thể mở vùng cấm hay mở khóa các mục chỉ dọn bằng công cụ của hệ điều hành.
        </p>
      </section>

      <section className="card">
        <h2>Khi có lỗi</h2>
        <p>
          Anh ghi lại màn hình nào, bấm nút nào, thông báo gì, và chụp màn hình nếu được. Lịch sử và hoàn tác cho biết app đã xóa hay cách ly những gì. Bản
          hướng dẫn đầy đủ nằm ở docs/huong-dan-su-dung.md trong kho mã.
        </p>
      </section>
    </div>
  );
}
