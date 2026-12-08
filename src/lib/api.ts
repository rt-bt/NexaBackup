import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  BackupFileIssue,
  BackupJob,
  BackupProgressEvent,
  BackupRun,
  BackupSnapshot,
  CreateBackupJobInput,
  DashboardStats,
  Device,
  LogEntry,
  PairingInfo,
  StorageLocation,
  SystemInfo,
  TransferItem,
  UpdateCheckResult,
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
  pairedHost: "nexabackup_paired_host",
  pairedDevices: "nexabackup_paired_devices",
  mobileDeviceId: "nexabackup_mobile_device_id",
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
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/volumes");
        if (res.ok) return (await res.json()) as VolumeInfo[];
      } catch {
        // Fallback
      }
    }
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

  pickLocalPaths: async (mode: "folder" | "files"): Promise<string[]> => {
    const endpoint = mode === "folder" ? "/api/pick-folder" : "/api/pick-files";
    const res = await fetch(endpoint, { method: "POST" });
    if (!res.ok) return [];
    const data = (await res.json()) as { paths?: string[] };
    return data.paths ?? [];
  },

  checkForUpdate: async (): Promise<UpdateCheckResult> => {
    if (isTauriRuntime()) return invoke<UpdateCheckResult>("check_for_update");
    const res = await fetch("/api/update/check");
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || "Update check failed");
    return data as UpdateCheckResult;
  },

  installAppUpdate: async (): Promise<string> => {
    if (isTauriRuntime()) return invoke<string>("install_app_update");
    const res = await fetch("/api/update/install", { method: "POST" });
    const data = (await res.json()) as { ok?: boolean; message?: string; error?: string };
    if (!res.ok || !data.ok) throw new Error(data.error || "Update failed");
    return data.message || "Updating...";
  },

  listBackupSnapshots: async (): Promise<BackupSnapshot[]> => {
    if (isTauriRuntime()) return invoke<BackupSnapshot[]>("list_backup_snapshots");
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/snapshots");
        if (res.ok) return (await res.json()) as BackupSnapshot[];
      } catch {
        // Ignore
      }
    }
    return [];
  },

  setSnapshotProtected: async (path: string, isProtected: boolean): Promise<void> => {
    if (isTauriRuntime()) {
      return invoke<void>("set_snapshot_protected", { path, protected: isProtected });
    }
    const res = await fetch("/api/snapshots/protect", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ path, protected: isProtected }),
    });
    if (!res.ok) throw new Error("Failed to update protection status");
  },

  runRetentionCleanup: async (): Promise<number> => {
    if (isTauriRuntime()) return invoke<number>("run_retention_cleanup");
    const res = await fetch("/api/snapshots/cleanup", { method: "POST" });
    const data = (await res.json()) as { deleted?: number };
    return data.deleted ?? 0;
  },

  getDashboardStats: async (): Promise<DashboardStats> => {
    if (isTauriRuntime()) return invoke<DashboardStats>("get_dashboard_stats");
    const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []);
    const runs = readStore<BackupRun[]>(WEB_KEYS.runs, []);
    const devices = await api.listDevices();
    const totalBytes = jobs.reduce((acc, j) => acc + j.last_size_bytes, 0);
    return {
      total_devices: devices.length,
      online_devices: devices.filter((d) => d.status === "online").length,
      offline_devices: devices.filter((d) => d.status !== "online").length,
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

  getPairingInfo: async (): Promise<PairingInfo | null> => {
    if (isTauriRuntime()) return invoke<PairingInfo>("get_pairing_info");
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/pairing-info");
        if (res.ok) return (await res.json()) as PairingInfo;
      } catch {
        // Ignore if not localhost
      }
    }
    return null;
  },

  connectPeerViaQr: async (ip: string, port: number, pairingCode: string): Promise<Device[]> => {
    if (isTauriRuntime()) {
      return invoke<Device[]>("connect_peer_qr", { ip, port, pairingCode });
    }
    if (typeof location !== "undefined" && location.port === "17420") {
      const res = await fetch("/api/connect-peer", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ip, port, pairing_code: pairingCode }),
      });
      const data = (await res.json()) as { ok: boolean; message: string; devices: Device[] };
      if (!res.ok || !data.ok) {
        throw new Error(data.message || "QR connection failed");
      }
      writeStore(WEB_KEYS.pairedDevices, data.devices);
      return data.devices;
    }
    return api.pairWithPcLan(`${ip}:${port}`, pairingCode, webDevice().name);
  },

  pairRemoteDevice: async (params: {
    name: string;
    hostname: string;
    os_version: string;
    device_type: Device["device_type"];
    ip_address?: string;
  }): Promise<Device> => {
    if (isTauriRuntime()) {
      return invoke<Device>("pair_remote_device", {
        name: params.name,
        hostname: params.hostname,
        osVersion: params.os_version,
        deviceType: params.device_type,
        ipAddress: params.ip_address ?? null,
      });
    }
    const now = new Date().toISOString();
    const dev: Device = {
      id: `manual-${crypto.randomUUID().slice(0, 8)}`,
      name: params.name,
      hostname: params.hostname,
      os_version: params.os_version,
      device_type: params.device_type,
      group_name: "Remote Devices",
      ip_address: params.ip_address ?? null,
      status: "online",
      is_local: false,
      last_seen_at: now,
      created_at: now,
    };
    const list = readStore<Device[]>(WEB_KEYS.pairedDevices, []);
    list.push(dev);
    writeStore(WEB_KEYS.pairedDevices, list);
    return dev;
  },

  pairWithPcLan: async (
    pcIp: string,
    pairingCode: string,
    deviceName: string
  ): Promise<Device[]> => {
    const cleanHost = pcIp.trim().replace(/^https?:\/\//, "").replace(/\/+$/, "");
    const targetUrl = cleanHost.includes(":")
      ? `http://${cleanHost}/api/pair`
      : `http://${cleanHost}:17420/api/pair`;

    let mobileId = localStorage.getItem(WEB_KEYS.mobileDeviceId);
    if (!mobileId) {
      mobileId = `mobile-${crypto.randomUUID().slice(0, 8)}`;
      localStorage.setItem(WEB_KEYS.mobileDeviceId, mobileId);
    }

    const res = await fetch(targetUrl, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        device_id: mobileId,
        device_name: deviceName.trim() || webDevice().name,
        hostname: deviceName.trim() || "Mobile-Device",
        os_version: typeof navigator !== "undefined" ? navigator.platform || "Android/Mobile" : "Mobile",
        device_type: "laptop",
        pairing_code: pairingCode.trim(),
      }),
    });

    const data = (await res.json()) as { ok: boolean; message: string; devices: Device[] };
    if (!res.ok || !data.ok) {
      throw new Error(data.message || "Pairing failed");
    }

    const baseHost = cleanHost.includes(":") ? `http://${cleanHost}` : `http://${cleanHost}:17420`;
    localStorage.setItem(WEB_KEYS.pairedHost, baseHost);
    writeStore(WEB_KEYS.pairedDevices, data.devices);
    appendWebLog("INFO", "devices", `Paired with PC at ${baseHost}`);
    return data.devices;
  },

  removeDevice: async (deviceId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("remove_device", { deviceId });
    const list = readStore<Device[]>(WEB_KEYS.pairedDevices, []).filter((d) => d.id !== deviceId);
    writeStore(WEB_KEYS.pairedDevices, list);
  },

  listDevices: async (): Promise<Device[]> => {
    if (isTauriRuntime()) return invoke<Device[]>("list_devices");

    // 1. If opened from PC's local/LAN web server (port 17420) or paired with a PC LAN host, fetch live devices
    const pairedHost = localStorage.getItem(WEB_KEYS.pairedHost);
    const sameOriginApi =
      typeof location !== "undefined" && location.port === "17420" ? "" : pairedHost;

    if (sameOriginApi !== null) {
      try {
        const res = await fetch(`${sameOriginApi}/api/devices`);
        if (res.ok) {
          const live = (await res.json()) as Device[];
          writeStore(WEB_KEYS.pairedDevices, live);
          return live;
        }
      } catch {
        // Fallback to cached paired devices if PC is temporarily unreachable
      }
    }

    const cached = readStore<Device[]>(WEB_KEYS.pairedDevices, []);
    if (cached.length > 0) return cached;
    return [webDevice()];
  },

  scanLanDevices: async (): Promise<Device[]> => {
    if (isTauriRuntime()) return invoke<Device[]>("scan_lan_devices");

    const pairedHost = localStorage.getItem(WEB_KEYS.pairedHost);
    const sameOriginApi =
      typeof location !== "undefined" && location.port === "17420" ? "" : pairedHost;

    if (sameOriginApi !== null) {
      try {
        const res = await fetch(`${sameOriginApi}/api/scan`, { method: "POST" });
        if (res.ok) {
          const live = (await res.json()) as Device[];
          writeStore(WEB_KEYS.pairedDevices, live);
          return live;
        }
      } catch {
        // Ignore and fall back to listDevices
      }
    }
    return api.listDevices();
  },

  listTransfers: async (): Promise<TransferItem[]> => {
    if (isTauriRuntime()) return invoke<TransferItem[]>("list_transfers");
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/transfers");
        if (res.ok) return (await res.json()) as TransferItem[];
      } catch {
        // Ignore
      }
    }
    return [];
  },

  getReceiveDir: async (): Promise<string> => {
    if (isTauriRuntime()) return invoke<string>("get_receive_dir");
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/receive-dir");
        if (res.ok) {
          const data = (await res.json()) as { receive_dir: string };
          return data.receive_dir;
        }
      } catch {
        // Ignore
      }
    }
    return "Downloads\\NexaBackup_Received";
  },

  startLanTransfer: async (params: {
    target_ip: string;
    target_name: string;
    source_paths: string[];
    dest_folder?: string;
  }): Promise<TransferItem> => {
    if (isTauriRuntime()) {
      return invoke<TransferItem>("start_lan_transfer", {
        targetIp: params.target_ip,
        targetName: params.target_name,
        sourcePaths: params.source_paths,
        destFolder: params.dest_folder ?? null,
      });
    }
    const res = await fetch("/api/transfers/start", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(params),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || "Failed to start transfer");
    return data as TransferItem;
  },

  pauseLanTransfer: async (transferId: string): Promise<TransferItem> => {
    if (isTauriRuntime()) {
      return invoke<TransferItem>("pause_lan_transfer", { transferId });
    }
    const res = await fetch("/api/transfers/pause", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transfer_id: transferId }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || "Failed to pause transfer");
    return data as TransferItem;
  },

  resumeLanTransfer: async (transferId: string): Promise<TransferItem> => {
    if (isTauriRuntime()) {
      return invoke<TransferItem>("resume_lan_transfer", { transferId });
    }
    const res = await fetch("/api/transfers/resume", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transfer_id: transferId }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || "Failed to resume transfer");
    return data as TransferItem;
  },

  deleteLanTransfer: async (transferId: string): Promise<void> => {
    if (isTauriRuntime()) {
      return invoke<void>("delete_lan_transfer", { transferId });
    }
    await fetch("/api/transfers/delete", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transfer_id: transferId }),
    });
  },

  listJobs: async (): Promise<BackupJob[]> => {
    if (isTauriRuntime()) return invoke<BackupJob[]>("list_jobs");
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/jobs");
        if (res.ok) return (await res.json()) as BackupJob[];
      } catch {
        // Fallback
      }
    }
    return readStore<BackupJob[]>(WEB_KEYS.jobs, []);
  },

  createJob: async (input: CreateBackupJobInput): Promise<BackupJob> => {
    if (isTauriRuntime()) return invoke<BackupJob>("create_job", { input });
    if (typeof location !== "undefined" && location.port === "17420") {
      const res = await fetch("/api/jobs/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(input),
      });
      const data = await res.json();
      if (!res.ok) throw new Error(data.error || "Failed to create job");
      return data as BackupJob;
    }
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
    if (typeof location !== "undefined" && location.port === "17420") {
      await fetch("/api/jobs/delete", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId }),
      });
      return;
    }
    const jobs = readStore<BackupJob[]>(WEB_KEYS.jobs, []).filter((j) => j.id !== jobId);
    writeStore(WEB_KEYS.jobs, jobs);
  },

  startJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("start_job", { jobId });
    if (typeof location !== "undefined" && location.port === "17420") {
      const res = await fetch("/api/jobs/start", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId }),
      });
      if (!res.ok) {
        const data = await res.json().catch(() => ({}));
        throw new Error(data.error || "Failed to start job");
      }
    }
  },

  pauseJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("pause_job", { jobId });
    if (typeof location !== "undefined" && location.port === "17420") {
      await fetch("/api/jobs/pause", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId }),
      });
    }
  },

  resumeJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("resume_job", { jobId });
    if (typeof location !== "undefined" && location.port === "17420") {
      await fetch("/api/jobs/resume", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId }),
      });
    }
  },

  cancelJob: async (jobId: string): Promise<void> => {
    if (isTauriRuntime()) return invoke<void>("cancel_job", { jobId });
    if (typeof location !== "undefined" && location.port === "17420") {
      await fetch("/api/jobs/cancel", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId }),
      });
    }
  },

  setJobSchedule: async (jobId: string, scheduleLabel: string): Promise<void> => {
    if (isTauriRuntime()) {
      return invoke<void>("set_job_schedule", { jobId, scheduleLabel });
    }
    if (typeof location !== "undefined" && location.port === "17420") {
      const res = await fetch("/api/jobs/schedule", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ job_id: jobId, schedule_label: scheduleLabel }),
      });
      if (!res.ok) throw new Error("Failed to update schedule");
    }
  },

  getActiveProgress: async (): Promise<Record<string, BackupProgressEvent>> => {
    if (isTauriRuntime()) {
      return invoke<Record<string, BackupProgressEvent>>("get_active_progress");
    }
    if (typeof location !== "undefined" && location.port === "17420") {
      try {
        const res = await fetch("/api/progress");
        if (res.ok) return (await res.json()) as Record<string, BackupProgressEvent>;
      } catch {
        // Ignore
      }
    }
    return {};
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
