import { useEffect, useState } from "react";
import { api, DupProgress, DupReport } from "../api";
import { bytes, date, num } from "../format";
import TrashDialog, { TrashItem } from "./TrashDialog";
import { useJobReporter } from "../jobs";

const STAGE: Record<DupProgress["stage"], string> = {
  liet_ke: "Đang liệt kê tệp",
  so_sanh_nhanh: "Đang so nhanh phần đầu và cuối tệp",
  so_sanh_day_du: "Đang so toàn bộ nội dung",
};

export default function Duplicates({ target }: { target: string | null }) {
  const [minMb, setMinMb] = useState(10);
  const [report, setReport] = useState<DupReport | null>(null);
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<DupProgress | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [dialog, setDialog] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const reportJob = useJobReporter();

  useEffect(() => {
    const un = api.onDupesProgress(setProgress);
    return () => {
      un.then((f) => f());
    };
  }, []);

  const start = async () => {
    if (!target) return;
    setRunning(true);
    reportJob("dupes", { label: `Tìm tệp trùng trên ${target}`, page: "analyzer" });
    setMessage(null);
    setSelected(new Set());
    try {
      setReport(await api.duplicates(target, minMb));
    } catch (e) {
      setMessage(String(e));
    } finally {
      setRunning(false);
      setProgress(null);
      reportJob("dupes", null);
    }
  };

  const toggle = (path: string, groupPaths: string[]) => {
    const n = new Set(selected);
    if (n.has(path)) {
      n.delete(path);
    } else {
      // Luôn giữ ít nhất một bản trong mỗi nhóm.
      const chosen = groupPaths.filter((p) => n.has(p)).length;
      if (chosen >= groupPaths.length - 1) return;
      n.add(path);
    }
    setSelected(n);
  };

  const keepFirst = () => {
    if (!report) return;
    const n = new Set<string>();
    for (const g of report.groups) g.files.slice(1).forEach((f) => n.add(f.path));
    setSelected(n);
  };

  const items: TrashItem[] = report
    ? report.groups.flatMap((g) => g.files.filter((f) => selected.has(f.path)).map((f) => ({ path: f.path, size: f.size })))
    : [];

  const doTrash = async () => {
    setDialog(false);
    try {
      const r = await api.trash(items.map((i) => i.path));
      const gone = new Set(items.map((i) => i.path).filter((p) => !r.refused.some((x) => x.path === p)));
      setMessage(
        `Đã chuyển ${num(r.trashed)} tệp, ${bytes(r.trashed_size)} vào thùng rác.` +
          (r.refused.length ? ` ${num(r.refused.length)} tệp bị từ chối: ${r.refused.slice(0, 3).map((x) => x.reason).join("; ")}` : ""),
      );
      setSelected(new Set());
      setReport((rep) =>
        rep
          ? {
              ...rep,
              groups: rep.groups
                .map((g) => ({ ...g, files: g.files.filter((f) => !gone.has(f.path)) }))
                .filter((g) => g.files.length > 1),
            }
          : rep,
      );
    } catch (e) {
      setMessage(String(e));
    }
  };

  return (
    <section className="card table-card">
      <div className="table-head">
        <div>
          <h2>Tệp trùng nội dung</h2>
          <span className="muted small">So từng byte qua mã băm. Tệp vùng cấm không được đưa vào.</span>
        </div>
        <div className="row-gap">
          <label className="field">
            Chỉ tệp từ
            <select value={minMb} onChange={(e) => setMinMb(Number(e.target.value))}>
              {[1, 10, 50, 100].map((m) => (
                <option key={m} value={m}>
                  {m} MB
                </option>
              ))}
            </select>
          </label>
          {running && (
            <button type="button" className="btn" onClick={() => api.cancel()}>
              Dừng
            </button>
          )}
          <button type="button" className="btn btn-primary" onClick={start} disabled={!target || running}>
            {running ? "Đang tìm..." : report ? "Tìm lại" : "Tìm tệp trùng"}
          </button>
        </div>
      </div>
      {running && (
        <p className="muted small pad">
          {progress ? `${STAGE[progress.stage]}: ${num(progress.done)}${progress.total ? `/${num(progress.total)}` : ""}` : "Đang bắt đầu..."}
        </p>
      )}
      {message && <p className="pad">{message}</p>}
      {report && !running && (
        <>
          <div className="row-between pad">
            <span>
              {report.groups.length === 0
                ? "Không thấy tệp trùng."
                : `${num(report.groups.length)} nhóm trùng, lấy lại được tối đa ${bytes(report.wasted)} nếu mỗi nhóm giữ một bản.`}
              {report.cancelled && " Đã dừng giữa chừng nên kết quả chưa đủ."}
            </span>
            {report.groups.length > 0 && (
              <div className="row-gap">
                <button type="button" className="btn btn-sm" onClick={keepFirst}>
                  Chọn mọi bản trừ bản đầu
                </button>
                <button type="button" className="btn btn-sm btn-primary" disabled={selected.size === 0} onClick={() => setDialog(true)}>
                  Chuyển {num(selected.size)} tệp vào thùng rác
                </button>
              </div>
            )}
          </div>
          <div className="dup-list">
            {report.groups.slice(0, 200).map((g) => {
              const paths = g.files.map((f) => f.path);
              return (
                <div className="dup-group" key={g.id}>
                  <div className="dup-head">
                    <strong>{g.files.length} bản, mỗi bản {bytes(g.size)}</strong>
                    <span className="muted small">thừa {bytes(g.wasted)}</span>
                  </div>
                  {g.files.map((f) => (
                    <label className="dup-row" key={f.path}>
                      <input type="checkbox" checked={selected.has(f.path)} onChange={() => toggle(f.path, paths)} />
                      <code>{f.path}</code>
                      <span className="muted small nowrap">{date(f.modified)}</span>
                    </label>
                  ))}
                </div>
              );
            })}
            {report.groups.length > 200 && <p className="muted small">Đang hiện 200 nhóm lớn nhất.</p>}
          </div>
        </>
      )}
      {dialog && <TrashDialog items={items} onCancel={() => setDialog(false)} onConfirm={doTrash} />}
    </section>
  );
}
