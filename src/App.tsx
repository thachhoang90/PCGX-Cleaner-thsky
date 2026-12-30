import { useCallback, useEffect, useState } from "react";
import { api, DriveInfo, ScanProgress, ScanReport, Settings as SettingsT, SystemInfo } from "./api";
import Overview from "./pages/Overview";
import Cleanup from "./pages/Cleanup";
import Analyzer from "./pages/Analyzer";
import History from "./pages/History";
import Settings from "./pages/Settings";
import SystemTasks from "./pages/SystemTasks";
import MacSystemTasks from "./pages/MacSystemTasks";
import Help from "./pages/Help";
import Apps from "./pages/Apps";
import Startup from "./pages/Startup";
import Uninstall from "./pages/Uninstall";
import Stubborn from "./pages/Stubborn";
import { checkRules, dueForAutoCheck } from "./rulesUpdate";
import { Job, JobContext } from "./jobs";

export type Page = "overview" | "cleanup" | "analyzer" | "apps" | "startup" | "uninstall" | "stubborn" | "system" | "history" | "settings" | "help";

const NAV: { key: Page; label: string }[] = [
  { key: "overview", label: "Tổng quan" },
  { key: "cleanup", label: "Dọn rác" },
  { key: "analyzer", label: "Phân tích ổ đĩa" },
  { key: "apps", label: "Ứng dụng chạy ngầm" },
  { key: "startup", label: "Khởi động cùng máy" },
  { key: "uninstall", label: "Gỡ phần mềm" },
  { key: "stubborn", label: "Tệp cứng đầu" },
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
  // Trang đã mở thì giữ nguyên trong bộ nhớ khi chuyển tab, để tác vụ và kết quả không mất.
  const [visited, setVisited] = useState<Set<Page>>(new Set(["overview"]));
  const [jobs, setJobs] = useState<Record<string, Job>>({});
  const [notice, setNotice] = useState<string | null>(null);

  const reportJob = useCallback((key: string, job: Job | null) => {
    setJobs((all) => {
      const next = { ...all };
      if (job) next[key] = job;
      else delete next[key];
      return next;
    });
  }, []);

  const go = (p: Page) => {
    const running = [
      ...Object.values(jobs),
      ...(scan.running ? [{ label: "Quét nhanh", page: "cleanup" as Page }] : []),
    ].filter((j) => j.page !== p);
    setNotice(
      running.length
        ? `${running.map((j) => j.label).join(", ")} vẫn đang chạy nền. Anh quay lại tab đó bất cứ lúc nào để xem tiến độ và kết quả.`
        : null,
    );
    setVisited((v) => (v.has(p) ? v : new Set(v).add(p)));
    setPage(p);
  };

  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(null), 6000);
    return () => clearTimeout(t);
  }, [notice]);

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
    go("cleanup");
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
    go("analyzer");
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
            onClick={() => go(n.key)}
          >
            {n.label}
            {(Object.values(jobs).some((j) => j.page === n.key) || (n.key === "cleanup" && scan.running)) && (
              <span className="nav-busy" title="Đang chạy" aria-label="đang chạy" />
            )}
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
        {notice && (
          <div className="bg-notice" role="status">
            <span>{notice}</span>
            <button type="button" className="link-btn small" onClick={() => setNotice(null)}>
              Đóng
            </button>
          </div>
        )}
        <JobContext.Provider value={reportJob}>
          {visited.has("overview") && (
            <div hidden={page !== "overview"}>
              <Overview drives={drives} scan={scan} info={info} onScan={startScan} onAnalyze={openAnalyzer} onOpenCleanup={() => go("cleanup")} lowDiskGb={settings?.low_disk_gb ?? 10} />
            </div>
          )}
          {visited.has("cleanup") && (
            <div hidden={page !== "cleanup"}>
              <Cleanup scan={scan} onScan={startScan} info={info} settings={settings} onOpenApps={() => go("apps")} />
            </div>
          )}
          {visited.has("analyzer") && (
            <div hidden={page !== "analyzer"}>
              <Analyzer drives={drives} initialTarget={analyzeTarget} />
            </div>
          )}
          {visited.has("apps") && (
            <div hidden={page !== "apps"}>
              <Apps info={info} settings={settings} active={page === "apps"} />
            </div>
          )}
          {visited.has("startup") && (
            <div hidden={page !== "startup"}>
              <Startup info={info} settings={settings} active={page === "startup"} />
            </div>
          )}
          {visited.has("uninstall") && (
            <div hidden={page !== "uninstall"}>
              <Uninstall info={info} settings={settings} active={page === "uninstall"} />
            </div>
          )}
          {visited.has("stubborn") && (
            <div hidden={page !== "stubborn"}>
              <Stubborn info={info} settings={settings} />
            </div>
          )}
          {visited.has("system") && (
            <div hidden={page !== "system"}>
              {info?.os === "macos" ? <MacSystemTasks settings={settings} /> : <SystemTasks info={info} settings={settings} />}
            </div>
          )}
          {visited.has("history") && (
            <div hidden={page !== "history"}>
              <History active={page === "history"} />
            </div>
          )}
          {visited.has("settings") && (
            <div hidden={page !== "settings"}>
              <Settings info={info} settings={settings} onSaved={setSettings} />
            </div>
          )}
          {visited.has("help") && (
            <div hidden={page !== "help"}>
              <Help info={info} />
            </div>
          )}
        </JobContext.Provider>
      </main>
    </div>
  );
}
