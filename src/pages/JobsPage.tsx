import React from "react";
import { Pause, Play, Plus, RotateCcw, ShieldOff, Square, Trash2 } from "lucide-react";
import type { BackupJob, BackupProgressEvent, NavSection } from "@/types/nexa";
import { formatBytes, formatDate } from "@/lib/api";
import { JobStatusBadge } from "@/components/StatusBadge";

interface JobsPageProps {
  jobs: BackupJob[];
  activeProgress: Record<string, BackupProgressEvent>;
  onNavigate: (section: NavSection) => void;
  onStart: (jobId: string) => void;
  onPause: (jobId: string) => void;
  onResume: (jobId: string) => void;
  onCancel: (jobId: string) => void;
  onStopAuto?: (jobId: string) => void;
  onDelete: (jobId: string) => void;
}

export const JobsPage: React.FC<JobsPageProps> = ({
  jobs,
  activeProgress,
  onNavigate,
  onStart,
  onPause,
  onResume,
  onCancel,
  onStopAuto,
  onDelete,
}) => {
  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-sm font-semibold">Configured Backup Jobs</h2>
          <p className="text-xs text-muted-foreground">
            Manage, start, pause, or inspect your backup jobs.
          </p>
        </div>
        <button
          onClick={() => onNavigate("backup")}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
        >
          <Plus className="w-3.5 h-3.5" />
          New Job
        </button>
      </div>

      <div className="bg-card border rounded-lg overflow-hidden">
        {jobs.length === 0 ? (
          <div className="p-10 text-center text-xs text-muted-foreground">
            No backup jobs configured yet. Click <strong>New Job</strong> to create your first backup.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead className="bg-muted/50 border-b text-muted-foreground">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Job Name</th>
                  <th className="px-4 py-2.5 font-medium">Source → Destination</th>
                  <th className="px-4 py-2.5 font-medium">Type</th>
                  <th className="px-4 py-2.5 font-medium">Schedule</th>
                  <th className="px-4 py-2.5 font-medium">Last Run</th>
                  <th className="px-4 py-2.5 font-medium">Size</th>
                  <th className="px-4 py-2.5 font-medium">Status / Progress</th>
                  <th className="px-4 py-2.5 font-medium text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y">
                {jobs.map((job) => {
                  const prog = activeProgress[job.id];
                  const status = prog?.status ?? job.status;
                  const isRunning = status === "running";
                  const isPaused = status === "paused";
                  const isAuto = job.schedule_label.toLowerCase() !== "manual";
                  const pct = prog
                    ? Math.min(100, Math.max(0, prog.percent))
                    : status === "completed"
                    ? 100
                    : 0;
                  return (
                    <tr key={job.id} className="hover:bg-muted/30">
                      <td className="px-4 py-3 font-medium">
                        <div>{job.name}</div>
                        <div className="text-[10px] text-muted-foreground uppercase">
                          {job.backup_format || "direct"}
                        </div>
                      </td>
                      <td className="px-4 py-3 font-mono text-[11px] max-w-xs truncate">
                        {job.source_paths.join(", ")} → {job.destination_path}
                      </td>
                      <td className="px-4 py-3 capitalize">{job.backup_type}</td>
                      <td className="px-4 py-3">
                        <div className="flex items-center gap-1.5">
                          <span className={isAuto ? "font-medium text-primary" : "text-muted-foreground"}>
                            {job.schedule_label}
                          </span>
                          {isAuto && onStopAuto && (
                            <button
                              onClick={() => onStopAuto(job.id)}
                              title="Stop Auto-Backup (Switch to Manual)"
                              className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded border text-[10px] text-red-600 hover:bg-red-50 dark:hover:bg-red-950/30"
                            >
                              <ShieldOff className="w-3 h-3" />
                              Stop Auto
                            </button>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-3 text-muted-foreground">
                        {formatDate(job.last_run_at)}
                      </td>
                      <td className="px-4 py-3">{formatBytes(job.last_size_bytes)}</td>
                      <td className="px-4 py-3 min-w-[170px]">
                        <div className="space-y-1">
                          <div className="flex items-center justify-between gap-2">
                            <JobStatusBadge status={status} />
                            <span className="text-[11px] font-mono text-muted-foreground">
                              {pct.toFixed(0)}%
                            </span>
                          </div>
                          <div className="w-full h-1.5 bg-muted rounded-full overflow-hidden">
                            <div
                              className={`h-full transition-all ${
                                status === "completed"
                                  ? "bg-emerald-500"
                                  : status === "failed" || status === "cancelled"
                                  ? "bg-red-500"
                                  : status === "paused"
                                  ? "bg-amber-500"
                                  : isRunning
                                  ? "bg-primary animate-pulse"
                                  : "bg-muted-foreground/30"
                              }`}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                          {prog && (isRunning || isPaused) && prog.current_file && (
                            <div className="text-[10px] text-muted-foreground font-mono truncate max-w-[165px]">
                              {prog.processed_files}/{prog.total_files} · {prog.current_file}
                            </div>
                          )}
                        </div>
                      </td>
                      <td className="px-4 py-3 text-right">
                        <div className="inline-flex items-center gap-1">
                          {!isRunning && !isPaused && (
                            <button
                              onClick={() => onStart(job.id)}
                              title="Start Backup"
                              className="p-1.5 rounded hover:bg-muted text-primary"
                            >
                              <Play className="w-3.5 h-3.5" />
                            </button>
                          )}
                          {isRunning && (
                            <button
                              onClick={() => onPause(job.id)}
                              title="Pause"
                              className="p-1.5 rounded hover:bg-muted text-amber-600"
                            >
                              <Pause className="w-3.5 h-3.5" />
                            </button>
                          )}
                          {isPaused && (
                            <button
                              onClick={() => onResume(job.id)}
                              title="Resume"
                              className="p-1.5 rounded hover:bg-muted text-emerald-600"
                            >
                              <RotateCcw className="w-3.5 h-3.5" />
                            </button>
                          )}
                          {(isRunning || isPaused) && (
                            <button
                              onClick={() => onCancel(job.id)}
                              title="Cancel"
                              className="p-1.5 rounded hover:bg-muted text-red-600"
                            >
                              <Square className="w-3.5 h-3.5" />
                            </button>
                          )}
                          {!isRunning && !isPaused && (
                            <button
                              onClick={() => onDelete(job.id)}
                              title="Delete Job"
                              className="p-1.5 rounded hover:bg-muted text-muted-foreground hover:text-red-600"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
};
