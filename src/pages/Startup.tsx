import { useCallback, useEffect, useState } from "react";
import { api, Settings, StartupItem, StartupReport, SystemInfo } from "../api";
import PathCrumbs from "../components/PathCrumbs";

interface Props {
  info: SystemInfo | null;
  settings: Settings | null;
  active: boolean;
}

type View = "apps" | "tasks" | "services";

const SOURCE_LABEL: Record<StartupItem["source"], string> = {
  run: "Sổ đăng ký (Run)",
  run32: "Sổ đăng ký (Run, 32 bit)",
  startup_folder: "Thư mục Startup",
  runonce: "Chạy một lần (RunOnce)",
  task: "Task Scheduler",
  service: "Dịch vụ",
  launch_agent: "LaunchAgent",
  launch_daemon: "LaunchDaemon",
};

export default function Startup({ info, settings, active }: Props) {
  const [report, setReport] = useState<StartupReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [view, setView] = useState<View>("apps");
  const [confirm, setConfirm] = useState<StartupItem | null>(null);

  const refresh = useCallback(() => {
    setLoading(true);
    setError(null);
    api
      .startupList()
      .then(setReport)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    if (active && !report && (info?.os === "windows" || info?.os === "macos")) refresh();
  }, [active, report, info, refresh]);

  const isMac = info?.os === "macos";
  if (info && !isMac && info.os !== "windows") {
    return (
      <div className="page">
        <header className="page-head">
          <div>
            <h1>Khởi động cùng máy</h1>
            <p className="muted">Hệ điều hành này chưa được hỗ trợ.</p>
          </div>
        </header>
      </div>
    );
  }

  const toggle = async (it: StartupItem) => {
    setConfirm(null);
    setBusy(it.id);
    setError(null);
    try {
      setMessage(await api.startupSet(it, !it.enabled));
      if (!settings?.dry_run) refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  const items = report?.items ?? [];
  const groups: Record<View, StartupItem[]> = {
    apps: items.filter((i) => ["run", "run32", "startup_folder", "runonce", "launch_agent"].includes(i.source)),
    tasks: items.filter((i) => i.source === "task"),
    services: items.filter((i) => i.source === "service" || i.source === "launch_daemon"),
  };
  const list = [...groups[view]].sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.name.localeCompare(b.name));
  const enabledCount = groups.apps.filter((i) => i.enabled).length;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Khởi động cùng máy</h1>
          <p className="muted">
            {isMac
              ? "Phần mềm tự chạy khi anh đăng nhập Mac. Tắt LaunchAgent của tài khoản anh ở đây giống lệnh launchctl disable: tệp vẫn còn, bật lại được bất cứ lúc nào."
              : "Phần mềm tự chạy khi anh đăng nhập Windows. Tắt ở đây giống tắt trong Task Manager: mục vẫn còn, bật lại được bất cứ lúc nào, phần mềm không bị gỡ."}
          </p>
        </div>
        <div className="row-gap">
          {isMac && (
            <button type="button" className="btn" onClick={() => api.openLoginItems().catch((e) => setError(String(e)))}>
              Mở Login Items
            </button>
          )}
          <button type="button" className="btn" onClick={refresh} disabled={loading}>
            {loading ? "Đang đọc..." : "Làm mới"}
          </button>
        </div>
      </header>

      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: app chỉ báo lẽ ra sẽ bật, tắt gì, không đổi mục nào.</span>
        </section>
      )}
      {report && !report.elevated && !isMac && (
        <section className="alert alert-warn">
          <span>App đang chạy quyền người dùng thường: chỉ bật, tắt được mục của tài khoản anh. Mục áp dụng cho cả máy cần mở lại app với quyền quản trị (trang Tác vụ hệ thống).</span>
        </section>
      )}
      {error && (
        <section className="alert alert-danger" role="alert">
          <span>{error}</span>
        </section>
      )}
      {message && (
        <section className="alert alert-ok" role="status">
          <span>{message}</span>
        </section>
      )}
      {report?.notes.map((n) => (
        <p key={n} className="muted small">
          {n}
        </p>
      ))}

      <div className="chips" role="tablist" aria-label="Nhóm mục khởi động">
        {(
          [
            ["apps", `Ứng dụng (${enabledCount} đang bật / ${groups.apps.length})`],
            ["tasks", `Tác vụ khi đăng nhập (${groups.tasks.length})`],
            ["services", isMac ? `LaunchDaemon của cả máy (${groups.services.length})` : `Dịch vụ tự khởi động (${groups.services.length})`],
          ] as [View, string][]
        )
          .filter(([k]) => !(isMac && k === "tasks")).map(([k, label]) => (
          <button key={k} type="button" role="tab" aria-selected={view === k} className={`chip${view === k ? " on" : ""}`} onClick={() => setView(k)}>
            {label}
          </button>
        ))}
      </div>

      <section className="card table-card">
        <div className="table-head">
          <span className="small muted">
            {view === "apps" &&
              (isMac
                ? "Bật, tắt được LaunchAgent trong ~/Library/LaunchAgents. Mục trong /Library/LaunchAgents áp dụng cho cả máy nên chỉ để xem."
                : "Bật, tắt được mục trong Run và thư mục Startup. Mục RunOnce chỉ chạy một lần nên chỉ để xem.")}
            {view === "tasks" && "Tác vụ của phần mềm khác (không gồm tác vụ của Microsoft) chạy khi đăng nhập. Bản này chỉ để xem; muốn tắt thì mở Task Scheduler."}
            {view === "services" &&
              (isMac
                ? "LaunchDaemon chạy với quyền hệ thống cho cả máy. Chỉ để xem; tắt nhầm có thể làm hỏng phần mềm."
                : "Dịch vụ tự khởi động nằm ngoài thư mục Windows. Chỉ để xem; tắt nhầm dịch vụ có thể làm hỏng phần mềm, nên app không cho tắt.")}
          </span>
        </div>
        <div className="table-scroll">
          <table className="t">
            <thead>
              <tr>
                <th>Tên</th>
                <th>Nguồn</th>
                <th>Trạng thái</th>
                <th>Thao tác</th>
              </tr>
            </thead>
            <tbody>
              {list.map((it) => (
                <tr key={it.id}>
                  <th scope="row" className="row-head">
                    <div className="app-name">
                      {it.name}
                      {it.running && <span className="tag">Đang chạy</span>}
                    </div>
                    {it.exe && <PathCrumbs path={it.exe} compact />}
                    {it.hint && <div className={`small ${it.hint.startsWith("Cần xem") ? "warn-text" : "muted"}`}>{it.hint}</div>}
                  </th>
                  <td className="small">
                    {SOURCE_LABEL[it.source]}
                    <div className="muted">{it.scope === "machine" ? "Cả máy" : "Tài khoản của anh"}</div>
                    {isMac && it.location && <PathCrumbs path={it.location} compact />}
                  </td>
                  <td>{it.enabled ? <span className="badge badge-safe">Bật</span> : <span className="badge badge-protected">Tắt</span>}</td>
                  <td>
                    {it.can_toggle ? (
                      <button
                        type="button"
                        className="btn btn-sm"
                        disabled={busy !== null || (it.needs_admin && !report?.elevated)}
                        title={it.needs_admin && !report?.elevated ? "Cần quyền quản trị" : undefined}
                        onClick={() => (it.enabled && it.hint?.startsWith("Nên giữ") ? setConfirm(it) : toggle(it))}
                      >
                        {busy === it.id ? "Đang đổi..." : it.enabled ? "Tắt" : "Bật lại"}
                      </button>
                    ) : (
                      <span className="muted small">Chỉ xem</span>
                    )}
                  </td>
                </tr>
              ))}
              {!list.length && (
                <tr>
                  <td colSpan={4} className="muted">
                    {loading ? "Đang đọc danh sách..." : "Không có mục nào trong nhóm này."}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </section>
      <p className="muted small">Thay đổi có hiệu lực từ lần đăng nhập sau. Phần mềm đang chạy vẫn chạy; muốn đóng ngay thì dùng trang Ứng dụng chạy ngầm. Mọi lần bật, tắt đều ghi vào Lịch sử.</p>

      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="startup-confirm">
            <h2 id="startup-confirm">Tắt {confirm.name}?</h2>
            <ol className="steps">
              <li>{confirm.hint}.</li>
              <li>Tắt thì từ lần đăng nhập sau phần mềm này không tự chạy, có thể mất chức năng như phím tắt, âm thanh hoặc đồng bộ.</li>
              <li>Anh bật lại được bất cứ lúc nào ở trang này.</li>
            </ol>
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className="btn btn-primary" onClick={() => toggle(confirm)}>
                Vẫn tắt
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
