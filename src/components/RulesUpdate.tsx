import { useEffect, useState } from "react";
import { api, RulesInfo, Settings } from "../api";
import { dateTime } from "../format";
import { checkRules, RulesCheck } from "../rulesUpdate";

interface Props {
  settings: Settings;
  onSaved: (s: Settings) => void;
  save: (patch: Partial<Settings>) => void;
}

export default function RulesUpdate({ settings, onSaved, save }: Props) {
  const [info, setInfo] = useState<RulesInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<RulesCheck | null>(null);

  const load = () => api.rulesInfo().then(setInfo).catch(() => {});
  useEffect(() => {
    load();
  }, []);

  const check = async () => {
    setBusy(true);
    try {
      const r = await checkRules(settings);
      setResult(r.result);
      if (r.settings) onSaved(r.settings);
      load();
    } finally {
      setBusy(false);
    }
  };

  const reset = async () => {
    await api.resetRules();
    setResult(null);
    load();
  };

  return (
    <section className="card">
      <h2>Bộ luật</h2>
      {info && (
        <p className="small">
          Đang dùng bản {info.version}, {info.count} luật ({info.source === "downloaded" ? "đã cập nhật qua mạng" : "đi kèm app"}).
          {info.source === "downloaded" && ` Bản đi kèm app: ${info.builtin_version}.`}
        </p>
      )}
      {info && !info.can_update && (
        <p className="muted small">
          Cập nhật bộ luật chưa bật: bản app này chưa có khóa kiểm chữ ký. Khi kho có khóa, bản app đóng gói sau đó sẽ tự nhận bộ luật mới.
        </p>
      )}
      <label className="option">
        <input
          type="checkbox"
          role="switch"
          checked={settings.auto_update_rules}
          disabled={!info?.can_update}
          onChange={(e) => save({ auto_update_rules: e.target.checked })}
        />
        <span>
          <strong>Tự kiểm tra bộ luật mới</strong>
          <span className="muted">Mỗi ngày một lần khi mở app. Chỉ nhận bộ luật có chữ ký đúng; vùng cấm không bao giờ thay đổi qua mạng.</span>
        </span>
      </label>
      {settings.rules_last_check > 0 && <p className="muted small">Lần kiểm tra gần nhất: {dateTime(settings.rules_last_check)}</p>}
      {result && (
        <p className={`small ${result.kind === "error" ? "warn-text" : ""}`} role="status">
          {result.kind === "updated" ? `Đã cập nhật lên bộ luật ${result.version}. Lần quét sau sẽ dùng bộ luật mới.` : result.message}
        </p>
      )}
      <div className="row-gap">
        <button type="button" className="btn" onClick={check} disabled={busy || !info?.can_update}>
          {busy ? "Đang kiểm tra..." : "Kiểm tra ngay"}
        </button>
        {info?.source === "downloaded" && (
          <button type="button" className="btn" onClick={reset}>
            Dùng lại bộ luật đi kèm
          </button>
        )}
      </div>
    </section>
  );
}
