import type { FileSafety, Level } from "../api";

const LEVEL_LABEL: Record<Level, string> = { safe: "An toàn", review: "Cần xem", danger: "Nguy hiểm" };

export function LevelBadge({ level }: { level: Level }) {
  return <span className={`badge badge-${level}`}>{LEVEL_LABEL[level]}</span>;
}

export function SafetyBadge({ safety }: { safety: FileSafety }) {
  switch (safety.kind) {
    case "protected":
      return (
        <div>
          <span className="badge badge-protected">Vùng cấm</span>
          <div className="sub">{safety.reason}</div>
        </div>
      );
    case "junk":
      return (
        <div>
          <LevelBadge level={safety.level} />
          <div className="sub">Rác: {safety.rule_name}</div>
        </div>
      );
    case "user_file":
      return (
        <div>
          <span className="badge badge-user">Tệp của anh</span>
          <div className="sub">Chỉ anh tự quyết</div>
        </div>
      );
    default:
      return (
        <div>
          <span className="badge badge-view">Chỉ xem</span>
          <div className="sub">Không có luật nào khớp</div>
        </div>
      );
  }
}

export { LEVEL_LABEL };
