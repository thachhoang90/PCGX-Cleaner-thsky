import { api } from "../api";

interface Props {
  path: string;
  /** Rút gọn đoạn giữa khi đường dẫn dài. */
  compact?: boolean;
  /** Không cho bấm từng đoạn (chỉ hiển thị). */
  plain?: boolean;
}

interface Seg {
  label: string;
  full: string;
}

/** Tách đường dẫn Windows hoặc macOS thành các đoạn, mỗi đoạn kèm đường dẫn đầy đủ tới nó. */
export function splitPath(path: string): Seg[] {
  const win = path.includes("\\") || /^[A-Za-z]:/.test(path);
  const sep = win ? "\\" : "/";
  const parts = path.split(/[\\/]+/).filter((p) => p.length > 0);
  const segs: Seg[] = [];
  let acc = win ? "" : "/";
  parts.forEach((p, i) => {
    if (win) acc = i === 0 ? `${p}${sep}` : `${acc}${acc.endsWith(sep) ? "" : sep}${p}`;
    else acc = i === 0 ? `/${p}` : `${acc}/${p}`;
    segs.push({ label: p, full: acc });
  });
  if (!win) segs.unshift({ label: "/", full: "/" });
  return segs;
}

export default function PathCrumbs({ path, compact, plain }: Props) {
  let segs = splitPath(path);
  let hidden = 0;
  if (compact && segs.length > 6) {
    hidden = segs.length - 5;
    segs = [...segs.slice(0, 2), ...segs.slice(-3)];
  }
  return (
    <span className="crumbs-path" title={path}>
      {segs.map((s, i) => (
        <span key={s.full} className="crumb-wrap">
          {i > 0 && <span className="crumb-sep" aria-hidden="true">›</span>}
          {hidden > 0 && i === 2 && (
            <>
              <span className="crumb-more">… {hidden} thư mục</span>
              <span className="crumb-sep" aria-hidden="true">›</span>
            </>
          )}
          {plain ? (
            <span className="crumb">{s.label}</span>
          ) : (
            <button type="button" className="crumb" title={`Mở ${s.full}`} onClick={() => api.openDir(s.full).catch(() => api.reveal(s.full).catch(() => {}))}>
              {s.label}
            </button>
          )}
        </span>
      ))}
    </span>
  );
}

/** Đường dẫn của tệp tính từ thư mục gốc của mục, để danh sách tệp gọn hơn. */
export function relativeTo(root: string, file: string): string {
  const norm = (s: string) => s.replace(/[\\/]+$/, "");
  const r = norm(root);
  if (file.toLowerCase().startsWith(r.toLowerCase()) && file.length > r.length) {
    return file.slice(r.length).replace(/^[\\/]+/, "");
  }
  return file;
}
