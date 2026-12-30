import { useEffect, useState } from "react";
import { api, AutoRun, DriveInfo, SystemInfo } from "../api";
import type { ScanState } from "../App";
import { LevelBadge } from "../components/Badge";
import { bytes, dateTime, pct } from "../format";

interface Props {
  drives: DriveInfo[];
  scan: ScanState;
  info: SystemInfo | null;
  onScan: () => void;
  onAnalyze: (mount: string) => void;
  onOpenCleanup: () => void;
  lowDiskGb: number;
}

export default function Overview({ drives, scan, info, onScan, onAnalyze, onOpenCleanup, lowDiskGb }: Props) {
  const r = scan.report;
  const [lastAuto, setLastAuto] = useState<AutoRun | null>(null);
  useEffect(() => {
    api
      .scheduleStatus()
      .then((s) => setLastAuto(s.last))
      .catch(() => {});
  }, []);
  const low = lowDiskGb > 0 ? drives.filter((d) => !d.removable && d.available < lowDiskGb * 1024 ** 3) : [];
  const total = r ? r.safe.size + r.review.size + r.danger.size : 0;
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Tổng quan</h1>
          <p className="muted">
            {scan.finishedAt
              ? `Lần quét gần nhất: ${scan.finishedAt.toLocaleTimeString("vi-VN")}.`
              : "Chưa quét lần nào trong phiên này."}
          </p>
        </div>
        <div className="row-gap">
          <button type="button" className="btn" onClick={() => drives[0] && onAnalyze(drives[0].mount)}>
            Phân tích ổ đĩa
          </button>
          <button type="button" className="btn btn-primary" onClick={onScan} disabled={scan.running}>
            {scan.running ? "Đang quét..." : "Quét nhanh"}
          </button>
        </div>
      </header>

      {low.length > 0 && (
        <section className="alert alert-warn" role="status">
          <span>
            Ổ sắp đầy: {low.map((d) => `${d.mount} còn ${bytes(d.available)}`).join(", ")} (ngưỡng {lowDiskGb} GB, đổi trong Cài đặt). Anh bấm Quét nhanh hoặc Phân tích ổ đĩa để tìm chỗ giải phóng.
          </span>
        </section>
      )}
      {lastAuto && (
        <p className="muted small">
          Dọn tự động gần nhất {dateTime(lastAuto.at)}: {lastAuto.message}
        </p>
      )}

      <section className="drive-grid" aria-label="Ổ đĩa">
        {drives.length === 0 && <div className="card muted">Đang đọc danh sách ổ đĩa...</div>}
        {drives.map((d) => {
          const used = d.total - d.available;
          const usedPct = d.total ? (used / d.total) * 100 : 0;
          return (
            <div className="card drive" key={d.mount}>
              <div className="drive-head">
                <strong>{d.mount}</strong>
                <span className="muted small">
                  {d.is_system ? "Ổ hệ thống" : d.removable ? "Ổ rời" : "Ổ dữ liệu"}, {d.file_system}
                </span>
              </div>
              <div className="meter" role="img" aria-label={`Đã dùng ${pct(used, d.total)}`}>
                <div className={usedPct > 85 ? "meter-fill warn" : "meter-fill"} style={{ width: `${usedPct}%` }} />
              </div>
              <div className="drive-foot small">
                <span>Trống {bytes(d.available)}</span>
                <span>Tổng {bytes(d.total)}</span>
              </div>
              <button type="button" className="link-btn small" onClick={() => onAnalyze(d.mount)}>
                Phân tích ổ này
              </button>
            </div>
          );
        })}
      </section>

      <section className="card">
        <span className="eyebrow">Rác tìm thấy ở lần quét gần nhất</span>
        {!r && !scan.running && (
          <p className="muted">Bấm Quét nhanh để tìm tệp tạm, cache và báo cáo lỗi trên máy. Lượt quét chỉ đọc, không xóa gì.</p>
        )}
        {scan.running && <p className="muted">Đang quét: {scan.progress?.rule_name ?? "chuẩn bị"}...</p>}
        {r && (
          <>
            <div className="big-number">{bytes(total)}</div>
            <div className="level-line">
              <LevelBadge level="safe" />
              <span>Cache, tệp tạm tự sinh lại.</span>
              <strong>{bytes(r.safe.size)}</strong>
            </div>
            <div className="level-line">
              <LevelBadge level="review" />
              <span>Nên xem trước khi dọn.</span>
              <strong>{bytes(r.review.size)}</strong>
            </div>
            <div className="level-line">
              <LevelBadge level="danger" />
              <span>Khóa ở chế độ thường.</span>
              <strong>{bytes(r.danger.size)}</strong>
            </div>
            <div className="card-foot">
              <span className="muted small">Lượt quét mất {Math.round(r.duration_ms / 100) / 10} giây.</span>
              <button type="button" className="btn btn-primary" onClick={onOpenCleanup}>
                Xem chi tiết
              </button>
            </div>
          </>
        )}
        {scan.error && <p className="error">{scan.error}</p>}
      </section>

      {info && !info.elevated && info.os === "windows" && (
        <section className="card notice">
          Một số mục (tệp tạm hệ thống, bộ đệm Windows Update) cần quyền quản trị mới đọc đủ. Anh vào trang Tác vụ hệ thống và bấm "Mở lại với
          quyền quản trị" để quét và dọn đủ.
        </section>
      )}
      {info && info.os === "macos" && info.full_disk_access === false && (
        <section className="card notice">
          PCGX Cleaner chưa có quyền Full Disk Access nên chưa đọc được cache của Mail, Safari và các app chạy trong sandbox. Anh vào trang Tác vụ
          hệ thống để xem cách bật.
        </section>
      )}
    </div>
  );
}
