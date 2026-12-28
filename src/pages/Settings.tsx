import { useEffect, useState } from "react";
import { api, RuleSet, SystemInfo } from "../api";
import { LevelBadge } from "../components/Badge";

const GROUP_LABEL: Record<string, string> = { system: "Hệ thống", browser: "Trình duyệt", app: "Phần mềm", dev: "Lập trình" };

export default function Settings({ info }: { info: SystemInfo | null }) {
  const [rules, setRules] = useState<RuleSet | null>(null);
  useEffect(() => {
    api.rules().then(setRules).catch(() => {});
  }, []);
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Cài đặt</h1>
          <p className="muted">Bản 0.1 dùng cài đặt mặc định. Các lựa chọn cách xóa, số ngày cách ly, thư mục loại trừ sẽ có ở giai đoạn 2.</p>
        </div>
      </header>
      <section className="card">
        <h2>Thông tin</h2>
        <ul className="plain">
          <li>Phiên bản ứng dụng: {info?.app_version}</li>
          <li>Hệ điều hành: {info?.os === "windows" ? "Windows" : info?.os === "macos" ? "macOS" : info?.os}</li>
          <li>Quyền đang chạy: {info?.elevated ? "quản trị" : "người dùng thường"}</li>
          <li>Cách xóa cache An toàn (đã chốt): xóa hẳn ngay. Mục Cần xem và Nguy hiểm: cách ly 7 ngày.</li>
        </ul>
      </section>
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
