import { useEffect, useState } from "react";
import { api, QuarantineItem, SessionSummary } from "../api";
import { bytes, date, dateTime, num } from "../format";

export default function History({ active }: { active: boolean }) {
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [items, setItems] = useState<QuarantineItem[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () => {
    api.history().then(setSessions).catch((e) => setMessage(String(e)));
    api.quarantine().then(setItems).catch(() => {});
  };
  // Trang được giữ khi chuyển tab, nên nạp lại mỗi lần anh mở lại để thấy lần dọn mới nhất.
  useEffect(() => {
    if (active) load();
  }, [active]);

  const restore = async (sessionId: string, indexes: number[]) => {
    setBusy(true);
    try {
      const r = await api.restore(sessionId, indexes);
      const parts = [`Đã khôi phục ${num(r.restored)} tệp, ${bytes(r.restored_size)}.`];
      if (r.conflicts.length) parts.push(`${num(r.conflicts.length)} tệp không khôi phục vì chỗ cũ đã có tệp mới cùng tên.`);
      if (r.failed.length) parts.push(`${num(r.failed.length)} tệp không khôi phục được.`);
      setMessage(parts.join(" "));
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
      load();
    }
  };

  const purge = async (sessionId: string, indexes: number[]) => {
    setBusy(true);
    try {
      const freed = await api.purge(sessionId, indexes);
      setMessage(`Đã xóa hẳn ${bytes(freed)} khỏi vùng cách ly.`);
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
      load();
    }
  };

  const inQuarantine = items.reduce((a, i) => a + i.size, 0);
  const real = sessions.filter((s) => !s.dry_run);
  const monthStart = new Date();
  monthStart.setDate(1);
  monthStart.setHours(0, 0, 0, 0);
  const thisMonth = real
    .filter((s) => s.started_at * 1000 >= monthStart.getTime())
    .reduce((a, s) => a + s.deleted_size + s.quarantined_size + s.trashed_size, 0);

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Lịch sử và hoàn tác</h1>
          <p className="muted">Tệp cách ly nằm trong thư mục dữ liệu của app, khôi phục về đúng chỗ cũ bằng một nút bấm.</p>
        </div>
        <div className="row-gap stat-pair">
          <div>
            <span className="muted small">Đang cách ly</span>
            <strong>{bytes(inQuarantine)}</strong>
          </div>
          <div>
            <span className="muted small">Đã dọn trong tháng này</span>
            <strong>{bytes(thisMonth)}</strong>
          </div>
        </div>
      </header>
      {message && <section className="card notice">{message}</section>}

      <section className="card table-card">
        <div className="table-head">
          <h2>Đang cách ly, có thể khôi phục</h2>
          <span className="muted">Tự xóa hẳn khi hết số ngày giữ trong Cài đặt</span>
        </div>
        {items.length === 0 ? (
          <p className="muted pad">Không có tệp nào đang cách ly.</p>
        ) : (
          <div className="table-scroll">
            <table className="t" style={{ minWidth: 820 }}>
              <thead>
                <tr>
                  <th scope="col" style={{ width: "52%" }}>Tệp</th>
                  <th scope="col" style={{ width: "12%" }} className="right">Dung lượng</th>
                  <th scope="col" style={{ width: "14%" }}>Tự xóa hẳn ngày</th>
                  <th scope="col" style={{ width: "22%" }}>Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {items.slice(0, 500).map((i) => (
                  <tr key={`${i.session_id}-${i.index}`}>
                    <th scope="row" className="row-head break small">{i.path}</th>
                    <td className="right strong">{bytes(i.size)}</td>
                    <td className="muted">{date(i.expires_at)}</td>
                    <td>
                      <div className="row-gap">
                        <button type="button" className="btn btn-sm btn-primary" disabled={busy} onClick={() => restore(i.session_id, [i.index])}>
                          Khôi phục
                        </button>
                        <button type="button" className="btn btn-sm" disabled={busy} onClick={() => purge(i.session_id, [i.index])}>
                          Xóa hẳn ngay
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
            {items.length > 500 && <p className="muted small pad">Đang hiện 500 tệp đầu. Dùng nút Khôi phục cả lần dọn ở bảng dưới cho phần còn lại.</p>}
          </div>
        )}
      </section>

      <section className="card table-card">
        <div className="table-head">
          <h2>Các lần dọn</h2>
        </div>
        {sessions.length === 0 ? (
          <p className="muted pad">Chưa có lần dọn nào.</p>
        ) : (
          <div className="table-scroll">
            <table className="t" style={{ minWidth: 820 }}>
              <thead>
                <tr>
                  <th scope="col" style={{ width: "20%" }}>Thời điểm</th>
                  <th scope="col" style={{ width: "14%" }} className="right">Xóa hẳn</th>
                  <th scope="col" style={{ width: "14%" }} className="right">Cách ly</th>
                  <th scope="col" style={{ width: "14%" }} className="right">Còn cách ly</th>
                  <th scope="col" style={{ width: "12%" }} className="right">Vào thùng rác</th>
                  <th scope="col" style={{ width: "10%" }} className="right">Bỏ qua</th>
                  <th scope="col" style={{ width: "16%" }}>Thao tác</th>
                </tr>
              </thead>
              <tbody>
                {sessions.map((s) => (
                  <tr key={s.id}>
                    <th scope="row" className="row-head nowrap">
                      {dateTime(s.started_at)}
                      {s.dry_run && <span className="tag">Chạy thử</span>}
                      {s.task && <div className="small">{s.task}</div>}
                      {s.task && s.note && <div className="muted small wrap">{s.note}</div>}
                      {s.reboot_count > 0 && <div className="muted small">Hẹn xóa khi khởi động lại {num(s.reboot_count)} tệp</div>}
                    </th>
                    {s.task && !s.deleted_size && !s.quarantined_size && !s.trashed_size && !s.skipped_count && !s.reboot_count ? (
                      <td colSpan={5} className="muted small">
                        Không xóa tệp nào
                      </td>
                    ) : (
                      <>
                        <td className="right">{bytes(s.deleted_size)}</td>
                        <td className="right">{bytes(s.quarantined_size)}</td>
                        <td className="right strong">{bytes(s.in_quarantine_size)}</td>
                        <td className="right">{bytes(s.trashed_size)}</td>
                        <td className="right">{num(s.skipped_count)} tệp</td>
                      </>
                    )}
                    <td>
                      {s.in_quarantine_count > 0 && (
                        <button type="button" className="btn btn-sm" disabled={busy} onClick={() => restore(s.id, [])}>
                          Khôi phục cả lần này
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <p className="muted small">Cache đã xóa hẳn không khôi phục được, nhưng phần mềm sẽ tự tạo lại khi cần.</p>
    </div>
  );
}
