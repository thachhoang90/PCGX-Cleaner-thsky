import { api, Settings } from "./api";

export type RulesCheck =
  | { kind: "updated"; version: string }
  | { kind: "latest"; message: string }
  | { kind: "unavailable"; message: string }
  | { kind: "error"; message: string };

/**
 * Tải bộ luật và chữ ký từ kho, giao cho lõi kiểm. Lõi tự từ chối nếu chữ ký không khớp,
 * phiên bản không mới hơn hoặc có luật trỏ vào vùng cấm.
 */
export async function checkRules(settings: Settings | null): Promise<{ result: RulesCheck; settings: Settings | null }> {
  const info = await api.rulesInfo();
  if (!info.can_update) {
    return { result: { kind: "unavailable", message: "Bản app này chưa có khóa kiểm chữ ký nên chưa nhận bộ luật tải về." }, settings };
  }
  let result: RulesCheck;
  try {
    const [jr, sr] = await Promise.all([fetch(info.json_url, { cache: "no-store" }), fetch(info.sig_url, { cache: "no-store" })]);
    if (jr.status === 404 || sr.status === 404) {
      result = { kind: "latest", message: "Trên kho chưa có bộ luật đã ký." };
    } else if (!jr.ok || !sr.ok) {
      result = { kind: "error", message: `Máy chủ trả lỗi ${jr.ok ? sr.status : jr.status}.` };
    } else {
      const [json, sig] = await Promise.all([jr.text(), sr.text()]);
      try {
        result = { kind: "updated", version: await api.applyRulesUpdate(json, sig) };
      } catch (e) {
        const msg = String(e);
        result = msg.startsWith("Đang dùng bộ luật mới nhất") || msg.includes("không mới hơn") ? { kind: "latest", message: msg } : { kind: "error", message: msg };
      }
    }
  } catch {
    result = { kind: "error", message: "Không kết nối được tới kho. Anh kiểm tra mạng rồi thử lại." };
  }
  let saved = settings;
  if (settings) {
    try {
      saved = await api.saveSettings({ ...settings, rules_last_check: Math.floor(Date.now() / 1000) });
    } catch {
      /* lưu thời điểm kiểm tra không được thì bỏ qua */
    }
  }
  return { result, settings: saved };
}

export function dueForAutoCheck(s: Settings) {
  return s.auto_update_rules && Date.now() / 1000 - s.rules_last_check > 24 * 3600;
}
