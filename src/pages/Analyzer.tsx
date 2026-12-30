import { useEffect, useMemo, useState } from "react";
import { AnalyzeProgress, api, DiskReport, DriveInfo } from "../api";
import { useJobReporter } from "../jobs";
import { SafetyBadge } from "../components/Badge";
import Treemap from "../components/Treemap";
import Duplicates from "../components/Duplicates";
import TrashDialog from "../components/TrashDialog";
import { bytes, date, dateTime, num, pct } from "../format";

const COLORS: Record<string, string> = {
  image: "#F59E0B",
  audio: "#16A34A",
  document: "#6366F1",
  video: "#DC2626",
  archive: "#EAB308",
  application: "#0EA5E9",
  system: "#475569",
  app_data: "#A855F7",
  other: "#94A3B8",
};

interface Props {
  drives: DriveInfo[];
  initialTarget: string | null;
}

export default function Analyzer({ drives, initialTarget }: Props) {
  const [target, setTarget] = useState<string | null>(initialTarget ?? drives[0]?.mount ?? null);
  // Kết quả theo từng ổ, kèm thời điểm phân tích. Lấy từ bộ nhớ, rồi từ kết quả đã lưu.
  const [results, setResults] = useState<Record<string, { report: DiskReport; at: number; saved: boolean }>>({});
  const [loaded, setLoaded] = useState<Set<string>>(new Set());
  const [runningTarget, setRunningTarget] = useState<string | null>(null);
  const running = runningTarget !== null;
  const reportJob = useJobReporter();
  const current = target ? results[target] : undefined;
  const report = current?.report ?? null;
  const setReport = (fn: (r: DiskReport | null) => DiskReport | null) => {
    if (!target) return;
    setResults((all) => {
      const cur = all[target];
      const next = fn(cur?.report ?? null);
      return next && cur ? { ...all, [target]: { ...cur, report: next } } : all;
    });
  };
  const [progress, setProgress] = useState<AnalyzeProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [cat, setCat] = useState("all");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [trashOpen, setTrashOpen] = useState(false);
  const [trashMsg, setTrashMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!target && drives[0]) setTarget(drives[0].mount);
  }, [drives, target]);

  useEffect(() => {
    setPicked(new Set());
    setTrashMsg(null);
  }, [target]);

  // Bấm "Phân tích" một ổ ở Tổng quan thì chuyển sang ổ đó.
  useEffect(() => {
    if (initialTarget) setTarget(initialTarget);
  }, [initialTarget]);

  // Mở ổ lần đầu thì nạp kết quả lần phân tích trước, nếu có.
  useEffect(() => {
    if (!target || loaded.has(target)) return;
    setLoaded((l) => new Set(l).add(target));
    api
      .lastAnalysis(target)
      .then((saved) => {
        if (saved) setResults((all) => (all[target] ? all : { ...all, [target]: { report: saved.report, at: saved.analyzed_at, saved: true } }));
      })
      .catch(() => {});
  }, [target, loaded]);

  useEffect(() => {
    const un = api.onAnalyzeProgress(setProgress);
    return () => {
      un.then((f) => f());
    };
  }, []);

  const drive = drives.find((d) => d.mount === target) ?? null;

  const start = async () => {
    if (!target || running) return;
    const t = target;
    setRunningTarget(t);
    reportJob("analyze", { label: `Phân tích ổ ${t}`, page: "analyzer" });
    setError(null);
    setProgress(null);
    setPicked(new Set());
    setTrashMsg(null);
    try {
      const rep = await api.analyze(t);
      setResults((all) => ({ ...all, [t]: { report: rep, at: Math.floor(Date.now() / 1000), saved: !rep.cancelled } }));
    } catch (e) {
      setError(String(e));
    } finally {
      setRunningTarget(null);
      reportJob("analyze", null);
    }
  };

  const files = useMemo(() => {
    if (!report) return [];
    const q = query.trim().toLowerCase();
    return report.top_files.filter((f) => (cat === "all" || f.category === cat) && (!q || f.path.toLowerCase().includes(q)));
  }, [report, query, cat]);

  const used = drive ? drive.total - drive.available : 0;
  const canTrash = (f: { safety: { kind: string } }) => f.safety.kind !== "protected";
  const pickedItems = report ? report.top_files.filter((f) => picked.has(f.path)) : [];

  const togglePick = (path: string) => {
    const n = new Set(picked);
    n.has(path) ? n.delete(path) : n.add(path);
    setPicked(n);
  };

  const doTrash = async () => {
    setTrashOpen(false);
    try {
      const r = await api.trash(pickedItems.map((f) => f.path));
      const refused = new Set(r.refused.map((x) => x.path));
      setTrashMsg(
        `Đã chuyển ${num(r.trashed)} tệp, ${bytes(r.trashed_size)} vào thùng rác.` +
          (r.refused.length ? ` ${num(r.refused.length)} tệp bị từ chối: ${r.refused.slice(0, 3).map((x) => x.reason).join("; ")}` : ""),
      );
      setReport((rep) => (rep ? { ...rep, top_files: rep.top_files.filter((f) => !picked.has(f.path) || refused.has(f.path)) } : rep));
      setPicked(new Set());
    } catch (e) {
      setTrashMsg(String(e));
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Phân tích ổ đĩa</h1>
          <p className="muted">Xem tệp nào đang chiếm chỗ. Phân tích chỉ đọc, không xóa gì.</p>
        </div>
        <div className="chips" role="group" aria-label="Chọn ổ đĩa">
          {drives.map((d) => (
            <button key={d.mount} type="button" className={`chip${target === d.mount ? " on" : ""}`} aria-pressed={target === d.mount} onClick={() => setTarget(d.mount)}>
              {d.mount}
            </button>
          ))}
        </div>
      </header>

      <section className="card">
        <div className="row-between">
          <span>
            {drive ? (
              <>
                <strong>{drive.mount}</strong> đã dùng {bytes(used)} ({pct(used, drive.total)}), trống {bytes(drive.available)}, tổng {bytes(drive.total)}
              </>
            ) : (
              "Chọn một ổ đĩa"
            )}
          </span>
          <div className="row-gap">
            {running && runningTarget === target && (
              <button type="button" className="btn" onClick={() => api.cancel()}>
                Dừng
              </button>
            )}
            <button type="button" className="btn btn-primary" onClick={start} disabled={!target || running}>
              {running && runningTarget === target ? "Đang phân tích..." : report ? "Phân tích lại" : "Bắt đầu phân tích"}
            </button>
          </div>
        </div>
        {current && !(running && runningTarget === target) && (
          <p className="muted small analyzed-at">
            Kết quả phân tích lúc <strong>{dateTime(current.at)}</strong>
            {current.saved ? ", đã lưu lại." : "."} Muốn số liệu mới thì bấm Phân tích lại.
          </p>
        )}
        {running && runningTarget !== target && (
          <p className="muted small">Đang phân tích ổ {runningTarget}. Chờ xong rồi mới phân tích được ổ khác.</p>
        )}
        {running && runningTarget === target && (
          <p className="muted small">
            Đã đọc {num(progress?.files ?? 0)} tệp, {bytes(progress?.size ?? 0)}. Ổ hệ thống có thể mất vài phút.
            {progress?.current && (
              <>
                <br />
                <code>{progress.current}</code>
              </>
            )}
          </p>
        )}
        {error && <p className="error">{error}</p>}
        {report && drive && (
          <>
            <div className="stackbar" role="img" aria-label="Dung lượng theo thể loại">
              {report.categories
                .filter((c) => c.size > 0)
                .map((c) => (
                  <div key={c.key} title={`${c.label}: ${bytes(c.size)}`} style={{ width: `${Math.max((c.size / drive.total) * 100, 0.4)}%`, background: COLORS[c.key] }} />
                ))}
              <div className="stackbar-free" title="Dung lượng trống" />
            </div>
            <div className="table-scroll">
              <table className="t stats">
                <thead>
                  <tr>
                    <th scope="col" style={{ width: "40%" }}>Thể loại</th>
                    <th scope="col" style={{ width: "20%" }} className="right">Số tệp</th>
                    <th scope="col" style={{ width: "16%" }} className="right">Tỷ lệ trên ổ</th>
                    <th scope="col" style={{ width: "24%" }} className="right">Dung lượng</th>
                  </tr>
                </thead>
                <tbody>
                  {report.categories.map((c) => (
                    <tr key={c.key}>
                      <th scope="row" className="row-head">
                        <span className="swatch" style={{ background: COLORS[c.key] }} aria-hidden="true" />
                        {c.label}
                      </th>
                      <td className="right">{num(c.count)}</td>
                      <td className="right">{pct(c.size, drive.total)}</td>
                      <td className="right strong">{bytes(c.size)}</td>
                    </tr>
                  ))}
                  <tr>
                    <th scope="row" className="row-head">Dung lượng trống</th>
                    <td className="right" />
                    <td className="right">{pct(drive.available, drive.total)}</td>
                    <td className="right strong">{bytes(drive.available)}</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p className="muted small">
              Đọc được {num(report.total_files)} tệp, {bytes(report.total_size)} trong {Math.round(report.duration_ms / 100) / 10} giây.
              {report.access_errors > 0 && ` ${num(report.access_errors)} mục không đọc được do thiếu quyền.`}
              {report.cancelled && " Đã dừng giữa chừng nên số liệu chưa đủ."}
            </p>
          </>
        )}
      </section>

      {report && drive && report.tree.length > 0 && (
        <section className="card">
          <h2>Sơ đồ thư mục</h2>
          <Treemap root={report.root} tree={report.tree} onReveal={(p) => api.reveal(p).catch(() => {})} />
        </section>
      )}

      {report && (
        <section className="card table-card">
          <div className="table-head">
            <h2>Tệp lớn nhất</h2>
            <div className="row-gap">
              <button type="button" className="btn btn-sm btn-primary" disabled={picked.size === 0} onClick={() => setTrashOpen(true)}>
                Chuyển {num(picked.size)} tệp vào thùng rác
              </button>
              <label className="field">
                Tìm kiếm
                <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Tên tệp hoặc đường dẫn" />
              </label>
              <label className="field">
                Thể loại
                <select value={cat} onChange={(e) => setCat(e.target.value)}>
                  <option value="all">Tất cả</option>
                  {report.categories.map((c) => (
                    <option key={c.key} value={c.key}>
                      {c.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          </div>
          <div className="table-scroll">
            <table className="t" style={{ minWidth: 900 }}>
              <thead>
                <tr>
                  <th scope="col" style={{ width: "4%" }} className="center">Chọn</th>
                  <th scope="col" style={{ width: "17%" }}>Tên</th>
                  <th scope="col" style={{ width: "31%" }}>Đường dẫn</th>
                  <th scope="col" style={{ width: "12%" }}>Thể loại</th>
                  <th scope="col" style={{ width: "10%" }} className="right">Kích thước</th>
                  <th scope="col" style={{ width: "9%" }}>Ngày sửa</th>
                  <th scope="col" style={{ width: "17%" }}>Mức an toàn</th>
                </tr>
              </thead>
              <tbody>
                {files.map((f) => (
                  <tr key={f.path}>
                    <td className="center">
                      <input
                        type="checkbox"
                        aria-label={`Chọn ${f.name}`}
                        checked={picked.has(f.path)}
                        disabled={!canTrash(f)}
                        onChange={() => togglePick(f.path)}
                      />
                    </td>
                    <th scope="row" className="row-head break">{f.name}</th>
                    <td className="small break">
                      <button type="button" className="link-btn small left" title="Mở thư mục chứa" onClick={() => api.reveal(f.path).catch(() => {})}>
                        {f.path}
                      </button>
                    </td>
                    <td>{f.category_label}</td>
                    <td className="right strong nowrap">{bytes(f.size)}</td>
                    <td className="muted nowrap">{date(f.modified)}</td>
                    <td>
                      <SafetyBadge safety={f.safety} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {trashMsg && <p className="pad">{trashMsg}</p>}
          <p className="muted small pad">Bấm vào đường dẫn để mở thư mục chứa tệp. Tệp vùng cấm không chọn được.</p>
        </section>
      )}

      {trashOpen && (
        <TrashDialog
          items={pickedItems.map((f) => ({ path: f.path, size: f.size, safety: f.safety }))}
          onCancel={() => setTrashOpen(false)}
          onConfirm={doTrash}
        />
      )}

      <Duplicates target={target} />
    </div>
  );
}
