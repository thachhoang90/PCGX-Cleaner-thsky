import { useEffect, useMemo, useState } from "react";
import { api, CleanProgress, CleanReport, CleanRequest, GroupResult, Level, Settings, SystemInfo } from "../api";
import type { ScanState } from "../App";
import { LevelBadge } from "../components/Badge";
import CleanDialog from "../components/CleanDialog";
import PathCrumbs, { relativeTo } from "../components/PathCrumbs";
import { useJobReporter } from "../jobs";
import OldInstallers from "../components/OldInstallers";
import ProjectPreviews from "../components/ProjectPreviews";
import RecycleBins from "../components/RecycleBins";
import { bytes, date, num } from "../format";

const GROUP_LABEL: Record<string, string> = {
  system: "Hệ thống",
  browser: "Trình duyệt",
  app: "Phần mềm",
  dev: "Công cụ lập trình",
};
const GROUP_ORDER = ["system", "browser", "app", "dev"];

interface Props {
  scan: ScanState;
  info: SystemInfo | null;
  settings: Settings | null;
  onScan: () => void;
  onOpenApps?: () => void;
}

/** Nhóm có được chọn để dọn không (theo mức và cài đặt). */
function selectable(g: GroupResult, settings: Settings | null): boolean {
  if (g.clean_disabled || g.size === 0) return false;
  if (g.base_level === "danger") return !!settings?.expert_mode;
  return true;
}

export default function Cleanup({ scan, onScan, info, settings, onOpenApps }: Props) {
  const r = scan.report;
  const [filter, setFilter] = useState<Level | "all">("all");
  const [choice, setChoice] = useState<Map<string, boolean>>(new Map());
  const [open, setOpen] = useState<string | null>(null);
  const [dialog, setDialog] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [cleanProgress, setCleanProgress] = useState<CleanProgress | null>(null);
  const [result, setResult] = useState<CleanReport | null>(null);
  const [cleanError, setCleanError] = useState<string | null>(null);
  const reportJob = useJobReporter();

  useEffect(() => {
    setChoice(new Map());
  }, [r]);

  useEffect(() => {
    const un = api.onCleanProgress(setCleanProgress);
    return () => {
      un.then((f) => f());
    };
  }, []);

  const isChecked = (g: GroupResult) => {
    if (!selectable(g, settings)) return false;
    const c = choice.get(g.rule_id);
    return c ?? g.level === "safe";
  };

  const toggle = (g: GroupResult) => {
    const n = new Map(choice);
    n.set(g.rule_id, !isChecked(g));
    setChoice(n);
  };

  const runClean = async (req: CleanRequest) => {
    setDialog(false);
    setCleaning(true);
    reportJob("clean", { label: "Dọn rác", page: "cleanup" });
    setCleanError(null);
    setResult(null);
    try {
      const rep = await api.clean(req);
      setResult(rep);
      if (!rep.dry_run) onScan();
    } catch (e) {
      setCleanError(String(e));
    } finally {
      setCleaning(false);
      reportJob("clean", null);
      setCleanProgress(null);
    }
  };

  const groups = useMemo(() => (r ? r.groups.filter((g) => filter === "all" || g.level === filter) : []), [r, filter]);
  const selected = r ? r.groups.filter(isChecked).reduce((a, g) => a + g.size, 0) : 0;
  const total = r ? r.safe.size + r.review.size + r.danger.size : 0;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Kết quả dọn rác</h1>
          <p className="muted">
            Nhóm theo nguồn, mỗi mục có mức an toàn. Cache An toàn {settings?.safe_action === "quarantine" ? "được cách ly" : "được xóa hẳn"}, mục còn lại
            được cách ly {settings?.quarantine_days ?? 7} ngày.{settings?.dry_run ? " Đang bật Chạy thử: không xóa gì." : ""}
          </p>
        </div>
        <div className="row-gap">
          {r && (
            <span>
              Đã chọn <strong>{bytes(selected)}</strong> trong {bytes(total)}
            </span>
          )}
          <button type="button" className="btn" onClick={onScan} disabled={scan.running || cleaning}>
            {scan.running ? "Đang quét..." : r ? "Quét lại" : "Quét nhanh"}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!r || selected === 0 || scan.running || cleaning || !settings}
            onClick={() => setDialog(true)}
          >
            {cleaning ? "Đang dọn..." : settings?.dry_run ? `Chạy thử ${bytes(selected)}` : `Dọn ${bytes(selected)}`}
          </button>
        </div>
      </header>

      {scan.running && (
        <section className="card">
          <div className="progress-label">
            Đang quét {scan.progress ? `${scan.progress.index + 1}/${scan.progress.total}: ${scan.progress.rule_name}` : "..."}
          </div>
          <div className="meter">
            <div
              className="meter-fill"
              style={{ width: scan.progress ? `${((scan.progress.index + 1) / scan.progress.total) * 100}%` : "3%" }}
            />
          </div>
          <button type="button" className="link-btn small" onClick={() => api.cancel()}>
            Dừng
          </button>
        </section>
      )}
      {cleaning && (
        <section className="card">
          <div className="progress-label">
            Đang dọn {cleanProgress ? `${cleanProgress.index + 1}/${cleanProgress.total}: ${cleanProgress.rule_name}` : "..."}
          </div>
          <div className="meter">
            <div className="meter-fill" style={{ width: cleanProgress ? `${((cleanProgress.index + 1) / cleanProgress.total) * 100}%` : "3%" }} />
          </div>
        </section>
      )}
      {result && <CleanResult rep={result} />}
      {cleanError && <section className="card error">{cleanError}</section>}
      {scan.error && <section className="card error">{scan.error}</section>}
      {!r && !scan.running && <section className="card muted">Chưa có kết quả. Bấm Quét nhanh để bắt đầu.</section>}

      {r && (
        <>
          <div className="chips" role="group" aria-label="Lọc theo mức">
            {(
              [
                ["all", `Tất cả ${bytes(total)}`],
                ["safe", `An toàn ${bytes(r.safe.size)}`],
                ["review", `Cần xem ${bytes(r.review.size)}`],
                ["danger", `Nguy hiểm ${bytes(r.danger.size)}`],
              ] as const
            ).map(([k, label]) => (
              <button key={k} type="button" className={`chip${filter === k ? " on" : ""}`} aria-pressed={filter === k} onClick={() => setFilter(k)}>
                {label}
              </button>
            ))}
          </div>

          {GROUP_ORDER.map((gk) => {
            const items = groups.filter((g) => g.group === gk);
            if (items.length === 0) return null;
            const sum = items.reduce((a, g) => a + g.size, 0);
            return (
              <section className="card table-card" key={gk}>
                <div className="table-head">
                  <h2>{GROUP_LABEL[gk] ?? gk}</h2>
                  <span className="muted">{bytes(sum)}</span>
                </div>
                <div className="table-scroll">
                  <table className="t">
                    <thead>
                      <tr>
                        <th scope="col" style={{ width: "6%" }} className="center">Chọn</th>
                        <th scope="col" style={{ width: "30%" }}>Mục</th>
                        <th scope="col" style={{ width: "40%" }}>Mô tả</th>
                        <th scope="col" style={{ width: "12%" }}>Mức</th>
                        <th scope="col" style={{ width: "12%" }} className="right">Dung lượng</th>
                      </tr>
                    </thead>
                    <tbody>
                      {items.map((g) => (
                        <GroupRow
                          key={g.rule_id}
                          g={g}
                          checked={isChecked(g)}
                          canSelect={selectable(g, settings)}
                          onToggle={() => toggle(g)}
                          open={open === g.rule_id}
                          onOpen={() => setOpen(open === g.rule_id ? null : g.rule_id)}
                          onOpenApps={onOpenApps}
                        />
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            );
          })}
          {dialog && settings && (
            <CleanDialog
              groups={r.groups.filter(isChecked)}
              settings={settings}
              info={info}
              onCancel={() => setDialog(false)}
              onConfirm={runClean}
            />
          )}
          <p className="muted small">
            Lượt quét mất {Math.round(r.duration_ms / 100) / 10} giây, bộ luật bản {r.rules_version}. Các thư mục không tìm thấy trên máy không được liệt kê.
          </p>
        </>
      )}
      <ProjectPreviews settings={settings} />
      <OldInstallers settings={settings} />
      <RecycleBins settings={settings} />
    </div>
  );
}

function CleanResult({ rep }: { rep: CleanReport }) {
  const skipped = rep.groups.filter((g) => g.skipped_reason);
  return (
    <section className="card result">
      <h2>
        {rep.dry_run
          ? `Chạy thử xong: sẽ dọn được ${bytes(rep.deleted_size + rep.quarantined_size)}`
          : `Đã dọn ${bytes(rep.deleted_size + rep.quarantined_size)}`}
      </h2>
      <ul className="plain">
        <li>
          {rep.dry_run ? "Sẽ xóa hẳn" : "Đã xóa hẳn"}: {num(rep.deleted_count)} tệp, {bytes(rep.deleted_size)}
        </li>
        <li>
          {rep.dry_run ? "Sẽ cách ly" : "Đã cách ly"}: {num(rep.quarantined_count)} tệp, {bytes(rep.quarantined_size)}
          {!rep.dry_run && rep.quarantined_count > 0 && " (khôi phục được trong Lịch sử và hoàn tác)"}
        </li>
        {rep.reboot_count > 0 && (
          <li>
            Hẹn xóa khi khởi động lại: {num(rep.reboot_count)} tệp đang bị khóa, {bytes(rep.reboot_size)}.
          </li>
        )}
        {rep.locked > 0 && <li>Bỏ qua {num(rep.locked)} tệp đang được phần mềm khác mở hoặc thiếu quyền.</li>}
        {rep.failed > 0 && <li>Bỏ qua {num(rep.failed)} tệp đã thay đổi trong lúc dọn hoặc không xử lý được.</li>}
        {skipped.map((g) => (
          <li key={g.rule_id}>
            {g.name}: {g.skipped_reason}
          </li>
        ))}
        {rep.cancelled && <li>Anh đã bấm dừng giữa chừng.</li>}
        {rep.journal_error && <li className="error">{rep.journal_error}</li>}
      </ul>
    </section>
  );
}

function GroupRow({
  g,
  checked,
  canSelect,
  onToggle,
  open,
  onOpen,
  onOpenApps,
}: {
  g: GroupResult;
  checked: boolean;
  canSelect: boolean;
  onToggle: () => void;
  open: boolean;
  onOpen: () => void;
  onOpenApps?: () => void;
}) {
  return (
    <>
      <tr>
        <td className="center">
          <input type="checkbox" aria-label={`Chọn ${g.name}`} checked={checked} disabled={!canSelect} onChange={onToggle} />
        </td>
        <th scope="row" className="row-head">
          <button type="button" className="link-btn strong expander" aria-expanded={open} onClick={onOpen}>
            <span className="chev" aria-hidden="true">{open ? "▾" : "▸"}</span> {g.name}
          </button>
          {g.needs_admin && <span className="tag">Admin</span>}
          {g.uncertain && <span className="tag tag-warn">Cần kiểm chứng</span>}
          {g.paths.length > 0 && (
            <div className="sub location">
              <PathCrumbs path={g.paths[0]} compact />
              {g.paths.length > 1 && <span className="muted"> và {num(g.paths.length - 1)} thư mục khác</span>}
            </div>
          )}
          {g.owner_running.length > 0 && (
            <div className="sub warn-text">
              {g.owner_running.join(", ")} đang chạy
              {onOpenApps && (
                <>
                  {" "}
                  <button type="button" className="link-btn small" onClick={onOpenApps}>
                    Đóng ở trang Ứng dụng chạy ngầm
                  </button>
                </>
              )}
            </div>
          )}
          {g.clean_disabled && <div className="sub">{g.clean_disabled}</div>}
          {g.base_level === "danger" && !canSelect && !g.clean_disabled && <div className="sub">Bật chế độ chuyên gia trong Cài đặt để chọn</div>}
        </th>
        <td className="muted">{g.description}</td>
        <td>
          <LevelBadge level={g.level} />
        </td>
        <td className="right strong nowrap">
          {bytes(g.size)}
          <div className="sub">{num(g.file_count)} tệp</div>
        </td>
      </tr>
      {open && (
        <tr className="detail">
          <td />
          <td colSpan={4}>
            <div className="detail-box">
              {g.notes.map((n, i) => (
                <p key={i} className="note">
                  {n}
                </p>
              ))}
              <div className="detail-cols">
                <div>
                  <h3>Vị trí trên máy ({num(g.paths.length)} thư mục)</h3>
                  <p className="muted small">Bấm vào một đoạn để mở đúng thư mục đó trong {navigator.userAgent.includes("Mac") ? "Finder" : "Explorer"}.</p>
                  {g.paths.map((p) => (
                    <div key={p} className="path-line">
                      <span className="folder-ico" aria-hidden="true">▣</span>
                      <PathCrumbs path={p} />
                      <button type="button" className="btn btn-sm" onClick={() => api.openDir(p).catch(() => {})}>
                        Mở thư mục
                      </button>
                    </div>
                  ))}
                </div>
                <div>
                  <h3>Không tính vào dung lượng</h3>
                  <ul className="plain">
                    <li>Tệp mới hơn giới hạn tuổi: {num(g.skipped_recent.count)} ({bytes(g.skipped_recent.size)})</li>
                    <li>Tệp tài liệu lẫn vào: {num(g.skipped_documents.count)} ({bytes(g.skipped_documents.size)})</li>
                    <li>Tệp vùng cấm: {num(g.skipped_protected.count)} ({bytes(g.skipped_protected.size)})</li>
                    <li>Liên kết, tệp chỉ có trên đám mây: {num(g.skipped_links)}</li>
                    <li>Không đọc được (thiếu quyền): {num(g.access_errors)}</li>
                  </ul>
                </div>
              </div>
              {g.top_files.length > 0 && (
                <>
                  <h3>Tệp lớn nhất trong nhóm</h3>
                  <table className="file-table">
                    <thead>
                      <tr>
                        <th scope="col">Tệp (tính từ thư mục của mục)</th>
                        <th scope="col" className="right">Dung lượng</th>
                        <th scope="col">Sửa lần cuối</th>
                        <th scope="col" />
                      </tr>
                    </thead>
                    <tbody>
                      {g.top_files.map((f) => {
                        const root = g.paths.find((p) => f.path.toLowerCase().startsWith(p.toLowerCase())) ?? "";
                        return (
                          <tr key={f.path}>
                            <td className="break" title={f.path}>
                              <code>{root ? relativeTo(root, f.path) : f.path}</code>
                            </td>
                            <td className="right nowrap">{bytes(f.size)}</td>
                            <td className="muted nowrap">{date(f.modified)}</td>
                            <td>
                              <button type="button" className="link-btn small" onClick={() => api.reveal(f.path).catch(() => {})}>
                                Mở vị trí
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </>
              )}
            </div>
          </td>
        </tr>
      )}
    </>
  );
}
