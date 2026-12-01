import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  BackupFileIssue,
  BackupJob,
  BackupRun,
  CreateBackupJobInput,
  DashboardStats,
  Device,
  LogEntry,
  StorageLocation,
  SystemInfo,
  VolumeInfo,
} from "@/types/nexa";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const WEB_KEYS = {
  jobs: "nexabackup_web_jobs",
  runs: "nexabackup_web_runs",
  logs: "nexabackup_web_logs",
  settings: "nexabackup_web_settings",
  storage: "nexabackup_web_storage",
};

function readStore<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

function writeStore<T>(key: string, val: T): void {
  try {
    localStorage.setItem(key, JSON.stringify(val));
  } catch {
    // ignore quota errors
  }
}

function defaultWebSettings(): AppSettings {
  return {
    theme: "light",
    start_on_boot: false,
    default_compression: "balanced",
    default_verify: true,
    transfer_threads: 4,
    buffer_size_kb: 1024,
    bandwidth_limit_mbps: 0,
    global_exclusions: ["*.tmp", "*.temp", "Thumbs.db"],
    notifications_enabled: true,
    onboarding_completed: true,
  };
}

function webDevice(): Device {
  const ua = typeof navigator !== "undefined" ? navigator.userAgent : "Browser";
  const isMobile = /Android|iPhone|iPad|Mobile/i.test(ua);
  const now = new Date().toISOString();
  return {
    id: "web-local-device",
    name: isMobile ? "Mobile Device (Web)" : "Browser Client (Web)",
    hostname: typeof location !== "undefined" ? location.hostname : "localhost",
    os_version: isMobile ? "Mobile Browser" : "Web Browser",
    device_type: isMobile ? "laptop" : "desktop_pc",
    group_name: isMobile ? "Remote Devices" : "Clients",
    ip_address: null,
    status: "online",
    is_local: true,
    last_seen_at: now,
    created_at: now,
  };
}

export function appendWebLog(level: string, category: string, message: string): void {
  const logs = readStore<LogEntry[]>(WEB_KEYS.logs, []);
  logs.unshift({
    id: Date.now(),
    level,
    category,
    message,
    details: null,
    created_at: new Date().toISOString(),
  });
  writeStore(WEB_KEYS.logs, logs.slice(0, 200));
}

export function saveWebRun(run: BackupRun): void {
  const runs = readStore<BackupRun[]>(WEB_KEYS.runs, []);
  runs.unshift(run);
  writeStore(WEB_KEYS.runs, runs.slice(0, 100));

  const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []);
  const idx = jobs.findIndex((j) => j.id === run.job_id);
  if (idx >= 0) {
    jobs[idx] = {
      ...jobs[idx],
      status: run.status,
      last_run_at: run.finished_at ?? run.started_at,
      last_size_bytes: run.transferred_bytes,
      last_file_count: run.processed_files,
      updated_at: new Date().toISOString(),
    };
    writeStore(WEB_KEYS.jobs, jobs);
  }
}

export const api = {
  getSystemInfo: async (): Promise<SystemInfo> => {
    if (isTauriRuntime()) return invoke<SystemInfo>("get_system_info");
    return {
      hostname: typeof location !== "undefined" ? location.hostname : "nexabackup-web",
      os_name: "Web / Mobile",
      os_version: typeof navigator !== "undefined" ? navigator.platform || "Browser" : "Browser",
      kernel_version: "WebCrypto",
      is_server: false,
      long_paths_supported: true,
      vss_supported: false,
      app_version: "0.1.0",
      data_dir: "Browser LocalStorage",
    };
  },

  getVolumes: async (): Promise<VolumeInfo[]> => {
    if (isTauriRuntime()) return invoke<VolumeInfo[]>("get_volumes");
    return [
      {
        name: "Browser Download / Mobile Storage",
        mount_point: "Device Storage",
        file_system: "WebArchive (TAR)",
        total_bytes: 0,
        available_bytes: 0,
        is_removable: true,
      },
    ];
  },

  getDashboardStats: async (): Promise<DashboardStats> => {
    if (isTauriRuntime()) return invoke<DashboardStats>("get_dashboard_stats");
    const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []);
    const runs = readStore<BackupRun[]>(WEB_KEYS.runs, []);
    const totalBytes = jobs.reduce((acc, j) => acc + j.last_size_bytes, 0);
    return {
      total_devices: 1,
      online_devices: 1,
      offline_devices: 0,
      total_backup_bytes: totalBytes,
      total_storage_used_bytes: totalBytes,
      total_jobs: jobs.length,
      running_jobs: jobs.filter((j) => j.status === "running").length,
      completed_jobs: jobs.filter((j) => j.status === "completed").length,
      failed_jobs: jobs.filter((j) => j.status === "failed").length,
      paused_jobs: jobs.filter((j) => j.status === "paused").length,
      last_backup_at: runs[0]?.finished_at ?? null,
      next_scheduled_at: null,
    };
  },

  listDevices: async (): Promise<Device[]> => {
    if (isTauriRuntime()) return invoke<Device[]>("list_devices");
    return [webDevice()];
  },

  listJobs: async (): Promise<BackupJob[]> => {
    if (isTauriRuntime()) return invoke<BackupJob[]>("list_jobs");
    return readStore<BackupJob[]>(WEB_KEYS.jobs, []);
  },

  createJob: async (input: CreateBackupJobInput): Promise<BackupJob> => {
    if (isTauriRuntime()) return invoke<BackupJob>("create_job", { input });
    const now = new Date().toISOString();
    const job: BackupJob = {
      id: crypto.randomUUID(),
      name: input.name,
      description: input.description,
      source_paths: input.source_paths,
      destination_path: input.destination_path || "Browser Download (.tar)",
      destination_device_id: "web-local-device",
      backup_type: input.backup_type,
      backup_format: input.backup_format,
      compression: input.compression,
      verify_after_backup: input.verify_after_backup,
      encrypt: input.encrypt,
      exclusions: input.exclusions,
      schedule_cron: null,
      schedule_label: input.schedule_label,
      status: "idle",
      last_run_at: null,
      next_run_at: null,
      last_size_bytes: 0,
      last_file_count: 0,
      created_at: now,
      updated_at: now,
    };
    const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []);
    jobs.unshift(job);
    writeStore(WEB_KEYS.jobs, jobs);
    appendWebLog("INFO", "jobs", `Created web/mobile backup job '${job.name}'`);
    return job;
  },

  deleteJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("delete_job", { jobId });
    const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []).filter((j) => j.id !== jobId);
    writeStore(WEB_KEYS.jobs, jobs);
  },

  startJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("start_job", { jobId });
  },

  pauseJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("pause_job", { jobId });
  },

  resumeJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("resume_job", { jobId });
  },

  cancelJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("cancel_job", { jobId });
  },

  listRuns: async (limit = 50): Promise<BackupRun[]> => {
    if (isTauriRuntime()) return invoke<BackupRun[]>("list_runs", { limit });
    return readStore<BackupRun[]>(WEB_KEYS.runs, []).slice(0, limit);
  },

  listFileIssues: async (runId: string): Promise<BackupFileIssue[]> => {
    if (isTauriRuntime()) return invoke<BackupFileIssue[]>("list_file_issues", { runId });
    return [];
  },

  listLogs: async (limit = 200): Promise<LogEntry[]> => {
    if (isTauriRuntime()) return invoke<LogEntry[]>("list_logs", { limit });
    return readStore<LogEntry[]>(WEB_KEYS.logs, []).slice(0, limit);
  },

  getSettings: async (): Promise<AppSettings> => {
    if (isTauriRuntime()) return invoke<AppSettings>("get_settings");
    return readStore<AppSettings>(WEB_KEYS.settings, defaultWebSettings());
  },

  saveSettings: async (settings: AppSettings): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("save_settings", { settings });
    writeStore(WEB_KEYS.settings, settings);
  },

  listStorageLocations: async (): Promise<StorageLocation[]> => {
    if (isTauriRuntime()) return invoke<StorageLocation[]>("list_storage_locations");
    return readStore<StorageLocation[]>(WEB_KEYS.storage, []);
  },

  addStorageLocation: async (
    name: string,
    path: string,
    storageType: string
  ): Promise<StorageLocation> => {
    if (isTauriRuntime())
      return invoke<StorageLocation>("add_storage_location", { name, path, storageType });
    const loc: StorageLocation = {
      id: crypto.randomUUID(),
      name,
      path,
      storage_type: storageType,
      total_bytes: 0,
      available_bytes: 0,
      used_by_backups_bytes: 0,
      is_writable: true,
    };
    const list = readStore<StorageLocation[]>(WEB_KEYS.storage, []);
    list.push(loc);
    writeStore(WEB_KEYS.storage, list);
    return loc;
  },
};

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
  const value = bytes / Math.pow(1024, i);
  return `${value >= 100 ? value.toFixed(0) : value.toFixed(1)} ${units[i]}`;
}

export function formatSpeed(bytesPerSec: number): string {
  if (!bytesPerSec || bytesPerSec <= 0) return "0 B/s";
  return `${formatBytes(bytesPerSec)}/s`;
}

export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "Never";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString();
}
