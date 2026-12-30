import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, Diagnosis, Holder, RemoveMethod, Settings, SystemInfo } from "../api";
import { bytes, num } from "../format";
import PathCrumbs from "../components/PathCrumbs";

interface Props {
  info: SystemInfo | null;
  settings: Settings | null;
}

const METHOD_TEXT: Record<RemoveMethod, { title: string; steps: string[]; danger?: boolean }> = {
  trash: {
    title: "Chuyển vào thùng rác?",
    steps: ["Tệp hoặc thư mục được chuyển vào thùng rác, lấy lại được cho tới khi anh dọn thùng rác."],
  },
  readonly_trash: {
    title: "Bỏ chỉ đọc rồi chuyển vào thùng rác?",
    steps: ["Bỏ thuộc tính chỉ đọc của tệp (và các tệp bên trong nếu là thư mục).", "Rồi chuyển vào thùng rác, lấy lại được cho tới khi anh dọn thùng rác."],
  },
  reboot: {
    title: "Hẹn xóa khi khởi động lại?",
    steps: [
      "Windows sẽ xóa hẳn tệp ở lần khởi động lại tới, trước khi phần mềm nào kịp mở nó.",
      "Cách này không qua thùng rác, nên không lấy lại được sau khi máy khởi động lại.",
      "Cần quyền quản trị.",
    ],
    danger: true,
  },
  long_delete: {
    title: "Xóa hẳn tệp có đường dẫn quá dài?",
    steps: [
      "Thùng rác của Windows không nhận đường dẫn dài hơn 260 ký tự, nên app xóa hẳn bằng đường dẫn đầy đủ.",
      "Không lấy lại được sau khi xóa.",
    ],
    danger: true,
  },
};

export default function Stubborn({ info, settings }: Props) {
  const isWin = info?.os === "windows";
  const [items, setItems] = useState<Diagnosis[]>([]);
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [messages, setMessages] = useState<Record<string, string>>({});
  const [failed, setFailed] = useState<Record<string, boolean>>({});
  const [confirm, setConfirm] = useState<{ path: string; method: RemoveMethod } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const check = async (paths: string[]) => {
    if (!paths.length) return;
    setChecking(true);
    setError(null);
    try {
      const res = await api.stubbornCheck(paths);
      setItems((old) => {
        const map = new Map(old.map((d) => [d.path, d]));
        res.forEach((d) => map.set(d.path, d));
        return [...map.values()];
      });
    } catch (e) {
      setError(String(e));
    } finally {
      setChecking(false);
    }
  };

  const pick = async (directory: boolean) => {
    const r = await open({ multiple: !directory, directory });
    if (!r) return;
    check(Array.isArray(r) ? r : [r]);
  };

  const remove = async (path: string, method: RemoveMethod) => {
    setConfirm(null);
    setBusy(path);
    try {
      const msg = await api.stubbornRemove(path, method);
      setMessages((m) => ({ ...m, [path]: msg }));
      if (!settings?.dry_run) setItems((all) => all.map((d) => (d.path === path && method !== "reboot" ? { ...d, exists: false } : d)));
    } catch (e) {
      setMessages((m) => ({ ...m, [path]: String(e) }));
      setFailed((f) => ({ ...f, [path]: true }));
    } finally {
      setBusy(null);
    }
  };

  const closeHolder = async (d: Diagnosis, h: Holder) => {
    setBusy(d.path);
    try {
      const app = await api.appOfPid(h.pid);
      if (!app) {
        setMessages((m) => ({ ...m, [d.path]: `${h.name} đã tắt. Anh bấm Kiểm tra lại.` }));
        return;
      }
      if (app.protection) {
        setMessages((m) => ({ ...m, [d.path]: `${app.name} được bảo vệ (${app.protection_label}), không đóng từ đây.` }));
        return;
      }
      const r = await api.closeApp(app);
      setMessages((m) => ({ ...m, [d.path]: r.status === "no_window" ? `${r.message} Trang Ứng dụng chạy ngầm có nút Buộc tắt.` : r.message }));
      await new Promise((ok) => setTimeout(ok, 5000));
      await check([d.path]);
    } catch (e) {
      setMessages((m) => ({ ...m, [d.path]: String(e) }));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Tệp cứng đầu</h1>
          <p className="muted">
            Chọn tệp hoặc thư mục không xóa được. App tìm lý do (đang bị phần mềm khác mở, chỉ đọc, đường dẫn quá dài) và đề xuất cách xóa an toàn nhất trước. Vùng cấm luôn được giữ.
          </p>
        </div>
        <div className="row-gap">
          <button type="button" className="btn" onClick={() => pick(false)} disabled={checking}>
            Chọn tệp
          </button>
          <button type="button" className="btn" onClick={() => pick(true)} disabled={checking}>
            Chọn thư mục
          </button>
        </div>
      </header>

      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: app chỉ báo lẽ ra sẽ làm gì, không xóa gì.</span>
        </section>
      )}
      {error && (
        <section className="alert alert-danger" role="alert">
          <span>{error}</span>
        </section>
      )}
      {checking && <p className="progress-label">Đang kiểm tra...</p>}
      {!items.length && !checking && <p className="muted">Chưa chọn tệp nào.</p>}

      {items.map((d) => {
        const msg = messages[d.path];
        const canAct = d.exists && !d.protected;
        return (
          <section key={d.path} className="card">
            <div className="row-between">
              <strong>{d.path.split(/[\\/]/).pop()}</strong>
              <span className="muted small">
                {d.is_dir ? `Thư mục, ${num(d.file_count)} tệp` : "Tệp"} · {bytes(d.size)}
              </span>
            </div>
            <PathCrumbs path={d.path} compact />
            {!d.exists && <p className="muted small">Không còn ở vị trí này.</p>}
            {d.protected && <p className="small warn-text">Không xóa được vì thuộc vùng cấm: {d.protected}.</p>}
            {d.exists && !d.protected && (
              <ul className="plain small">
                {d.holders.length === 0 && <li>Không thấy phần mềm nào đang mở tệp này.</li>}
                {d.holders.map((h) => (
                  <li key={h.pid}>
                    Đang bị giữ bởi <strong>{h.name || `tiến trình ${h.pid}`}</strong>
                    {h.kind === "service" ? (
                      <span className="muted"> (dịch vụ, không đóng từ đây)</span>
                    ) : (
                      <button type="button" className="link-btn small" disabled={busy !== null} onClick={() => closeHolder(d, h)}>
                        Đóng ứng dụng này
                      </button>
                    )}
                  </li>
                ))}
                {d.read_only && <li>Có tệp ở chế độ chỉ đọc.</li>}
                {d.long_path && <li>Đường dẫn dài hơn 260 ký tự.</li>}
                {d.notes.map((n) => (
                  <li key={n} className="muted">
                    {n}
                  </li>
                ))}
              </ul>
            )}
            {msg && <p className="small">{msg}</p>}
            {canAct && (
              <div className="row-gap">
                <button type="button" className="btn btn-sm btn-primary" disabled={busy !== null} onClick={() => setConfirm({ path: d.path, method: "trash" })}>
                  Chuyển vào thùng rác
                </button>
                {d.read_only && (
                  <button type="button" className="btn btn-sm" disabled={busy !== null} onClick={() => setConfirm({ path: d.path, method: "readonly_trash" })}>
                    Bỏ chỉ đọc rồi chuyển
                  </button>
                )}
                {isWin && (d.holders.length > 0 || failed[d.path]) && (
                  <button type="button" className="btn btn-sm" disabled={busy !== null} onClick={() => setConfirm({ path: d.path, method: "reboot" })}>
                    Hẹn xóa khi khởi động lại
                  </button>
                )}
                {isWin && d.long_path && (
                  <button type="button" className="btn btn-sm btn-danger" disabled={busy !== null} onClick={() => setConfirm({ path: d.path, method: "long_delete" })}>
                    Xóa hẳn
                  </button>
                )}
                <button type="button" className="link-btn small" disabled={busy !== null} onClick={() => check([d.path])}>
                  Kiểm tra lại
                </button>
              </div>
            )}
          </section>
        );
      })}

      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="stubborn-confirm">
            <h2 id="stubborn-confirm">{METHOD_TEXT[confirm.method].title}</h2>
            <p className="small muted">{confirm.path}</p>
            <ol className="steps">
              {METHOD_TEXT[confirm.method].steps.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không xóa gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className={`btn ${METHOD_TEXT[confirm.method].danger ? "btn-danger" : "btn-primary"}`} onClick={() => remove(confirm.path, confirm.method)}>
                Đồng ý
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
