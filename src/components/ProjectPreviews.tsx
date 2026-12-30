import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, PreviewDir, Settings } from "../api";
import { bytes, num } from "../format";
import PathCrumbs from "./PathCrumbs";

const KIND: Record<PreviewDir["kind"], string> = {
  premiere_video: "Premiere Pro: bản xem trước video",
  premiere_audio: "Premiere Pro: bản xem trước âm thanh",
  lightroom: "Lightroom Classic: ảnh xem trước của catalog",
};

/** Tìm và dọn bản xem trước nằm cạnh dự án, trong thư mục anh tự chọn. */
export default function ProjectPreviews({ settings }: { settings: Settings | null }) {
  const [dir, setDir] = useState<string | null>(null);
  const [found, setFound] = useState<PreviewDir[] | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [confirm, setConfirm] = useState(false);

  const choose = async () => {
    const r = await open({ directory: true });
    if (!r || Array.isArray(r)) return;
    setDir(r);
    setBusy(true);
    setMsg(null);
    try {
      const f = await api.findPreviews(r);
      setFound(f);
      setPicked(new Set());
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
      const rep = await api.trashPreviews([...picked]);
      setMsg(
        `${settings?.dry_run ? "Chạy thử: lẽ ra đã chuyển" : "Đã chuyển"} ${num(rep.trashed)} thư mục (${bytes(rep.trashed_size)}) vào thùng rác.` +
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
          <h2>Bản xem trước cạnh dự án</h2>
          <p className="muted small">
            Premiere Pro lưu bản xem trước cạnh tệp dự án, Lightroom Classic lưu ảnh xem trước cạnh catalog. Quét nhanh không đi vào thư mục làm việc của anh, nên anh chọn thư mục dự án ở đây. Phần mềm tự tạo lại bản xem trước khi cần. Tệp tự lưu, tệp dự án và Smart Previews luôn được giữ.
          </p>
        </div>
        <button type="button" className="btn" onClick={choose} disabled={busy}>
          {busy && !found ? "Đang tìm..." : "Chọn thư mục dự án"}
        </button>
      </div>
      {dir && <PathCrumbs path={dir} compact />}
      {found && found.length === 0 && <p className="muted small">Không thấy thư mục bản xem trước nào trong thư mục này.</p>}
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
                    {KIND[f.kind]} · {bytes(f.size)}, {num(f.files)} tệp
                    <PathCrumbs path={f.path} compact />
                  </span>
                </label>
              </li>
            ))}
          </ul>
          <div className="row-gap">
            <button type="button" className="btn btn-primary" disabled={busy || picked.size === 0} onClick={() => setConfirm(true)}>
              Chuyển {picked.size ? `${picked.size} thư mục (${bytes(total)})` : ""} vào thùng rác
            </button>
          </div>
        </>
      )}
      {msg && <p className="small">{msg}</p>}
      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="pv-title">
            <h2 id="pv-title">Chuyển {picked.size} thư mục bản xem trước vào thùng rác?</h2>
            <ol className="steps">
              <li>Tổng {bytes(total)}. Lấy lại được trong thùng rác cho tới khi anh dọn thùng rác.</li>
              <li>Lần mở dự án sau, Premiere Pro hay Lightroom sẽ dựng lại bản xem trước, có thể lâu với dự án lớn.</li>
              <li>Nên đóng Premiere Pro và Lightroom trước khi dọn.</li>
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
