import { useCallback, useEffect, useState } from "react";
import { api, DismAnalysis, Settings, SysProgress, SysReport, SysStatus, SysTaskId, SystemInfo } from "../api";
import { bytes, num } from "../format";
import { useJobReporter } from "../jobs";

interface Props {
  info: SystemInfo | null;
  settings: Settings | null;
}

const CONFIRM: Record<"wu" | "dism" | "winold", { title: string; steps: string[] }> = {
  wu: {
    title: "Dọn bộ đệm Windows Update?",
    steps: [
      "Dừng dịch vụ Windows Update và BITS.",
      "Xóa các gói cập nhật đã tải trong SoftwareDistribution\\Download. Bản cập nhật đã cài không bị ảnh hưởng.",
      "Bật lại đúng các dịch vụ đã chạy trước đó.",
      "Lần cập nhật sau, Windows sẽ tải lại gói nếu còn cần.",
    ],
  },
  dism: {
    title: "Dọn thành phần cũ bằng DISM?",
    steps: [
      "Chạy công cụ DISM của Windows với lệnh StartComponentCleanup.",
      "Không dùng ResetBase, nên các bản cập nhật đã cài vẫn gỡ được.",
      "Thường mất từ vài phút tới hơn mười phút. Không tắt máy khi đang chạy.",
    ],
  },
  winold: {
    title: "Gỡ Windows.old?",
    steps: [
      "Mở Disk Cleanup của Windows và chỉ chọn mục bản Windows trước đó.",
      "Sau khi gỡ, không quay về được bản Windows trước lần nâng cấp gần nhất.",
      "App tạm ghi một giá trị cho Disk Cleanup trong sổ đăng ký và xóa đi ngay khi xong.",
    ],
  },
};

export default function SystemTasks({ info, settings }: Props) {
  const [status, setStatus] = useState<SysStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [running, setRunning] = useState<SysTaskId | null>(null);
  const reportJob = useJobReporter();
  const [progress, setProgress] = useState<SysProgress | null>(null);
  const [results, setResults] = useState<Partial<Record<SysTaskId, SysReport>>>({});
  const [confirm, setConfirm] = useState<"wu" | "dism" | "winold" | null>(null);
  const [winoldAck, setWinoldAck] = useState(false);
  const [dism, setDism] = useState<DismAnalysis | null>(null);
  const [dismBusy, setDismBusy] = useState(false);

  const refresh = useCallback(() => {
    setLoading(true);
    api
      .sysStatus()
      .then(setStatus)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    refresh();
    const un = api.onSysProgress(setProgress);
    return () => {
      un.then((f) => f());
    };
  }, [refresh]);

  if (info && info.os !== "windows") {
    return (
      <div className="page">
        <header className="page-head">
          <div>
            <h1>Tác vụ hệ thống</h1>
            <p className="muted">Các tác vụ cần quyền quản trị của Windows.</p>
          </div>
        </header>
        <section className="card">
          <p>Các tác vụ ở trang này chỉ có trên Windows và macOS.</p>
        </section>
      </div>
    );
  }

  const elevated = status?.elevated ?? info?.elevated ?? false;
  const blocked = !elevated || running !== null || dismBusy;

  const relaunch = async () => {
    setError(null);
    try {
      await api.relaunchAsAdmin();
    } catch (e) {
      setError(String(e));
    }
  };

  const run = async (task: SysTaskId) => {
    setConfirm(null);
    setRunning(task);
    reportJob("system", { label: "Tác vụ hệ thống", page: "system" });
    setProgress(null);
    setError(null);
    try {
      const r = await api.runSysTask(task, task === "winold" ? winoldAck : false);
      setResults((x) => ({ ...x, [task]: r }));
      refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(null);
      reportJob("system", null);
      setProgress(null);
    }
  };

  const analyze = async () => {
    setDismBusy(true);
    setError(null);
    try {
      setDism(await api.dismAnalyze());
    } catch (e) {
      setError(String(e));
    } finally {
      setDismBusy(false);
    }
  };

  const stepLine = (task: SysTaskId) =>
    running === task && (
      <div className="stack-sm">
        {progress?.percent != null && (
          <div className="meter" aria-hidden="true">
            <div className="meter-fill" style={{ width: `${progress.percent}%` }} />
          </div>
        )}
        <span className="progress-label" role="status">
          {progress?.task === task ? progress.step : "Đang bắt đầu..."}
          {progress?.percent != null && ` (${progress.percent.toFixed(1)}%)`}
        </span>
      </div>
    );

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

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Tác vụ hệ thống</h1>
          <p className="muted">Các phần Windows giữ lại sau khi cập nhật. Đều dùng công cụ của chính Windows và cần quyền quản trị.</p>
        </div>
        <button type="button" className="btn" onClick={refresh} disabled={loading || running !== null}>
          {loading ? "Đang tính dung lượng..." : "Tính lại"}
        </button>
      </header>

      {!elevated && (
        <section className="alert alert-warn">
          <span>
            App đang chạy với quyền người dùng thường nên chưa làm được các tác vụ dưới đây. Bấm nút bên dưới, Windows sẽ hỏi xác nhận, rồi app tự đóng và mở lại với quyền quản trị.
          </span>
          <div>
            <button type="button" className="btn btn-primary" onClick={relaunch}>
              Mở lại với quyền quản trị
            </button>
          </div>
        </section>
      )}
      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: các tác vụ chỉ báo lẽ ra sẽ làm gì, không xóa và không chạy DISM.</span>
        </section>
      )}
      {error && (
        <section className="alert alert-danger" role="alert">
          <span>{error}</span>
        </section>
      )}

      <div className="task-grid">
        <section className="card task-card">
          <h2>Bộ đệm Windows Update</h2>
          <p className="big">{status ? bytes(status.wu_size) : "..."}</p>
          <p className="muted small">
            {status ? `${num(status.wu_files)} tệp trong ` : ""}
            <code>{status?.wu_path ?? "SoftwareDistribution\\Download"}</code>
          </p>
          <p className="small">Gói cập nhật Windows đã tải về. Cài xong thì không còn cần, Windows tải lại nếu thiếu.</p>
          {status?.wu_busy && <p className="small warn-text">{status.wu_busy}</p>}
          {stepLine("wu")}
          {result("wu")}
          <div className="task-actions">
            <button
              type="button"
              className="btn btn-primary"
              disabled={blocked || !!status?.wu_busy || (status?.wu_size ?? 0) === 0}
              onClick={() => setConfirm("wu")}
            >
              {running === "wu" ? "Đang dọn..." : "Dọn bộ đệm"}
            </button>
          </div>
        </section>

        <section className="card task-card">
          <h2>Thành phần cũ của Windows</h2>
          <p className="big">{dism?.lines.find(([k]) => k.startsWith("Actual Size"))?.[1] ?? "WinSxS"}</p>
          <p className="small">
            Bản cũ của các thành phần hệ thống được thay sau mỗi lần cập nhật. Không được xóa tay thư mục WinSxS; app gọi DISM của Windows để dọn đúng cách.
          </p>
          {dism && (
            <ul className="plain small dism-lines">
              {dism.lines.map(([k, v]) => (
                <li key={k}>
                  <span className="muted">{k}:</span> {v}
                </li>
              ))}
              {dism.recommended != null && (
                <li>
                  <strong>{dism.recommended ? "Windows khuyên nên dọn." : "Windows cho biết chưa cần dọn."}</strong>
                </li>
              )}
            </ul>
          )}
          {dismBusy && (
            <span className="progress-label" role="status">
              DISM đang phân tích, thường mất vài phút...
            </span>
          )}
          {stepLine("dism")}
          {result("dism")}
          <div className="task-actions">
            <button type="button" className="btn" disabled={blocked} onClick={analyze}>
              {dismBusy ? "Đang phân tích..." : "Phân tích"}
            </button>
            <button type="button" className="btn btn-primary" disabled={blocked} onClick={() => setConfirm("dism")}>
              {running === "dism" ? "Đang dọn..." : "Dọn bằng DISM"}
            </button>
          </div>
        </section>

        <section className="card task-card">
          <h2>Bản Windows cũ (Windows.old)</h2>
          <p className="big">{status ? (status.winold_exists ? bytes(status.winold_size) : "Không có") : "..."}</p>
          <p className="small">
            Windows giữ bản cũ sau khi nâng cấp để anh quay về nếu cần. Gỡ đi thì lấy lại chỗ, nhưng không quay về được nữa.
          </p>
          {status && status.winold_exists && !status.cleanmgr_available && (
            <p className="small warn-text">
              Máy này không có Disk Cleanup. Anh gỡ trong Settings &gt; System &gt; Storage &gt; Temporary files, mục bản Windows trước đó.
            </p>
          )}
          {status?.winold_exists && (
            <label className="check small">
              <input type="checkbox" checked={winoldAck} onChange={(e) => setWinoldAck(e.target.checked)} />
              Tôi hiểu sẽ không quay về được bản Windows cũ
            </label>
          )}
          {stepLine("winold")}
          {result("winold")}
          <div className="task-actions">
            <button
              type="button"
              className="btn btn-danger"
              disabled={blocked || !status?.winold_exists || !status?.cleanmgr_available || !winoldAck}
              onClick={() => setConfirm("winold")}
            >
              {running === "winold" ? "Đang gỡ..." : "Gỡ Windows.old"}
            </button>
          </div>
        </section>
      </div>

      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="sys-title">
            <h2 id="sys-title">{CONFIRM[confirm].title}</h2>
            <ol className="steps">
              {CONFIRM[confirm].steps.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không thay đổi gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className={`btn ${confirm === "winold" ? "btn-danger" : "btn-primary"}`} onClick={() => run(confirm)}>
                {confirm === "winold" ? "Gỡ Windows.old" : "Bắt đầu"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
