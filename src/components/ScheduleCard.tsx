import { useEffect, useState } from "react";
import { api, Schedule, ScheduleStatus, Settings } from "../api";
import { dateTime } from "../format";

interface Props {
  settings: Settings;
  onSaved: (s: Settings) => void;
  save: (patch: Partial<Settings>) => Promise<void>;
}

const WEEKDAYS = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ nhật"];

export default function ScheduleCard({ settings, onSaved, save }: Props) {
  const [status, setStatus] = useState<ScheduleStatus | null>(null);
  const [draft, setDraft] = useState<Schedule>(settings.schedule);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.scheduleStatus().then(setStatus).catch(() => {});
  }, []);

  const apply = async (s: Schedule) => {
    setBusy(true);
    setError(null);
    try {
      const st = await api.setSchedule(s);
      setStatus(st);
      setDraft(s);
      onSaved(await api.settings());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const changed = JSON.stringify(draft) !== JSON.stringify(settings.schedule);
  const time = `${String(draft.hour).padStart(2, "0")}:${String(draft.minute).padStart(2, "0")}`;

  return (
    <section className="card">
      <h2>Lịch dọn tự động</h2>
      {status && !status.supported && <p className="muted small">Hệ điều hành này chưa hỗ trợ lịch dọn.</p>}
      <p className="muted small">
        Chỉ dọn nhóm An toàn đã kiểm chứng, bỏ tệp sửa trong 24 giờ gần nhất và cache của phần mềm đang chạy. Không bao giờ tự dọn nhóm Cần xem, Nguy hiểm, tác vụ hệ thống hay tệp trùng. Bỏ qua khi PCGX Cleaner đang mở, hoãn khi máy chạy pin dưới 40%. Chạy thử cũng áp dụng cho lịch.
      </p>
      <label className="option">
        <input
          type="checkbox"
          role="switch"
          checked={settings.schedule.enabled}
          disabled={busy || (status ? !status.supported : false)}
          onChange={(e) => apply({ ...draft, enabled: e.target.checked })}
        />
        <span>
          <strong>Bật lịch dọn</strong>
          <span className="muted">{settings.schedule.enabled ? (status?.description ?? "") : "Đang tắt"}</span>
        </span>
      </label>
      <div className="row-gap">
        <label className="field">
          Tần suất
          <select value={draft.freq} onChange={(e) => setDraft({ ...draft, freq: e.target.value as Schedule["freq"] })}>
            <option value="daily">Hằng ngày</option>
            <option value="weekly">Hằng tuần</option>
            <option value="monthly">Hằng tháng</option>
          </select>
        </label>
        {draft.freq === "weekly" && (
          <label className="field">
            Thứ
            <select value={draft.weekday} onChange={(e) => setDraft({ ...draft, weekday: Number(e.target.value) })}>
              {WEEKDAYS.map((w, i) => (
                <option key={w} value={i + 1}>
                  {w}
                </option>
              ))}
            </select>
          </label>
        )}
        {draft.freq === "monthly" && (
          <label className="field">
            Ngày
            <select value={draft.month_day} onChange={(e) => setDraft({ ...draft, month_day: Number(e.target.value) })}>
              {Array.from({ length: 28 }, (_, i) => i + 1).map((d) => (
                <option key={d} value={d}>
                  {d}
                </option>
              ))}
            </select>
          </label>
        )}
        <label className="field">
          Giờ
          <input
            type="time"
            value={time}
            onChange={(e) => {
              const [h, m] = e.target.value.split(":").map(Number);
              if (!Number.isNaN(h) && !Number.isNaN(m)) setDraft({ ...draft, hour: h, minute: m });
            }}
          />
        </label>
        {settings.schedule.enabled && changed && (
          <button type="button" className="btn btn-sm btn-primary" disabled={busy} onClick={() => apply({ ...draft, enabled: true })}>
            Lưu lịch
          </button>
        )}
      </div>
      {status?.installed === false && settings.schedule.enabled && (
        <p className="small warn-text">Không thấy tác vụ của lịch trong hệ điều hành. Anh tắt rồi bật lại lịch.</p>
      )}
      {status?.last && (
        <p className="small muted">
          Lần chạy gần nhất {dateTime(status.last.at)}: {status.last.message}
        </p>
      )}
      {error && <p className="small error">{error}</p>}

      <h3>Cảnh báo ổ sắp đầy</h3>
      <label className="field">
        Báo khi chỗ trống dưới
        <select value={settings.low_disk_gb} onChange={(e) => save({ low_disk_gb: Number(e.target.value) })}>
          <option value={0}>Tắt</option>
          {[5, 10, 20, 50, 100].map((g) => (
            <option key={g} value={g}>
              {g} GB
            </option>
          ))}
        </select>
      </label>
      <p className="muted small">App hiện cảnh báo ở trang Tổng quan. Khi lịch dọn bật, mỗi lượt chạy cũng báo bằng thông báo của hệ điều hành nếu có ổ dưới ngưỡng.</p>
    </section>
  );
}
