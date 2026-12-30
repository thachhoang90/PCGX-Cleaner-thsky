import { useCallback, useEffect, useState } from "react";
import { api, AppAction, AppGroup, AppsReport, Settings, SystemInfo } from "../api";
import { bytes, dateTime, num } from "../format";
import PathCrumbs from "../components/PathCrumbs";

interface Props {
  info: SystemInfo | null;
  settings: Settings | null;
  active: boolean;
}

type View = "background" | "windowed" | "protected";

// Trạng thái của từng ứng dụng sau khi anh bấm.
type RowState = { kind: "closing" } | { kind: "still_running" } | { kind: "no_window" } | { kind: "done"; text: string };

const WAIT_MS = 5000;

const nf1 = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 1, minimumFractionDigits: 1 });

export default function Apps({ info, settings, active }: Props) {
  const isWin = info?.os === "windows";
  const [report, setReport] = useState<AppsReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [view, setView] = useState<View>("background");
  const [rows, setRows] = useState<Record<string, RowState>>({});
  const [last, setLast] = useState<AppAction | null>(null);
  const [confirm, setConfirm] = useState<{ app: AppGroup; force: boolean } | null>(null);

  const refresh = useCallback(() => {
    setLoading(true);
    setError(null);
    api
      .listApps()
      .then(setReport)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  // Đọc lại mỗi lần mở tab, vì danh sách tiến trình thay đổi liên tục.
  useEffect(() => {
    if (active) refresh();
  }, [active, refresh]);

  const setRow = (key: string, st: RowState | null) =>
    setRows((r) => {
      const n = { ...r };
      if (st) n[key] = st;
      else delete n[key];
      return n;
    });

  const doClose = async (app: AppGroup) => {
    setConfirm(null);
    setError(null);
    setRow(app.key, { kind: "closing" });
    try {
      const r = await api.closeApp(app);
      setLast(r);
      if (r.status === "no_window") {
        setRow(app.key, { kind: "no_window" });
        return;
      }
      if (r.status === "dry_run" || r.status === "gone") {
        setRow(app.key, { kind: "done", text: r.status === "gone" ? "Đã tắt" : "Chạy thử" });
        return;
      }
      // Chờ ứng dụng tự đóng, rồi xem còn tiến trình nào không.
      await new Promise((ok) => setTimeout(ok, WAIT_MS));
      const left = await api.appsAlive(app.procs);
      if (left === 0) {
        setRow(app.key, { kind: "done", text: "Đã đóng" });
        refresh();
      } else {
        setRow(app.key, { kind: "still_running" });
      }
    } catch (e) {
      setRow(app.key, null);
      setError(String(e));
    }
  };

  const doKill = async (app: AppGroup) => {
    setConfirm(null);
    setError(null);
    setRow(app.key, { kind: "closing" });
    try {
      const r = await api.killApp(app);
      setLast(r);
      setRow(app.key, { kind: "done", text: r.status === "dry_run" ? "Chạy thử" : r.failed ? "Tắt được một phần" : "Đã buộc tắt" });
      if (r.status !== "dry_run") refresh();
    } catch (e) {
      setRow(app.key, null);
      setError(String(e));
    }
  };

  const apps = report?.apps ?? [];
  const groups: Record<View, AppGroup[]> = {
    background: apps.filter((a) => !a.protection && !a.has_window),
    windowed: apps.filter((a) => !a.protection && a.has_window),
    protected: apps.filter((a) => !!a.protection),
  };
  const list = groups[view];
  const windowedLabel = isWin ? "Đang mở cửa sổ" : "Có giao diện";

  const actions = (a: AppGroup) => {
    if (view === "protected") return <span className="muted small">{a.protection_label}</span>;
    const st = rows[a.key];
    if (st?.kind === "closing") return <span className="progress-label">Đang xử lý...</span>;
    if (st?.kind === "done") return <span className="muted small">{st.text}</span>;
    // Windows: ứng dụng không có cửa sổ thì không nhận được lệnh đóng, chỉ còn cách buộc tắt.
    const canClose = !(isWin && !a.has_window) && st?.kind !== "no_window";
    return (
      <div className="row-gap">
        {st?.kind === "still_running" && <span className="small warn-text">Vẫn đang chạy</span>}
        {canClose && st?.kind !== "still_running" && (
          <button type="button" className="btn btn-sm" onClick={() => setConfirm({ app: a, force: false })}>
            Đóng
          </button>
        )}
        {(!canClose || st?.kind === "still_running") && (
          <button type="button" className="btn btn-sm btn-danger" onClick={() => setConfirm({ app: a, force: true })}>
            Buộc tắt
          </button>
        )}
      </div>
    );
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Ứng dụng chạy ngầm</h1>
          <p className="muted">
            Ứng dụng của tài khoản anh đang chạy, gộp theo ứng dụng. Tiến trình của hệ điều hành, phần mềm bảo mật và trình điều khiển phần cứng được khóa, không đóng được ở đây.
          </p>
        </div>
        <div className="row-gap">
          {report && <span className="muted small">Đọc lúc {dateTime(report.read_at)}</span>}
          <button type="button" className="btn" onClick={refresh} disabled={loading}>
            {loading ? "Đang đọc..." : "Làm mới"}
          </button>
        </div>
      </header>

      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: app chỉ báo lẽ ra sẽ đóng gì, không đóng ứng dụng nào.</span>
        </section>
      )}
      {error && (
        <section className="alert alert-danger" role="alert">
          <span>{error}</span>
        </section>
      )}
      {last && (
        <section className={`alert ${last.failed ? "alert-warn" : "alert-ok"}`} role="status">
          <span>{last.message}</span>
        </section>
      )}

      <div className="chips" role="tablist" aria-label="Nhóm ứng dụng">
        {(
          [
            ["background", `Chạy ngầm (${groups.background.length})`],
            ["windowed", `${windowedLabel} (${groups.windowed.length})`],
            ["protected", `Được bảo vệ (${groups.protected.length})`],
          ] as [View, string][]
        ).map(([k, label]) => (
          <button key={k} type="button" role="tab" aria-selected={view === k} className={`chip${view === k ? " on" : ""}`} onClick={() => setView(k)}>
            {label}
          </button>
        ))}
      </div>

      <section className="card table-card">
        <div className="table-head">
          <span className="small muted">
            {view === "background" &&
              (isWin
                ? "Không có cửa sổ trên màn hình, thường là biểu tượng ở khay hệ thống. Các ứng dụng này không nhận lệnh đóng thường, chỉ buộc tắt được."
                : "Không có giao diện, thường là biểu tượng trên thanh menu hoặc tiến trình nền.")}
            {view === "windowed" && "Bấm Đóng giống bấm nút thoát của ứng dụng: ứng dụng tự hỏi lưu nếu có việc dở."}
            {view === "protected" && "Chỉ để xem. PCGX Cleaner không đóng các ứng dụng này."}
          </span>
        </div>
        <div className="table-scroll">
          <table className="t">
            <thead>
              <tr>
                <th>Ứng dụng</th>
                <th className="right">Tiến trình</th>
                <th className="right">RAM</th>
                <th className="right">CPU</th>
                <th>Bắt đầu</th>
                <th>Thao tác</th>
              </tr>
            </thead>
            <tbody>
              {list.map((a) => (
                <tr key={a.key}>
                  <th scope="row" className="row-head">
                    <div className="app-name">
                      {a.name}
                      {a.keep_hint && view !== "protected" && (
                        <span className="tag tag-warn" title={a.keep_hint}>
                          Nên giữ
                        </span>
                      )}
                    </div>
                    {a.exe && <PathCrumbs path={a.exe} compact />}
                  </th>
                  <td className="right">{num(a.procs.length)}</td>
                  <td className="right">{bytes(a.memory)}</td>
                  <td className="right">{nf1.format(a.cpu)}%</td>
                  <td className="small">{a.started_at ? dateTime(a.started_at) : ""}</td>
                  <td>{actions(a)}</td>
                </tr>
              ))}
              {!list.length && (
                <tr>
                  <td colSpan={6} className="muted">
                    {loading ? "Đang đọc danh sách..." : "Không có ứng dụng nào trong nhóm này."}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </section>

      <p className="muted small">
        RAM được cộng từ mọi tiến trình của ứng dụng nên có thể cao hơn số Task Manager hay Activity Monitor hiện. Đóng ứng dụng chỉ có tác dụng tới khi ứng dụng tự mở lại, ví dụ lần khởi động máy sau.
        {report && report.other_users > 0 && ` Có ${num(report.other_users)} tiến trình của hệ thống hoặc tài khoản khác không hiện ở đây.`}
      </p>

      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="app-confirm-title">
            <h2 id="app-confirm-title">{confirm.force ? `Buộc tắt ${confirm.app.name}?` : `Đóng ${confirm.app.name}?`}</h2>
            <ol className="steps">
              {confirm.force ? (
                <>
                  <li>Tắt ngay {num(confirm.app.procs.length)} tiến trình, không chờ ứng dụng lưu.</li>
                  <li>Dữ liệu chưa lưu trong ứng dụng sẽ mất. Việc này không hoàn tác được.</li>
                </>
              ) : (
                <>
                  <li>{isWin ? "Gửi lệnh đóng tới các cửa sổ của ứng dụng, như khi anh bấm nút X." : "Gửi lệnh thoát chuẩn tới ứng dụng, như khi anh bấm Command Q."}</li>
                  <li>Nếu có việc chưa lưu, ứng dụng sẽ tự hỏi trên cửa sổ của nó.</li>
                  <li>Sau {WAIT_MS / 1000} giây app kiểm tra lại. Nếu ứng dụng vẫn chạy, anh chọn tiếp có buộc tắt hay không.</li>
                </>
              )}
              {confirm.app.keep_hint && <li>{confirm.app.keep_hint}</li>}
              <li>Ứng dụng có thể tự mở lại nếu nó khởi động cùng máy hoặc được ứng dụng khác gọi.</li>
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không đóng gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button
                type="button"
                className={`btn ${confirm.force ? "btn-danger" : "btn-primary"}`}
                onClick={() => (confirm.force ? doKill(confirm.app) : doClose(confirm.app))}
              >
                {confirm.force ? "Buộc tắt" : "Đóng"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
