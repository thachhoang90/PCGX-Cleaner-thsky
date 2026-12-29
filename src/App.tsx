import { useEffect, useState } from "react";
import { api, DriveInfo, ScanProgress, ScanReport, Settings as SettingsT, SystemInfo } from "./api";
import Overview from "./pages/Overview";
import Cleanup from "./pages/Cleanup";
import Analyzer from "./pages/Analyzer";
import History from "./pages/History";
import Settings from "./pages/Settings";
import SystemTasks from "./pages/SystemTasks";
import MacSystemTasks from "./pages/MacSystemTasks";
import Help from "./pages/Help";
import { checkRules, dueForAutoCheck } from "./rulesUpdate";

export type Page = "overview" | "cleanup" | "analyzer" | "system" | "history" | "settings" | "help";

const NAV: { key: Page; label: string }[] = [
  { key: "overview", label: "Tổng quan" },
  { key: "cleanup", label: "Dọn rác" },
  { key: "analyzer", label: "Phân tích ổ đĩa" },
  { key: "system", label: "Tác vụ hệ thống" },
  { key: "history", label: "Lịch sử và hoàn tác" },
  { key: "settings", label: "Cài đặt" },
  { key: "help", label: "Hướng dẫn" },
];

export interface ScanState {
  report: ScanReport | null;
  running: boolean;
  progress: ScanProgress | null;
  error: string | null;
  finishedAt: Date | null;
}

export default function App() {
  const [page, setPage] = useState<Page>("overview");
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [scan, setScan] = useState<ScanState>({ report: null, running: false, progress: null, error: null, finishedAt: null });
  const [analyzeTarget, setAnalyzeTarget] = useState<string | null>(null);
  const [settings, setSettings] = useState<SettingsT | null>(null);

  useEffect(() => {
    api.systemInfo().then(setInfo).catch(() => {});
    api.drives().then(setDrives).catch(() => {});
    api
      .settings()
      .then(async (s) => {
        setSettings(s);
        // Tự kiểm tra bộ luật mới mỗi ngày một lần, im lặng khi không có gì mới.
        if (dueForAutoCheck(s)) {
          const r = await checkRules(s);
          if (r.settings) setSettings(r.settings);
          if (r.result.kind === "updated") api.systemInfo().then(setInfo).catch(() => {});
        }
      })
      .catch(() => {});
    const un = api.onScanProgress((p) => setScan((s) => ({ ...s, progress: p })));
    return () => {
      un.then((f) => f());
    };
  }, []);

  const startScan = async () => {
    if (scan.running) return;
    setPage("cleanup");
    setScan((s) => ({ ...s, running: true, progress: null, error: null }));
    try {
      const report = await api.quickScan();
      setScan({ report, running: false, progress: null, error: null, finishedAt: new Date() });
      api.drives().then(setDrives).catch(() => {});
    } catch (e) {
      setScan((s) => ({ ...s, running: false, error: String(e) }));
    }
  };

  const openAnalyzer = (mount: string) => {
    setAnalyzeTarget(mount);
    setPage("analyzer");
  };

  return (
    <div className="shell">
      <nav className="sidebar" aria-label="Điều hướng chính">
        <div className="brand">
          <span className="brand-name">PCGX Cleaner</span>
          <span className="brand-sub">by thsky · bản {info?.app_version ?? ""}</span>
        </div>
        {NAV.map((n) => (
          <button
            key={n.key}
            type="button"
            className={`nav-item${page === n.key ? " active" : ""}`}
            aria-current={page === n.key ? "page" : undefined}
            onClick={() => setPage(n.key)}
          >
            {n.label}
          </button>
        ))}
        <div className="side-foot">
          Bộ luật: {info ? `${info.rules_count} luật, bản ${info.rules_version}` : "đang tải"}
          <br />
          Quyền: {info?.elevated ? "quản trị" : "người dùng thường"}
          <br />
          {settings?.dry_run ? "Đang bật Chạy thử: không xóa gì" : "Dọn thật: cache An toàn xóa hẳn"}
        </div>
      </nav>
      <main className="content">
        {page === "overview" && (
          <Overview drives={drives} scan={scan} info={info} onScan={startScan} onAnalyze={openAnalyzer} onOpenCleanup={() => setPage("cleanup")} />
        )}
        {page === "cleanup" && <Cleanup scan={scan} onScan={startScan} info={info} settings={settings} />}
        {page === "analyzer" && <Analyzer drives={drives} initialTarget={analyzeTarget} />}
        {page === "system" &&
          (info?.os === "macos" ? <MacSystemTasks settings={settings} /> : <SystemTasks info={info} settings={settings} />)}
        {page === "history" && <History />}
        {page === "settings" && <Settings info={info} settings={settings} onSaved={setSettings} />}
        {page === "help" && <Help info={info} />}
      </main>
    </div>
  );
}
