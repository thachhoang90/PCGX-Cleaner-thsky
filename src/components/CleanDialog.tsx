import { useMemo, useState } from "react";
import type { CleanRequest, GroupResult, Settings, SystemInfo } from "../api";
import { LevelBadge } from "./Badge";
import { bytes } from "../format";

interface Props {
  groups: GroupResult[];
  settings: Settings;
  info: SystemInfo | null;
  onCancel: () => void;
  onConfirm: (req: CleanRequest) => void;
}

export default function CleanDialog({ groups, settings, info, onCancel, onConfirm }: Props) {
  const danger = groups.filter((g) => g.base_level === "danger");
  const running = groups.filter((g) => g.owner_running.length > 0);
  const admin = groups.filter((g) => g.needs_admin);
  const [ack, setAck] = useState<Set<string>>(new Set());
  const [allowRunning, setAllowRunning] = useState<Set<string>>(new Set());

  const included = useMemo(
    () =>
      groups.filter(
        (g) => (g.base_level !== "danger" || ack.has(g.rule_id)) && (g.owner_running.length === 0 || allowRunning.has(g.rule_id)),
      ),
    [groups, ack, allowRunning],
  );
  const deleteGroups = included.filter((g) => g.level === "safe" && settings.safe_action === "delete");
  const quarantineGroups = included.filter((g) => !(g.level === "safe" && settings.safe_action === "delete"));
  const sum = (gs: GroupResult[]) => gs.reduce((a, g) => a + g.size, 0);
  const total = sum(included);

  const toggle = (set: Set<string>, setter: (s: Set<string>) => void, id: string) => {
    const n = new Set(set);
    n.has(id) ? n.delete(id) : n.add(id);
    setter(n);
  };

  return (
    <div className="modal-backdrop" role="presentation">
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="clean-title">
        <div>
          <h1 id="clean-title">{settings.dry_run ? `Chạy thử dọn ${bytes(total)}` : `Xác nhận dọn ${bytes(total)}`}</h1>
          <p className="muted">
            {settings.dry_run
              ? "Chế độ Chạy thử đang bật: app chỉ ghi lại sẽ dọn những gì, không xóa tệp nào."
              : "App sẽ quét lại và kiểm tra từng tệp ngay trước khi xóa. Tệp đang mở được bỏ qua."}
          </p>
        </div>
        <div className="table-scroll bordered">
          <table className="t">
            <thead>
              <tr>
                <th scope="col" style={{ width: "40%" }}>Nhóm</th>
                <th scope="col" style={{ width: "42%" }}>Cách xử lý</th>
                <th scope="col" style={{ width: "18%" }} className="right">Dung lượng</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row" className="row-head">{deleteGroups.length} nhóm cache an toàn</th>
                <td className="muted">Xóa hẳn, không hoàn tác được</td>
                <td className="right strong">{bytes(sum(deleteGroups))}</td>
              </tr>
              <tr>
                <th scope="row" className="row-head">{quarantineGroups.length} nhóm còn lại</th>
                <td className="muted">Cách ly {settings.quarantine_days} ngày, khôi phục được trong Lịch sử</td>
                <td className="right strong">{bytes(sum(quarantineGroups))}</td>
              </tr>
            </tbody>
          </table>
        </div>

        {danger.map((g) => (
          <section className="alert alert-danger" key={g.rule_id}>
            <div className="row-gap">
              <LevelBadge level="danger" />
              <strong>{g.name}</strong>
              <span className="muted">{bytes(g.size)}</span>
            </div>
            <span>{g.description} Mục nguy hiểm luôn được cách ly, không xóa hẳn.</span>
            <label className="check">
              <input type="checkbox" checked={ack.has(g.rule_id)} onChange={() => toggle(ack, setAck, g.rule_id)} />
              Tôi hiểu, vẫn dọn nhóm này
            </label>
          </section>
        ))}

        {running.map((g) => (
          <section className="alert alert-warn" key={g.rule_id}>
            <div className="row-gap">
              <LevelBadge level="review" />
              <strong>{g.owner_running.join(", ")} đang chạy</strong>
            </div>
            <span>
              Nhóm "{g.name}" đang được phần mềm này dùng. Anh đóng phần mềm rồi quét lại để dọn hết, hoặc tích ô dưới để dọn phần không bị khóa
              (phần này sẽ được cách ly).
            </span>
            <label className="check">
              <input type="checkbox" checked={allowRunning.has(g.rule_id)} onChange={() => toggle(allowRunning, setAllowRunning, g.rule_id)} />
              Dọn phần không bị khóa
            </label>
          </section>
        ))}

        {admin.length > 0 && !info?.elevated && (
          <p className="muted small">
            {admin.map((g) => g.name).join(", ")} cần quyền quản trị. Tệp không đủ quyền sẽ được bỏ qua; muốn dọn đủ, anh mở app bằng "Run as
            administrator".
          </p>
        )}

        <div className="modal-actions">
          <button type="button" className="btn" onClick={onCancel}>
            Hủy
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={included.length === 0}
            onClick={() =>
              onConfirm({ rule_ids: included.map((g) => g.rule_id), allow_running: [...allowRunning], danger_ack: [...ack] })
            }
          >
            {settings.dry_run ? "Chạy thử" : `Dọn ${bytes(total)}`}
          </button>
        </div>
      </div>
    </div>
  );
}
