import { useState } from "react";
import { api, OldInstaller, Settings } from "../api";
import { bytes, date, num } from "../format";

/** Bộ cài cũ trong Downloads: liệt kê khi anh bấm, chọn rồi chuyển vào thùng rác. */
export default function OldInstallers({ settings }: { settings: Settings | null }) {
  const [found, setFound] = useState<OldInstaller[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);

  const look = async () => {
    setBusy(true);
    setMsg(null);
    try {
      const f = await api.oldInstallers();
      setFound(f);
      setPicked(new Set(f.filter((x) => !x.archive).map((x) => x.path)));
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };

  const run = async () => {
    setConfirm(false);
    setBusy(true);
    try {
      const rep = await api.trashInstallers([...picked]);
      setMsg(
        `${settings?.dry_run ? "Chạy thử: lẽ ra đã chuyển" : "Đã chuyển"} ${num(rep.trashed)} tệp (${bytes(rep.trashed_size)}) vào thùng rác.` +
          (rep.refused.length ? ` Bỏ qua ${rep.refused.length}: ${rep.refused.map((x) => x.reason).join("; ")}` : ""),
      );
      if (!settings?.dry_run) setFound((f) => (f ? f.filter((x) => !picked.has(x.path)) : f));
      setPicked(new Set());
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  };

  const total = (found ?? []).filter((f) => picked.has(f.path)).reduce((s, f) => s + f.size, 0);

  return (
    <section className="card">
      <div className="row-between">
        <div>
          <h2>Bộ cài cũ trong Downloads</h2>
          <p className="muted small">
            Tệp .exe, .msi, .msix, .dmg, .pkg, .zip nằm ngay trong Downloads, không sửa trong 30 ngày. Phần mềm đã cài không cần bộ cài để chạy. Tệp .zip có thể là tài liệu nén nên không chọn sẵn.
          </p>
        </div>
        <button type="button" className="btn" onClick={look} disabled={busy}>
          {busy && !found ? "Đang tìm..." : found ? "Tìm lại" : "Tìm bộ cài cũ"}
        </button>
      </div>
      {found && found.length === 0 && <p className="muted small">Không có bộ cài nào cũ hơn 30 ngày trong Downloads.</p>}
      {found && found.length > 0 && (
        <>
          <ul className="plain">
            {found.map((f) => (
              <li key={f.path} className="keep-row">
                <label className="check">
                  <input
                    type="checkbox"
                    checked={picked.has(f.path)}
                    onChange={() =>
                      setPicked((s) => {
                        const n = new Set(s);
                        if (n.has(f.path)) n.delete(f.path);
                        else n.add(f.path);
                        return n;
                      })
                    }
                  />
                  <span>
                    {f.name} · {bytes(f.size)} · sửa lần cuối {date(f.modified)}
                  </span>
                </label>
              </li>
            ))}
          </ul>
          <button type="button" className="btn btn-primary" disabled={busy || picked.size === 0} onClick={() => setConfirm(true)}>
            Chuyển {picked.size ? `${picked.size} tệp (${bytes(total)})` : ""} vào thùng rác
          </button>
        </>
      )}
      {msg && <p className="small">{msg}</p>}
      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="oi-title">
            <h2 id="oi-title">Chuyển {picked.size} bộ cài vào thùng rác?</h2>
            <ol className="steps">
              <li>Tổng {bytes(total)}. Lấy lại được trong thùng rác cho tới khi anh dọn thùng rác.</li>
              <li>Cần cài lại phần mềm thì anh tải bộ cài mới từ trang của nhà phát hành.</li>
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không chuyển gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(false)}>
                Hủy
              </button>
              <button type="button" className="btn btn-primary" onClick={run}>
                Chuyển vào thùng rác
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
