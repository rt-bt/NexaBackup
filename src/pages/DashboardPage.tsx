import React from "react";
import {
  Activity,
  CheckCircle2,
  Clock,
  Download,
  FolderPlus,
  HardDrive,
  Laptop,
  Play,
  Plus,
  Smartphone,
  XCircle,
} from "lucide-react";
import type {
  BackupJob,
  BackupRun,
  DashboardStats,
  Device,
  NavSection,
  VolumeInfo,
} from "@/types/nexa";
import { formatBytes, formatDate, isTauriRuntime } from "@/lib/api";
import { DeviceStatusBadge, JobStatusBadge } from "@/components/StatusBadge";

interface DashboardPageProps {
  stats: DashboardStats | null;
  devices: Device[];
  jobs: BackupJob[];
  runs: BackupRun[];
  volumes: VolumeInfo[];
  onNavigate: (section: NavSection) => void;
  onStartJob: (jobId: string) => void;
}

export const DashboardPage: React.FC<DashboardPageProps> = ({
  stats,
  devices,
  jobs,
  runs,
  volumes,
  onNavigate,
  onStartJob,
}) => {
  const s = stats ?? {
    total_devices: 0,
    online_devices: 0,
    offline_devices: 0,
    total_backup_bytes: 0,
    total_storage_used_bytes: 0,
    total_jobs: 0,
    running_jobs: 0,
    completed_jobs: 0,
    failed_jobs: 0,
    paused_jobs: 0,
    last_backup_at: null,
    next_scheduled_at: null,
  };

  const firstRunnableJob = jobs.find((j) => j.status !== "running");
  const isDesktop = isTauriRuntime();

  return (
    <div className="space-y-6">
      {!isDesktop && (
        <div className="bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 rounded-lg p-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-blue-900 dark:text-blue-200">
              NexaBackup Windows Desktop Setup
            </h2>
            <p className="text-xs text-blue-700 dark:text-blue-300">
              Download and run the automated Windows setup to install NexaBackup, auto-configure defaults, enable full C:\ / D:\ drive &amp; VSS backups, and open locally in your browser &amp; desktop.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2 shrink-0">
            <a
              href="https://drive.usercontent.google.com/download?id=1P-PSlhtXWraW6ygWODRWAVPLoUCvt1z0&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-md bg-primary text-primary-foreground text-xs font-medium hover:opacity-95"
            >
              <Download className="w-4 h-4" />
              Download Windows (.msi)
            </a>
            <a
              href="https://drive.usercontent.google.com/download?id=1k3hFCDW-eAaKNxhqDWFR1EjlqvUPxBmq&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-md border bg-card hover:bg-muted text-xs font-medium"
            >
              <Download className="w-4 h-4 text-primary" />
              Download Windows (.exe)
            </a>
            <a
              href="https://drive.usercontent.google.com/download?id=1rvtJfeDL5ClnEUIT4t5suGCDDlblaitK&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-md border bg-card hover:bg-muted text-xs font-medium"
            >
              <Smartphone className="w-4 h-4 text-emerald-600" />
              Download Android (.apk)
            </a>
          </div>
        </div>
      )}
      {/* Quick Actions Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 bg-card border rounded-lg p-4">
        <div>
          <h2 className="text-sm font-semibold">Protection Overview</h2>
          <p className="text-xs text-muted-foreground">
            Last verified backup: {formatDate(s.last_backup_at)} · Next scheduled:{" "}
            {s.next_scheduled_at ? formatDate(s.next_scheduled_at) : "Manual / None"}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            disabled={!firstRunnableJob}
            onClick={() => firstRunnableJob && onStartJob(firstRunnableJob.id)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-45 hover:opacity-95 transition-opacity"
          >
            <Play className="w-3.5 h-3.5" />
            Backup Now
          </button>
          <button
            onClick={() => onNavigate("backup")}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
          >
            <FolderPlus className="w-3.5 h-3.5" />
            Create Backup
          </button>
          <button
            onClick={() => onNavigate("devices")}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Device
          </button>
        </div>
      </div>

      {/* KPI Grid */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard
          title="Protected Devices"
          value={String(s.total_devices)}
          detail={`${s.online_devices} online · ${s.offline_devices} offline`}
          icon={<Laptop className="w-4 h-4 text-blue-600" />}
        />
        <StatCard
          title="Total Backup Data"
          value={formatBytes(s.total_backup_bytes)}
          detail={`${s.total_jobs} configured job${s.total_jobs === 1 ? "" : "s"}`}
          icon={<HardDrive className="w-4 h-4 text-indigo-600" />}
        />
        <StatCard
          title="Completed / Running"
          value={`${s.completed_jobs} / ${s.running_jobs}`}
          detail={`${s.paused_jobs} paused`}
          icon={<CheckCircle2 className="w-4 h-4 text-emerald-600" />}
        />
        <StatCard
          title="Failed Jobs"
          value={String(s.failed_jobs)}
          detail={s.failed_jobs === 0 ? "All backups healthy" : "Attention required"}
          icon={
            s.failed_jobs === 0 ? (
              <Clock className="w-4 h-4 text-slate-500" />
            ) : (
              <XCircle className="w-4 h-4 text-red-600" />
            )
          }
        />
      </div>

      {/* Middle Row: Recent Activity + Device Status */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <div className="lg:col-span-2 bg-card border rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Activity className="w-4 h-4 text-primary" />
              <h3 className="text-sm font-semibold">Recent Backup Activity</h3>
            </div>
            <button
              onClick={() => onNavigate("activity")}
              className="text-xs text-primary hover:underline"
            >
              View Activity
            </button>
          </div>
          {runs.length === 0 ? (
            <div className="p-8 text-center text-xs text-muted-foreground">
              No backup runs yet. Create a backup job to start protecting your files.
            </div>
          ) : (
            <div className="divide-y">
              {runs.slice(0, 6).map((run) => (
                <div
                  key={run.id}
                  className="px-4 py-3 flex items-center justify-between gap-3 text-xs"
                >
                  <div className="min-w-0">
                    <div className="font-medium truncate">{run.job_name}</div>
                    <div className="text-[11px] text-muted-foreground">
                      {formatDate(run.started_at)} · {run.processed_files}/{run.total_files} files ·{" "}
                      {formatBytes(run.transferred_bytes)}
                    </div>
                  </div>
                  <JobStatusBadge status={run.status} />
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="bg-card border rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b flex items-center justify-between">
            <h3 className="text-sm font-semibold">Devices</h3>
            <button
              onClick={() => onNavigate("devices")}
              className="text-xs text-primary hover:underline"
            >
              Manage
            </button>
          </div>
          <div className="divide-y">
            {devices.map((dev) => (
              <div key={dev.id} className="px-4 py-3 flex items-center justify-between gap-2 text-xs">
                <div className="min-w-0">
                  <div className="font-medium truncate">{dev.name}</div>
                  <div className="text-[11px] text-muted-foreground truncate">
                    {dev.os_version}
                  </div>
                </div>
                <DeviceStatusBadge status={dev.status} />
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Local Storage Volumes Overview */}
      <div className="bg-card border rounded-lg overflow-hidden">
        <div className="px-4 py-3 border-b flex items-center justify-between">
          <h3 className="text-sm font-semibold">Local Volumes & Storage</h3>
          <button
            onClick={() => onNavigate("storage")}
            className="text-xs text-primary hover:underline"
          >
            Storage Details
          </button>
        </div>
        <div className="p-4 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
          {volumes.map((vol) => {
            const used = Math.max(0, vol.total_bytes - vol.available_bytes);
            const pct = vol.total_bytes > 0 ? Math.round((used / vol.total_bytes) * 100) : 0;
            return (
              <div key={vol.mount_point} className="border rounded-md p-3 bg-background">
                <div className="flex items-center justify-between text-xs font-medium">
                  <span className="truncate">
                    {vol.mount_point} {vol.name ? `(${vol.name})` : ""}
                  </span>
                  <span className="text-muted-foreground">{vol.file_system}</span>
                </div>
                <div className="mt-2 h-1.5 w-full rounded-full bg-muted overflow-hidden">
                  <div
                    className={`h-full rounded-full ${
                      pct > 90 ? "bg-red-500" : pct > 75 ? "bg-amber-500" : "bg-primary"
                    }`}
                    style={{ width: `${pct}%` }}
                  />
                </div>
                <div className="mt-1.5 flex justify-between text-[11px] text-muted-foreground">
                  <span>{formatBytes(vol.available_bytes)} free</span>
                  <span>{formatBytes(vol.total_bytes)} total</span>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
};

const StatCard: React.FC<{
  title: string;
  value: string;
  detail: string;
  icon: React.ReactNode;
}> = ({ title, value, detail, icon }) => (
  <div className="bg-card border rounded-lg p-4">
    <div className="flex items-center justify-between">
      <span className="text-xs font-medium text-muted-foreground">{title}</span>
      {icon}
    </div>
    <div className="mt-2 text-2xl font-semibold tracking-tight">{value}</div>
    <div className="mt-1 text-[11px] text-muted-foreground truncate">{detail}</div>
  </div>
);
