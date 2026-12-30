import { useState } from "react";
import { api, RecycleBin, Settings } from "../api";
import { bytes, num } from "../format";

/** Thùng rác của từng ổ: xem dung lượng, dọn có xác nhận. */
export default function RecycleBins({ settings }: { settings: Settings | null }) {
  const [bins, setBins] = useState<RecycleBin[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<RecycleBin | null>(null);

  const look = async () => {
    setBusy(true);
    setMsg(null);
    try {
      setBins(await api.recycleBins());
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };

  const empty = async (b: RecycleBin) => {
    setConfirm(null);
    setBusy(true);
    try {
      setMsg(await api.emptyBin(b.root));
      if (!settings?.dry_run) setBins(await api.recycleBins());
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="card">
      <div className="row-between">
        <div>
          <h2>Thùng rác của từng ổ</h2>
          <p className="muted small">Tệp đã chuyển vào thùng rác vẫn chiếm chỗ trên ổ cho tới khi dọn thùng rác. Dọn thùng rác là xóa hẳn, không lấy lại được.</p>
        </div>
        <button type="button" className="btn" onClick={look} disabled={busy}>
          {busy && !bins ? "Đang đọc..." : bins ? "Đọc lại" : "Xem thùng rác"}
        </button>
      </div>
      {bins && bins.length === 0 && <p className="muted small">Không thấy thùng rác nào.</p>}
      {bins && bins.length > 0 && (
        <ul className="plain">
          {bins.map((b) => (
            <li key={b.root} className="keep-row row-between">
              <span>
                {b.label}: {b.readable ? `${num(b.items)} mục, ${bytes(b.size)}` : "chưa đọc được (trên Mac cần Full Disk Access)"}
              </span>
              <button type="button" className="btn btn-sm" disabled={busy || !b.readable || b.items === 0} onClick={() => setConfirm(b)}>
                Dọn
              </button>
            </li>
          ))}
        </ul>
      )}
      {msg && <p className="small">{msg}</p>}
      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="rb-title">
            <h2 id="rb-title">Dọn {confirm.label}?</h2>
            <ol className="steps">
              <li>
                Xóa hẳn {num(confirm.items)} mục ({bytes(confirm.size)}). Không lấy lại được, kể cả tệp PCGX Cleaner đã chuyển vào thùng rác trước đó.
              </li>
              <li>Anh nên mở thùng rác xem lại một lượt trước khi dọn.</li>
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không xóa gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className="btn btn-danger" onClick={() => empty(confirm)}>
                Xóa hẳn
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
