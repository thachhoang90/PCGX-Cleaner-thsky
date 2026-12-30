import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, RuleSet, Settings as SettingsT, SystemInfo } from "../api";
import { LevelBadge } from "../components/Badge";
import RulesUpdate from "../components/RulesUpdate";
import ScheduleCard from "../components/ScheduleCard";

const GROUP_LABEL: Record<string, string> = { system: "Hệ thống", browser: "Trình duyệt", app: "Phần mềm", dev: "Lập trình" };

interface Props {
  info: SystemInfo | null;
  settings: SettingsT | null;
  onSaved: (s: SettingsT) => void;
}

export default function Settings({ info, settings, onSaved }: Props) {
  const [rules, setRules] = useState<RuleSet | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api.rules().then(setRules).catch(() => {});
  }, []);

  const save = async (patch: Partial<SettingsT>) => {
    if (!settings) return;
    try {
      onSaved(await api.saveSettings({ ...settings, ...patch }));
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const addFolder = async () => {
    const picked = await open({ directory: true, multiple: false, title: "Chọn thư mục muốn giữ" });
    if (typeof picked === "string" && settings && !settings.keep_dirs.includes(picked)) {
      save({ keep_dirs: [...settings.keep_dirs, picked] });
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Cài đặt</h1>
          <p className="muted">Thay đổi được lưu ngay.</p>
        </div>
      </header>
      {error && <section className="card error">{error}</section>}
      {settings && (
        <div className="settings-grid">
          <section className="card">
            <h2>Cách xóa</h2>
            <label className="option">
              <input type="radio" name="safe" checked={settings.safe_action === "delete"} onChange={() => save({ safe_action: "delete" })} />
              <span>
                <strong>Cache An toàn: xóa hẳn ngay</strong>
                <span className="muted">Giải phóng dung lượng liền. Đây là lựa chọn anh đã chốt.</span>
              </span>
            </label>
            <label className="option">
              <input type="radio" name="safe" checked={settings.safe_action === "quarantine"} onChange={() => save({ safe_action: "quarantine" })} />
              <span>
                <strong>Cache An toàn: cách ly trước</strong>
                <span className="muted">Hoàn tác được, dung lượng chỉ được trả sau số ngày giữ.</span>
              </span>
            </label>
            <label className="field between">
              Số ngày giữ cách ly
              <select value={settings.quarantine_days} onChange={(e) => save({ quarantine_days: Number(e.target.value) })}>
                {[3, 7, 14, 30].map((d) => (
                  <option key={d} value={d}>
                    {d} ngày
                  </option>
                ))}
              </select>
            </label>
            <p className="muted small">Mục Cần xem và Nguy hiểm luôn được cách ly.</p>
          </section>

          <section className="card">
            <h2>Bảo vệ</h2>
            <label className="option">
              <input type="checkbox" role="switch" checked={settings.dry_run} onChange={(e) => save({ dry_run: e.target.checked })} />
              <span>
                <strong>Chạy thử</strong>
                <span className="muted">Chỉ báo cáo sẽ xóa gì, không xóa thật. Kết quả vẫn ghi vào Lịch sử.</span>
              </span>
            </label>
            <label className="option">
              <input type="checkbox" role="switch" checked={settings.expert_mode} onChange={(e) => save({ expert_mode: e.target.checked })} />
              <span>
                <strong>Chế độ chuyên gia</strong>
                <span className="muted">Cho chọn nhóm Nguy hiểm, kèm hộp thoại cảnh báo. Vùng cấm vẫn luôn bị chặn.</span>
              </span>
            </label>
            {info?.os === "windows" && (
              <label className="option">
                <input
                  type="checkbox"
                  role="switch"
                  checked={settings.delete_locked_on_reboot}
                  onChange={(e) => save({ delete_locked_on_reboot: e.target.checked })}
                />
                <span>
                  <strong>Xóa khi khởi động lại</strong>
                  <span className="muted">
                    Cache An toàn đang bị phần mềm khác giữ thì hẹn Windows xóa ở lần khởi động lại tới. Chỉ có tác dụng khi app chạy với quyền quản trị.
                  </span>
                </span>
              </label>
            )}
          </section>

          <ScheduleCard settings={settings} onSaved={onSaved} save={save} />

          <RulesUpdate settings={settings} onSaved={onSaved} save={save} />

          <section className="card">
            <h2>Thư mục muốn giữ</h2>
            <p className="muted small">App không quét và không xóa gì trong các thư mục này.</p>
            {settings.keep_dirs.length === 0 && <p className="muted small">Chưa có thư mục nào.</p>}
            {settings.keep_dirs.map((d) => (
              <div className="keep-row" key={d}>
                <code>{d}</code>
                <button type="button" className="btn btn-sm" onClick={() => save({ keep_dirs: settings.keep_dirs.filter((x) => x !== d) })}>
                  Bỏ
                </button>
              </div>
            ))}
            <div>
              <button type="button" className="btn btn-sm" onClick={addFolder}>
                Thêm thư mục
              </button>
            </div>
          </section>

          <section className="card">
            <h2>Thông tin</h2>
            <ul className="plain">
              <li>Phiên bản: {info?.app_version}</li>
              <li>Hệ điều hành: {info?.os === "windows" ? "Windows" : info?.os === "macos" ? "macOS" : info?.os}</li>
              <li>Quyền đang chạy: {info?.elevated ? "quản trị" : "người dùng thường"}</li>
              <li>Bộ luật: {info ? `${info.rules_count} luật, bản ${info.rules_version}` : ""}</li>
            </ul>
          </section>
        </div>
      )}

      {rules && (
        <section className="card table-card">
          <div className="table-head">
            <h2>Bộ luật đang dùng</h2>
            <span className="muted">
              {rules.rules.length} luật, bản {rules.version}
            </span>
          </div>
          <div className="table-scroll">
            <table className="t" style={{ minWidth: 820 }}>
              <thead>
                <tr>
                  <th scope="col" style={{ width: "28%" }}>Luật</th>
                  <th scope="col" style={{ width: "12%" }}>Nhóm</th>
                  <th scope="col" style={{ width: "12%" }}>Mức</th>
                  <th scope="col" style={{ width: "48%" }}>Thư mục</th>
                </tr>
              </thead>
              <tbody>
                {rules.rules.map((r) => (
                  <tr key={r.id}>
                    <th scope="row" className="row-head">
                      {r.name}
                      {r.needs_admin && <span className="tag">Admin</span>}
                      {r.uncertain && <span className="tag tag-warn">Cần kiểm chứng</span>}
                    </th>
                    <td>{GROUP_LABEL[r.group] ?? r.group}</td>
                    <td>
                      <LevelBadge level={r.level} />
                    </td>
                    <td className="small break">
                      {r.paths.map((p) => (
                        <div key={p}>
                          <code>{p}</code>
                        </div>
                      ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
