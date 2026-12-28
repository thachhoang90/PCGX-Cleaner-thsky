import { useState } from "react";
import type { FileSafety } from "../api";
import { bytes } from "../format";

export interface TrashItem {
  path: string;
  size: number;
  safety?: FileSafety;
}

interface Props {
  items: TrashItem[];
  onCancel: () => void;
  onConfirm: () => void;
}

export default function TrashDialog({ items, onCancel, onConfirm }: Props) {
  const total = items.reduce((a, i) => a + i.size, 0);
  // Tệp không nằm trong thư mục dữ liệu của người dùng và không khớp luật rác nào: có thể là dữ liệu phần mềm.
  const appData = items.filter((i) => i.safety?.kind === "view_only");
  const [ack, setAck] = useState(appData.length === 0);
  return (
    <div className="modal-backdrop" role="presentation">
      <div className="modal" role="dialog" aria-modal="true" aria-labelledby="trash-title">
        <div>
          <h1 id="trash-title">
            Chuyển {items.length} tệp, {bytes(total)} vào thùng rác
          </h1>
          <p className="muted">Anh lấy lại được trong Recycle Bin (Windows) hoặc Trash (macOS) cho tới khi dọn thùng rác. Tệp vùng cấm luôn bị từ chối.</p>
        </div>
        <ul className="plain files scroll-list">
          {items.slice(0, 30).map((i) => (
            <li key={i.path}>
              <code>{i.path}</code> <span className="muted">{bytes(i.size)}</span>
            </li>
          ))}
          {items.length > 30 && <li className="muted">và {items.length - 30} tệp khác</li>}
        </ul>
        {appData.length > 0 && (
          <section className="alert alert-warn">
            <strong>{appData.length} tệp không thuộc thư mục dữ liệu của anh</strong>
            <span>Chúng có thể là dữ liệu của một phần mềm (mô hình, cơ sở dữ liệu, bộ cài). Phần mềm đó có thể chạy lỗi hoặc phải tải lại.</span>
            <label className="check">
              <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} />
              Tôi hiểu, vẫn chuyển các tệp này
            </label>
          </section>
        )}
        <div className="modal-actions">
          <button type="button" className="btn" onClick={onCancel}>
            Hủy
          </button>
          <button type="button" className="btn btn-primary" disabled={!ack} onClick={onConfirm}>
            Chuyển vào thùng rác
          </button>
        </div>
      </div>
    </div>
  );
}
