// Định dạng số theo kiểu Việt Nam: dấu phẩy thập phân, dấu chấm hàng nghìn.

const nf1 = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 1, minimumFractionDigits: 1 });
const nf0 = new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 0 });

export function bytes(n: number): string {
  if (n < 1024) return `${nf0.format(n)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? nf0.format(v) : nf1.format(v)} ${units[i]}`;
}

export function num(n: number): string {
  return nf0.format(n);
}

export function pct(part: number, total: number): string {
  if (!total) return "0%";
  return `${nf1.format((part / total) * 100)}%`;
}

export function date(secs: number): string {
  if (!secs) return "";
  const d = new Date(secs * 1000);
  return d.toLocaleDateString("vi-VN", { day: "2-digit", month: "2-digit", year: "numeric" });
}

export function seconds(ms: number): string {
  return `${nf1.format(ms / 1000)} giây`;
}

export function dateTime(secs: number): string {
  if (!secs) return "";
  const d = new Date(secs * 1000);
  return d.toLocaleString("vi-VN", { hour: "2-digit", minute: "2-digit", day: "2-digit", month: "2-digit", year: "numeric" });
}
