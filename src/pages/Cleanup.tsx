import { useMemo, useState } from "react";
import { api, GroupResult, Level, SystemInfo } from "../api";
import type { ScanState } from "../App";
import { LevelBadge } from "../components/Badge";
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
  onScan: () => void;
}

export default function Cleanup({ scan, onScan }: Props) {
  const r = scan.report;
  const [filter, setFilter] = useState<Level | "all">("all");
  const [unchecked, setUnchecked] = useState<Set<string>>(new Set());
  const [checkedReview, setCheckedReview] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<string | null>(null);

  const isChecked = (g: GroupResult) =>
    g.level === "safe" ? !unchecked.has(g.rule_id) : g.level === "review" ? checkedReview.has(g.rule_id) : false;

  const toggle = (g: GroupResult) => {
    if (g.level === "safe") {
      const n = new Set(unchecked);
      n.has(g.rule_id) ? n.delete(g.rule_id) : n.add(g.rule_id);
      setUnchecked(n);
    } else if (g.level === "review") {
      const n = new Set(checkedReview);
      n.has(g.rule_id) ? n.delete(g.rule_id) : n.add(g.rule_id);
      setCheckedReview(n);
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
          <p className="muted">Nhóm theo nguồn, mỗi mục có mức an toàn. Bản 0.1 chỉ quét để anh kiểm tra số liệu, chưa xóa.</p>
        </div>
        <div className="row-gap">
          {r && (
            <span>
              Đã chọn <strong>{bytes(selected)}</strong> trong {bytes(total)}
            </span>
          )}
          <button type="button" className="btn" onClick={onScan} disabled={scan.running}>
            {scan.running ? "Đang quét..." : r ? "Quét lại" : "Quét nhanh"}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled
            title="Chức năng dọn sẽ có ở giai đoạn 2, sau khi anh kiểm tra số liệu quét trên máy thật."
          >
            Dọn {bytes(selected)}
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
                          onToggle={() => toggle(g)}
                          open={open === g.rule_id}
                          onOpen={() => setOpen(open === g.rule_id ? null : g.rule_id)}
                        />
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            );
          })}
          <p className="muted small">
            Lượt quét mất {Math.round(r.duration_ms / 100) / 10} giây, bộ luật bản {r.rules_version}. Các thư mục không tìm thấy trên máy không được liệt kê.
          </p>
        </>
      )}
    </div>
  );
}

function GroupRow({ g, checked, onToggle, open, onOpen }: { g: GroupResult; checked: boolean; onToggle: () => void; open: boolean; onOpen: () => void }) {
  return (
    <>
      <tr>
        <td className="center">
          <input type="checkbox" aria-label={`Chọn ${g.name}`} checked={checked} disabled={g.level === "danger"} onChange={onToggle} />
        </td>
        <th scope="row" className="row-head">
          <button type="button" className="link-btn strong" aria-expanded={open} onClick={onOpen}>
            {g.name}
          </button>
          {g.needs_admin && <span className="tag">Admin</span>}
          {g.uncertain && <span className="tag tag-warn">Cần kiểm chứng</span>}
          {g.owner_running.length > 0 && <div className="sub warn-text">{g.owner_running.join(", ")} đang chạy</div>}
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
                  <h3>Thư mục</h3>
                  {g.paths.map((p) => (
                    <div key={p} className="path-line">
                      <code>{p}</code>
                      <button type="button" className="link-btn small" onClick={() => api.reveal(p).catch(() => {})}>
                        Mở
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
                  <ul className="plain files">
                    {g.top_files.map((f) => (
                      <li key={f.path}>
                        <code>{f.path}</code> <span className="muted">{bytes(f.size)}, {date(f.modified)}</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </div>
          </td>
        </tr>
      )}
    </>
  );
}
