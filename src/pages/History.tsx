export default function History() {
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Lịch sử và hoàn tác</h1>
          <p className="muted">Các lần dọn, mục đang cách ly và nút khôi phục.</p>
        </div>
      </header>
      <section className="card">
        <p>Bản 0.1 chỉ quét, chưa xóa gì nên chưa có lịch sử.</p>
        <p className="muted">
          Ở giai đoạn 2, mỗi lần dọn sẽ ghi nhật ký đủ đường dẫn từng tệp. Mục Cần xem và Nguy hiểm được cách ly 7 ngày trên cùng ổ đĩa, khôi phục
          về đúng chỗ cũ bằng một nút bấm. Cache An toàn được xóa hẳn theo lựa chọn của anh.
        </p>
      </section>
    </div>
  );
}
