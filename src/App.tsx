import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Sidebar } from "@/components/Sidebar";
import { TopBar } from "@/components/TopBar";
import { DashboardPage } from "@/pages/DashboardPage";
import { BackupWizardPage } from "@/pages/BackupWizardPage";
import { JobsPage } from "@/pages/JobsPage";
import { ActivityPage } from "@/pages/ActivityPage";
import { DevicesPage } from "@/pages/DevicesPage";
import { TransferPage } from "@/pages/TransferPage";
import { StoragePage } from "@/pages/StoragePage";
import { RestorePage } from "@/pages/RestorePage";
import { ReportsPage } from "@/pages/ReportsPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { api, isTauriRuntime } from "@/lib/api";
import type {
  AppSettings,
  BackupJob,
  BackupProgressEvent,
  BackupRun,
  DashboardStats,
  Device,
  LogEntry,
  NavSection,
  StorageLocation,
  SystemInfo,
  VolumeInfo,
} from "@/types/nexa";

const SECTION_META: Record<NavSection, { title: string; subtitle: string }> = {
  dashboard: { title: "Dashboard", subtitle: "Real-time protection status and recent backup activity" },
  backup: { title: "Create Backup", subtitle: "Configure a new file, folder, or mobile backup job" },
  devices: { title: "Devices", subtitle: "Protected Windows PCs, Servers, and Mobile Devices" },
  transfer: { title: "Data Transfer", subtitle: "Super-speed resumable LAN file & folder transfer" },
  jobs: { title: "Backup Jobs", subtitle: "Manage, run, pause, or inspect backup jobs" },
  restore: { title: "Restore", subtitle: "Recover files, folders, and verified restore points" },
  storage: { title: "Storage", subtitle: "Local volumes, external drives, and backup destinations" },
  activity: { title: "Activity Monitor", subtitle: "Live transfer progress, run history, and file issues" },
  reports: { title: "Reports & Logs", subtitle: "Exportable backup reports and structured audit logs" },
  settings: { title: "Settings", subtitle: "Engine, theme, and system preferences" },
};

export function App() {
  const [section, setSection] = useState<NavSection>("dashboard");
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [theme, setTheme] = useState<"light" | "dark">("light");
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [devices, setDevices] = useState<Device[]>([]);
  const [jobs, setJobs] = useState<BackupJob[]>([]);
  const [runs, setRuns] = useState<BackupRun[]>([]);
  const [volumes, setVolumes] = useState<VolumeInfo[]>([]);
  const [locations, setLocations] = useState<StorageLocation[]>([]);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [activeProgress, setActiveProgress] = useState<Record<string, BackupProgressEvent>>({});
  const [transferTargetIp, setTransferTargetIp] = useState<string | undefined>(undefined);

  const refreshAll = useCallback(async () => {
    try {
      const [sys, st, devs, jbs, rns, vols, locs, lgs, cfg] = await Promise.all([
        api.getSystemInfo(),
        api.getDashboardStats(),
        api.listDevices(),
        api.listJobs(),
        api.listRuns(50),
        api.getVolumes(),
        api.listStorageLocations(),
        api.listLogs(150),
        api.getSettings(),
      ]);
      setSystemInfo(sys);
      setStats(st);
      setDevices(devs);
      setJobs(jbs);
      setRuns(rns);
      setVolumes(vols);
      setLocations(locs);
      setLogs(lgs);
      setSettings(cfg);
      if (cfg.theme === "dark" || cfg.theme === "light") {
        setTheme(cfg.theme);
      }
    } catch (e) {
      console.error("Failed to load NexaBackup state:", e);
    }
  }, []);

  useEffect(() => {
    refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);

  useEffect(() => {
    if (!isTauriRuntime()) return;

    const unlistenProgress = listen<BackupProgressEvent>("backup-progress", (event) => {
      const p = event.payload;
      setActiveProgress((prev) => ({ ...prev, [p.job_id]: p }));
    });
    const unlistenFinished = listen<BackupRun>("backup-finished", (event) => {
      const run = event.payload;
      setActiveProgress((prev) => {
        const next = { ...prev };
        delete next[run.job_id];
        return next;
      });
      refreshAll();
    });
    const unlistenError = listen<{ job_id: string }>("backup-error", (event) => {
      setActiveProgress((prev) => {
        const next = { ...prev };
        delete next[event.payload.job_id];
        return next;
      });
      refreshAll();
    });
    const unlistenDevices = listen("devices-updated", () => {
      refreshAll();
    });

    return () => {
      unlistenProgress.then((f) => f());
      unlistenFinished.then((f) => f());
      unlistenError.then((f) => f());
      unlistenDevices.then((f) => f());
    };
  }, [refreshAll]);

  // Poll live progress & job status in local companion browser mode (port 17420)
  useEffect(() => {
    if (isTauriRuntime()) return;
    if (typeof location === "undefined" || location.port !== "17420") return;

    const timer = setInterval(async () => {
      const prog = await api.getActiveProgress().catch(() => ({}));
      setActiveProgress(prog);
      if (Object.keys(prog).length > 0 || section === "jobs" || section === "activity") {
        refreshAll();
      }
    }, 1500);
    return () => clearInterval(timer);
  }, [section, refreshAll]);

  const handleToggleTheme = async () => {
    const nextTheme = theme === "light" ? "dark" : "light";
    setTheme(nextTheme);
    if (settings) {
      const updated = { ...settings, theme: nextTheme };
      setSettings(updated);
      await api.saveSettings(updated).catch(() => {});
    }
  };

  const handleStartJob = async (jobId: string) => {
    if (isTauriRuntime()) {
      await api.startJob(jobId);
      setSection("activity");
      refreshAll();
    } else {
      setSection("backup");
    }
  };

  const handleDeleteJob = async (jobId: string) => {
    await api.deleteJob(jobId);
    refreshAll();
  };

  const meta = SECTION_META[section];

  return (
    <div className="h-screen w-screen flex overflow-hidden bg-background text-foreground">
      <Sidebar
        active={section}
        onNavigate={setSection}
        activeProgress={activeProgress}
        hostname={systemInfo?.hostname ?? "Local PC"}
        mobileOpen={mobileMenuOpen}
        onCloseMobile={() => setMobileMenuOpen(false)}
      />

      <div className="flex-1 flex flex-col min-w-0">
        <TopBar
          title={meta.title}
          subtitle={meta.subtitle}
          theme={theme}
          onToggleTheme={handleToggleTheme}
          onNavigate={setSection}
          onOpenMobileMenu={() => setMobileMenuOpen(true)}
          logs={logs}
        />

        <main className="flex-1 overflow-y-auto p-4 md:p-6">
          {section === "dashboard" && (
            <DashboardPage
              stats={stats}
              devices={devices}
              jobs={jobs}
              runs={runs}
              volumes={volumes}
              onNavigate={setSection}
              onStartJob={handleStartJob}
            />
          )}
          {section === "backup" && (
            <BackupWizardPage
              volumes={volumes}
              devices={devices}
              onCreated={(started) => {
                refreshAll();
                setSection(started ? "activity" : "jobs");
              }}
              onBrowserProgress={(evt) => {
                if (!evt) {
                  setActiveProgress({});
                } else {
                  setActiveProgress((prev) => ({ ...prev, [evt.job_id]: evt }));
                }
              }}
            />
          )}
          {section === "jobs" && (
            <JobsPage
              jobs={jobs}
              activeProgress={activeProgress}
              onNavigate={setSection}
              onStart={handleStartJob}
              onPause={(id) => api.pauseJob(id)}
              onResume={(id) => api.resumeJob(id)}
              onCancel={(id) => api.cancelJob(id)}
              onStopAuto={async (id) => {
                await api.setJobSchedule(id, "Manual");
                refreshAll();
              }}
              onDelete={handleDeleteJob}
            />
          )}
          {section === "activity" && (
            <ActivityPage
              activeProgress={activeProgress}
              runs={runs}
              onPause={(id) => api.pauseJob(id)}
              onResume={(id) => api.resumeJob(id)}
              onCancel={(id) => api.cancelJob(id)}
            />
          )}
          {section === "devices" && (
            <DevicesPage
              devices={devices}
              systemInfo={systemInfo}
              onRefresh={refreshAll}
              onTransferTo={(ip) => {
                setTransferTargetIp(ip);
                setSection("transfer");
              }}
            />
          )}
          {section === "transfer" && (
            <TransferPage devices={devices} initialTargetIp={transferTargetIp} />
          )}
          {section === "storage" && (
            <StoragePage
              volumes={volumes}
              locations={locations}
              onRefresh={refreshAll}
            />
          )}
          {section === "restore" && <RestorePage jobs={jobs} runs={runs} />}
          {section === "reports" && (
            <ReportsPage jobs={jobs} runs={runs} logs={logs} />
          )}
          {section === "settings" && settings && (
            <SettingsPage
              settings={settings}
              systemInfo={systemInfo}
              onSaved={(updated) => {
                setSettings(updated);
                if (updated.theme === "dark" || updated.theme === "light") {
                  setTheme(updated.theme);
                }
              }}
            />
          )}
        </main>
      </div>
    </div>
  );
}

export default App;
