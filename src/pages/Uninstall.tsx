import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, InstalledApp, InstalledList, LeftoverReport, Settings, SystemInfo } from "../api";
import PathCrumbs from "../components/PathCrumbs";
import { bytes, num } from "../format";

interface Props {
  info: SystemInfo | null;
  settings: Settings | null;
  active: boolean;
}

type Sort = "name" | "size" | "date";

function fmtDate(d: string): string {
  return /^\d{8}$/.test(d) ? `${d.slice(6, 8)}/${d.slice(4, 6)}/${d.slice(0, 4)}` : "";
}

const POLL_MS = 3000;
const POLL_LIMIT = 400; // khoảng 20 phút

export default function Uninstall({ info, settings, active }: Props) {
  const [list, setList] = useState<InstalledList | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort>("name");
  const [confirm, setConfirm] = useState<InstalledApp | null>(null);
  const [waiting, setWaiting] = useState<InstalledApp | null>(null);
  const [left, setLeft] = useState<{ app: InstalledApp; report: LeftoverReport } | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [trashConfirm, setTrashConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const polls = useRef(0);
  const isMac = info?.os === "macos";

  const refresh = useCallback(() => {
    setLoading(true);
    setError(null);
    api
      .uninstallList()
      .then(setList)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    if (active && !list) refresh();
  }, [active, list, refresh]);

  const check = useCallback(
    async (a: InstalledApp) => {
      try {
        const r = await api.uninstallLeftovers(a.id);
        if (r.still_installed) return false;
        setWaiting(null);
        setLeft({ app: a, report: r });
        setPicked(new Set(r.items.filter((i) => i.removable).map((i) => i.path)));
        refresh();
        return true;
      } catch (e) {
        setError(String(e));
        setWaiting(null);
        return true;
      }
    },
    [refresh],
  );

  useEffect(() => {
    if (!waiting) return;
    polls.current = 0;
    const t = window.setInterval(async () => {
      polls.current += 1;
      if (polls.current > POLL_LIMIT) {
        window.clearInterval(t);
        return;
      }
      if (await check(waiting)) window.clearInterval(t);
    }, POLL_MS);
    return () => window.clearInterval(t);
  }, [waiting, check]);

  const start = async (a: InstalledApp) => {
    setConfirm(null);
    setError(null);
    setMessage(null);
    setLeft(null);
    try {
      const r = await api.uninstallRun(a.id);
      setMessage(r.message);
      if (r.launched && r.app) setWaiting(r.app);
    } catch (e) {
      setError(String(e));
    }
  };

  const trashPicked = async () => {
    if (!left) return;
    setTrashConfirm(false);
    setBusy(true);
    try {
      const r = await api.trashLeftovers(left.app.name, [...picked]);
      const dry = settings?.dry_run ? "Chạy thử: lẽ ra đã chuyển " : "Đã chuyển ";
      let m = `${dry}${num(r.trashed)} mục (${bytes(r.trashed_size)}) vào thùng rác.`;
      if (r.refused.length) m += ` ${r.refused.length} mục không chuyển: ${r.refused.map((x) => x.reason).join("; ")}`;
      setMessage(m);
      if (!settings?.dry_run) setLeft(null);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const apps = useMemo(() => {
    const q = query.trim().toLowerCase();
    const a = (list?.apps ?? []).filter((x) => !q || x.name.toLowerCase().includes(q) || x.publisher.toLowerCase().includes(q));
    const s = [...a];
    if (sort === "size") s.sort((x, y) => y.size - x.size);
    else if (sort === "date") s.sort((x, y) => y.install_date.localeCompare(x.install_date));
    else s.sort((x, y) => x.name.localeCompare(y.name));
    return s;
  }, [list, query, sort]);

  const pickedSize = left?.report.items.filter((i) => picked.has(i.path)).reduce((t, i) => t + i.size, 0) ?? 0;

  if (list && !list.supported) {
    return (
      <div className="page">
        <header className="page-head">
          <div>
            <h1>Gỡ phần mềm</h1>
            <p className="muted">Hệ điều hành này chưa được hỗ trợ.</p>
          </div>
        </header>
      </div>
    );
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Gỡ phần mềm</h1>
          <p className="muted">
            {isMac
              ? "Ứng dụng trong thư mục Applications. Gỡ là chuyển gói ứng dụng vào Thùng rác, rồi app tìm phần còn sót trong Library để anh chọn dọn."
              : "Danh sách giống Settings > Apps. App mở đúng trình gỡ của phần mềm để anh làm theo, không gỡ ngầm. Gỡ xong, app tìm phần còn sót để anh chọn chuyển vào thùng rác."}
          </p>
        </div>
        <div className="row-gap">
          {!isMac && (
            <button type="button" className="btn" onClick={() => api.openStoreApps().catch((e) => setError(String(e)))}>
              Mở Settings &gt; Apps
            </button>
          )}
          <button type="button" className="btn" onClick={refresh} disabled={loading}>
            {loading ? "Đang đọc..." : "Làm mới"}
          </button>
        </div>
      </header>

      {settings?.dry_run && (
        <section className="alert alert-warn">
          <span>Đang bật Chạy thử trong Cài đặt: app không mở trình gỡ và không chuyển gì vào thùng rác.</span>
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

      {waiting && (
        <section className="card">
          <h2>Đang chờ trình gỡ của {waiting.name}</h2>
          <p className="muted small">
            {isMac
              ? "App đang kiểm tra ứng dụng đã rời thư mục Applications chưa."
              : "Anh làm theo các bước trong cửa sổ của trình gỡ. Khi phần mềm biến khỏi danh sách đã cài, app tự tìm phần còn sót. Nếu anh hủy trình gỡ, bấm Thôi chờ."}
          </p>
          <div className="row-gap">
            <button type="button" className="btn btn-sm" onClick={() => check(waiting)}>
              Kiểm tra lại
            </button>
            <button type="button" className="btn btn-sm" onClick={() => setWaiting(null)}>
              Thôi chờ
            </button>
          </div>
        </section>
      )}

      {left && (
        <section className="card">
          <h2>Phần còn sót của {left.app.name}</h2>
          {left.report.items.length === 0 && <p className="muted small">Không thấy thư mục nào còn sót. Trình gỡ đã dọn sạch.</p>}
          {left.report.items.length > 0 && (
            <>
              <p className="muted small">
                App chỉ lấy thư mục mang đúng tên phần mềm, bỏ thư mục chung của hãng và thư mục phần mềm khác còn dùng. Anh xem và bỏ chọn mục muốn giữ. Mọi mục chuyển vào thùng rác, lấy lại được.
              </p>
              <ul className="plain">
                {left.report.items.map((it) => (
                  <li key={it.path} className="keep-row">
                    {it.removable ? (
                      <label className="check">
                        <input
                          type="checkbox"
                          checked={picked.has(it.path)}
                          onChange={() =>
                            setPicked((s) => {
                              const n = new Set(s);
                              if (n.has(it.path)) n.delete(it.path);
                              else n.add(it.path);
                              return n;
                            })
                          }
                        />
                        <span>
                          {bytes(it.size)}, {num(it.files)} tệp
                          <PathCrumbs path={it.path} compact />
                        </span>
                      </label>
                    ) : (
                      <div>
                        <span className="small warn-text">{it.reason}</span> · {bytes(it.size)}
                        <PathCrumbs path={it.path} compact />
                        <button type="button" className="btn btn-sm" onClick={() => api.reveal(it.path).catch((e) => setError(String(e)))}>
                          Mở thư mục
                        </button>
                      </div>
                    )}
                  </li>
                ))}
              </ul>
              <div className="row-gap">
                <button type="button" className="btn btn-primary" disabled={busy || picked.size === 0} onClick={() => setTrashConfirm(true)}>
                  Chuyển {picked.size ? `${picked.size} mục (${bytes(pickedSize)})` : ""} vào thùng rác
                </button>
                <button type="button" className="btn" onClick={() => setLeft(null)}>
                  Giữ lại tất cả
                </button>
              </div>
            </>
          )}
          {left.report.registry.length > 0 && (
            <div className="small muted">
              <p>Khóa sổ đăng ký còn lại, chỉ để anh biết (PCGX Cleaner không dọn sổ đăng ký):</p>
              <ul>
                {left.report.registry.map((r) => (
                  <li key={r}>
                    <code>{r}</code>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>
      )}

      <section className="card table-card">
        <div className="table-head">
          <span className="small muted">{list ? `${num(apps.length)} phần mềm` : ""}</span>
          <div className="row-gap">
            <label className="field">
              Tìm kiếm
              <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Tên hoặc nhà phát hành" />
            </label>
            <label className="field">
              Sắp xếp
              <select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
                <option value="name">Theo tên</option>
                <option value="size">Theo dung lượng</option>
                <option value="date">Mới cài trước</option>
              </select>
            </label>
          </div>
        </div>
        <div className="table-scroll">
          <table className="t">
            <thead>
              <tr>
                <th>Tên</th>
                <th>Phiên bản</th>
                <th>Ngày cài</th>
                <th>Dung lượng</th>
                <th>Thao tác</th>
              </tr>
            </thead>
            <tbody>
              {apps.map((a) => (
                <tr key={a.id}>
                  <th scope="row" className="row-head">
                    <div className="app-name">
                      {a.name}
                      {a.scope === "machine" && !isMac && <span className="tag">Cả máy</span>}
                    </div>
                    {a.publisher && <div className="small muted">{a.publisher}</div>}
                    {a.install_location && <PathCrumbs path={a.install_location} compact />}
                  </th>
                  <td className="small">{a.version}</td>
                  <td className="small">{fmtDate(a.install_date)}</td>
                  <td className="small">{a.size ? bytes(a.size) : ""}</td>
                  <td>
                    {a.no_remove ? (
                      <span className="muted small">Không gỡ từ danh sách</span>
                    ) : (
                      <button type="button" className="btn btn-sm" disabled={!!waiting} onClick={() => setConfirm(a)}>
                        Gỡ
                      </button>
                    )}
                  </td>
                </tr>
              ))}
              {!apps.length && (
                <tr>
                  <td colSpan={5} className="muted">
                    {loading ? "Đang đọc danh sách..." : "Không có phần mềm nào khớp."}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </section>
      {list?.notes.map((n) => (
        <p key={n} className="muted small">
          {n}
        </p>
      ))}

      {confirm && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="un-title">
            <h2 id="un-title">Gỡ {confirm.name}?</h2>
            <ol className="steps">
              {isMac && confirm.uninstall !== confirm.install_location ? (
                <>
                  <li>{confirm.name} có trình gỡ riêng. App mở trình gỡ đó, anh làm theo các bước của nó.</li>
                  <li>Gỡ xong, app tìm phần còn sót trong Library để anh xem và chọn.</li>
                </>
              ) : isMac ? (
                <>
                  <li>Anh thoát ứng dụng trước nếu đang mở. App chuyển gói ứng dụng vào Thùng rác, lấy lại được cho tới khi anh dọn Thùng rác.</li>
                  <li>Dữ liệu và cài đặt của ứng dụng trong Library chưa bị đụng tới. App liệt kê để anh chọn ở bước sau.</li>
                </>
              ) : (
                <>
                  <li>App mở trình gỡ của chính phần mềm này. Windows có thể hỏi quyền quản trị.</li>
                  <li>Anh làm theo các bước trong trình gỡ. Gỡ xong thì không lấy lại được, muốn dùng lại phải cài lại.</li>
                  <li>Khi trình gỡ xong, app tìm phần còn sót để anh xem và chọn.</li>
                </>
              )}
            </ol>
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setConfirm(null)}>
                Hủy
              </button>
              <button type="button" className="btn btn-primary" onClick={() => start(confirm)}>
                {isMac && confirm.uninstall === confirm.install_location ? "Chuyển vào Thùng rác" : "Mở trình gỡ"}
              </button>
            </div>
          </div>
        </div>
      )}

      {trashConfirm && left && (
        <div className="modal-backdrop" role="presentation">
          <div className="modal" role="dialog" aria-modal="true" aria-labelledby="lo-title">
            <h2 id="lo-title">Chuyển {picked.size} mục còn sót vào thùng rác?</h2>
            <ol className="steps">
              <li>Tổng {bytes(pickedSize)}. Lấy lại được trong thùng rác cho tới khi anh dọn thùng rác.</li>
              <li>Nếu sau này cài lại {left.app.name}, cài đặt cũ của phần mềm sẽ không còn.</li>
            </ol>
            {settings?.dry_run && <p className="muted">Chạy thử đang bật nên sẽ không chuyển gì.</p>}
            <div className="modal-actions">
              <button type="button" className="btn" onClick={() => setTrashConfirm(false)}>
                Hủy
              </button>
              <button type="button" className="btn btn-primary" onClick={trashPicked}>
                Chuyển vào thùng rác
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
