import { useCallback, useEffect, useState } from "react";
import { api, Settings, SysReport, SysStatus, SysTaskId } from "../api";
import { bytes, num } from "../format";
import { useJobReporter } from "../jobs";

interface Props {
  settings: Settings | null;
}

/** 2026-12-28-101500 thành 28/12/2026 10:15:00 */
function tmLabel(d: string) {
  const [y, m, day, t] = d.split("-");
  return `${day}/${m}/${y} ${t.slice(0, 2)}:${t.slice(2, 4)}:${t.slice(4, 6)}`;
}

const CONFIRM: Partial<Record<SysTaskId, { title: string; steps: string[] }>> = {
  mac_logs: {
    title: "Dọn nhật ký hệ thống?",
    steps: [
      "Xóa tệp nhật ký và báo cáo lỗi trong /Library/Logs cũ hơn 7 ngày.",
      "Nhật ký mới hơn 7 ngày được giữ lại để còn tra lỗi gần đây.",
      "macOS sẽ hỏi mật khẩu quản trị. App không thấy và không lưu mật khẩu.",
    ],
  },
  tm_snapshots: {
    title: "Xóa ảnh chụp cục bộ của Time Machine?",
    steps: [
      "Gọi lệnh tmutil của macOS để xóa các ảnh chụp anh đã chọn.",
      "Sau khi xóa, không khôi phục được tệp về đúng các mốc đó khi chưa cắm ổ sao lưu. Bản sao lưu trên ổ Time Machine không bị ảnh hưởng.",
      "macOS sẽ hỏi mật khẩu quản trị.",
    ],
  },
};

export default function MacSystemTasks({ settings }: Props) {
  const [status, setStatus] = useState<SysStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [running, setRunning] = useState<SysTaskId | null>(null);
  const reportJob = useJobReporter();
  const [results, setResults] = useState<Partial<Record<SysTaskId, SysReport>>>({});
  const [confirm, setConfirm] = useState<SysTaskId | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [tmAck, setTmAck] = useState(false);

  const refresh = useCallback(() => {
    setLoading(true);
    api
      .sysStatus()
      .then((s) => {
        setStatus(s);
        setPicked((p) => new Set([...p].filter((d) => s.tm_snapshots.includes(d))));
      })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  const run = async (task: SysTaskId) => {
    setConfirm(null);
    setRunning(task);
    reportJob("system", { label: "Tác vụ hệ thống", page: "system" });
    setError(null);
    try {
      const r = await api.runSysTask(task, task === "tm_snapshots" ? tmAck : false, task === "tm_snapshots" ? [...picked] : undefined);
      setResults((x) => ({ ...x, [task]: r }));
      if (task === "tm_snapshots") setTmAck(false);
      refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(null);
      reportJob("system", null);
    }
  };

  const result = (task: SysTaskId) => {
    const r = results[task];
    if (!r) return null;
    return (
      <div className={`alert ${r.ok ? "alert-ok" : "alert-warn"}`} role="status">
        <span>
          {r.message}
          {r.ok && r.freed > 0 && ` ${r.dry_run ? "Ước tính lấy lại" : "Lấy lại"} ${bytes(r.freed)}.`}
        </span>
        {r.details.map((d) => (
          <span key={d} className="muted small">
            {d}
          </span>
        ))}
      </div>
    );
  };

  const fda = status?.full_disk_access;
  const snaps = status?.tm_snapshots ?? [];
  const toggle = (d: string) => {
    const n = new Set(picked);
    n.has(d) ? n.delete(d) : n.add(d);
    setPicked(n);
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Tác vụ hệ thống</h1>
          <p className="muted">Quyền truy cập và các phần macOS giữ lại. Tác vụ cần quyền quản trị sẽ do macOS hỏi mật khẩu.</p>
        </div>
        <button type="button" className="btn" onClick={refresh} disabled={loading || running !== null}>
          {loading ? "Đang kiểm tra..." : "Kiểm tra lại"}
        </button>
      </header>

      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: các tác vụ chỉ báo lẽ ra sẽ làm gì, không xóa gì.</span>
        </section>
      )}
      {error && (
        <section className="alert alert-danger" role="alert">
          <span>{error}</span>
        </section>
      )}

      <section className="card task-card">
        <h2>Quyền Full Disk Access</h2>
        <p className="big">{fda == null ? "Chưa xác định" : fda ? "Đã bật" : "Chưa bật"}</p>
        <p className="small">
          Không có quyền này, app vẫn chạy nhưng không đọc được cache của Mail, Safari và các app chạy trong sandbox, nên quét sẽ ra ít hơn thực tế.
        </p>
        {fda !== true && (
          <ol className="steps small">
            <li>Bấm "Mở cài đặt" bên dưới. System Settings sẽ mở đúng mục Full Disk Access.</li>
            <li>Bật công tắc cạnh PCGX Cleaner. Nếu không thấy tên app, bấm dấu cộng và chọn PCGX Cleaner trong thư mục Applications.</li>
            <li>macOS sẽ xin thoát app. Anh mở lại PCGX Cleaner rồi bấm "Kiểm tra lại".</li>
          </ol>
        )}
        <div className="task-actions">
          <button type="button" className="btn btn-primary" onClick={() => api.openFullDiskAccess().catch((e) => setError(String(e)))}>
            Mở cài đặt
          </button>
        </div>
      </section>

      <div className="task-grid">
        <section className="card task-card">
          <h2>Nhật ký hệ thống</h2>
          <p className="big">{status ? bytes(status.syslog_size) : "..."}</p>
          <p className="muted small">
            {status ? `${num(status.syslog_files)} tệp cũ hơn 7 ngày trong ` : ""}
            <code>/Library/Logs</code>
          </p>
          <p className="small">
            Nhật ký và báo cáo lỗi của macOS và các phần mềm cài cho cả máy. Con số chỉ gồm phần app đọc được, thực tế có thể nhiều hơn. Nhật ký của
            riêng anh nằm trong nhóm Nhật ký người dùng ở trang Dọn rác.
          </p>
          {running === "mac_logs" && (
            <span className="progress-label" role="status">
              Đang chờ macOS hỏi mật khẩu và xóa...
            </span>
          )}
          {result("mac_logs")}
          <div className="task-actions">
            <button type="button" className="btn btn-primary" disabled={running !== null} onClick={() => setConfirm("mac_logs")}>
              {running === "mac_logs" ? "Đang dọn..." : "Dọn nhật ký"}
            </button>
          </div>
        </section>

        <section className="card task-card">
          <h2>Ảnh chụp cục bộ của Time Machine</h2>
          <p className="big">{status ? (snaps.length ? `${num(snaps.length)} ảnh chụp` : "Không có") : "..."}</p>
          <p className="small">
            Khi ổ sao lưu không cắm vào máy, Time Machine chụp lại ổ đĩa ngay trên máy. macOS tự xóa các ảnh chụp này khi cần chỗ, nên thường chỉ
            nên xóa tay khi cần chỗ ngay, ví dụ trước khi cài bản cập nhật lớn.
          </p>
          {snaps.length > 0 && (
            <>
              <div className="row-gap">
                <button type="button" className="btn btn-sm" onClick={() => setPicked(new Set(snaps))}>
                  Chọn tất cả
                </button>
                <button type="button" className="btn btn-sm" onClick={() => setPicked(new Set())}>
                  Bỏ chọn
                </button>
              </div>
              <ul className="plain scroll-list">
                {snaps.map((d) => (
                  <li key={d}>
                    <label className="check small">
                      <input type="checkbox" checked={picked.has(d)} onChange={() => toggle(d)} />
                      {tmLabel(d)}
                    </label>
                  </li>
                ))}
              </ul>
              <label className="check small">
                <input type="checkbox" checked={tmAck} onChange={(e) => setTmAck(e.target.checked)} />
                Tôi hiểu sẽ không khôi phục được về các mốc đã xóa
              </label>
            </>
          )}
          {running === "tm_snapshots" && (
            <span className="progress-label" role="status">
              Đang chờ macOS hỏi mật khẩu và xóa...
            </span>
          )}
          {result("tm_snapshots")}
          <div className="task-actions">
            <button
              type="button"
              className="btn btn-danger"
              disabled={running !== null || picked.size === 0 || !tmAck}
              onClick={() => setConfirm("tm_snapshots")}
            >
              Xóa {num(picked.size)} ảnh chụp
            </button>
          </div>
        </section>
      </div>

      {confirm && CONFIRM[confirm] && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="mac-sys-title">
            <h2 id="mac-sys-title">{CONFIRM[confirm]!.title}</h2>
            <ol className="steps">
              {CONFIRM[confirm]!.steps.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
            {confirm === "tm_snapshots" && <p>Sẽ xóa {num(picked.size)} ảnh chụp.</p>}
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không thay đổi gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className={`btn ${confirm === "tm_snapshots" ? "btn-danger" : "btn-primary"}`} onClick={() => run(confirm)}>
                Bắt đầu
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
