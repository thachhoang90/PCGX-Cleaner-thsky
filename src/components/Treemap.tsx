import { useMemo, useRef, useState, useEffect } from "react";
import type { DirStat } from "../api";
import { bytes } from "../format";

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
  item: DirStat;
}

const PALETTE = ["#0F766E", "#2563EB", "#7C3AED", "#B45309", "#BE123C", "#0E7490", "#4D7C0F", "#9333EA", "#C2410C", "#1D4ED8"];

/** Bố cục treemap kiểu "squarified" (Bruls, Huizing, van Wijk). */
function squarify(items: DirStat[], x: number, y: number, w: number, h: number): Rect[] {
  const total = items.reduce((a, i) => a + i.size, 0);
  if (total <= 0 || w <= 0 || h <= 0) return [];
  const scale = (w * h) / total;
  const areas = items.map((i) => ({ item: i, area: i.size * scale }));
  const out: Rect[] = [];
  let rest = areas;
  let cx = x,
    cy = y,
    cw = w,
    ch = h;
  const worst = (row: { area: number }[], side: number) => {
    const s = row.reduce((a, r) => a + r.area, 0);
    const max = Math.max(...row.map((r) => r.area));
    const min = Math.min(...row.map((r) => r.area));
    return Math.max((side * side * max) / (s * s), (s * s) / (side * side * min));
  };
  while (rest.length) {
    const side = Math.min(cw, ch);
    let row = [rest[0]];
    let i = 1;
    while (i < rest.length && worst([...row, rest[i]], side) <= worst(row, side)) {
      row.push(rest[i]);
      i++;
    }
    const s = row.reduce((a, r) => a + r.area, 0);
    if (cw >= ch) {
      const colW = s / ch;
      let yy = cy;
      for (const r of row) {
        const hh = r.area / colW;
        out.push({ x: cx, y: yy, w: colW, h: hh, item: r.item });
        yy += hh;
      }
      cx += colW;
      cw -= colW;
    } else {
      const rowH = s / cw;
      let xx = cx;
      for (const r of row) {
        const ww = r.area / rowH;
        out.push({ x: xx, y: cy, w: ww, h: rowH, item: r.item });
        xx += ww;
      }
      cy += rowH;
      ch -= rowH;
    }
    rest = rest.slice(i);
  }
  return out;
}

function baseName(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? p;
}

interface Props {
  root: string;
  tree: DirStat[];
  onReveal: (path: string) => void;
}

export default function Treemap({ root, tree, onReveal }: Props) {
  const [current, setCurrent] = useState(root);
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(800);
  const height = 380;

  useEffect(() => setCurrent(root), [root]);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setWidth(el.clientWidth));
    ro.observe(el);
    setWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  const byParent = useMemo(() => {
    const m = new Map<string, DirStat[]>();
    for (const d of tree) {
      const list = m.get(d.parent) ?? [];
      list.push(d);
      m.set(d.parent, list);
    }
    return m;
  }, [tree]);

  const children = (byParent.get(current) ?? []).filter((d) => d.size > 0).sort((a, b) => b.size - a.size);
  const rects = squarify(children, 0, 0, width, height);
  const crumbs = useMemo(() => {
    const list: string[] = [];
    let p: string | undefined = current;
    const parentOf = new Map(tree.map((d) => [d.path, d.parent]));
    while (p && p !== root) {
      list.unshift(p);
      p = parentOf.get(p);
    }
    return [root, ...list];
  }, [current, root, tree]);

  return (
    <div className="treemap-wrap">
      <nav className="crumbs" aria-label="Đường dẫn thư mục">
        {crumbs.map((c, i) => (
          <span key={c}>
            {i > 0 && <span className="muted"> / </span>}
            <button type="button" className="link-btn small" onClick={() => setCurrent(c)} disabled={c === current}>
              {i === 0 ? root : baseName(c)}
            </button>
          </span>
        ))}
      </nav>
      <div className="treemap" ref={box} style={{ height }}>
        {rects.length === 0 && <p className="muted small pad">Không có thư mục con lớn ở đây.</p>}
        {rects.map((r, i) => {
          const canDrill = byParent.has(r.item.path);
          const big = r.w > 90 && r.h > 40;
          return (
            <button
              type="button"
              key={r.item.path}
              className="tm-node"
              title={`${r.item.path}\n${bytes(r.item.size)}, ${r.item.files.toLocaleString("vi-VN")} tệp${canDrill ? "\nBấm để xem bên trong" : "\nBấm để mở thư mục"}`}
              style={{ left: r.x, top: r.y, width: Math.max(r.w - 2, 0), height: Math.max(r.h - 2, 0), background: PALETTE[i % PALETTE.length] }}
              onClick={() => (canDrill ? setCurrent(r.item.path) : onReveal(r.item.path))}
            >
              {big && (
                <>
                  <span className="tm-name">{baseName(r.item.path)}</span>
                  <span className="tm-size">{bytes(r.item.size)}</span>
                </>
              )}
            </button>
          );
        })}
      </div>
      <p className="muted small">Mỗi khối là một thư mục, diện tích theo dung lượng. Bấm để xem bên trong (tối đa 4 cấp), ở cấp cuối bấm để mở thư mục.</p>
    </div>
  );
}
