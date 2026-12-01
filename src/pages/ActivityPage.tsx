import React, { useState } from "react";
import { AlertTriangle, Pause, Play, Square } from "lucide-react";
import type { BackupFileIssue, BackupProgressEvent, BackupRun } from "@/types/nexa";
import { api, formatBytes, formatDate, formatSpeed } from "@/lib/api";
import { JobStatusBadge } from "@/components/StatusBadge";

interface ActivityPageProps {
  activeProgress: Record<string, BackupProgressEvent>;
  runs: BackupRun[];
  onPause: (jobId: string) => void;
  onResume: (jobId: string) => void;
  onCancel: (jobId: string) => void;
}

export const ActivityPage: React.FC<ActivityPageProps> = ({
  activeProgress,
  runs,
  onPause,
  onResume,
  onCancel,
}) => {
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [issues, setIssues] = useState<BackupFileIssue[]>([]);
  const [filter, setFilter] = useState("");

  const activeList = Object.values(activeProgress).filter(
    (p) => p.status === "running" || p.status === "paused"
  );

  const loadIssues = async (runId: string) => {
    setSelectedRunId(runId);
    try {
      const res = await api.listFileIssues(runId);
      setIssues(res);
    } catch {
      setIssues([]);
    }
  };

  const filteredRuns = runs.filter(
    (r) =>
      r.job_name.toLowerCase().includes(filter.toLowerCase()) ||
      r.status.toLowerCase().includes(filter.toLowerCase())
  );

  return (
    <div className="space-y-6">
      {/* Live Active Transfers */}
      <div className="bg-card border rounded-lg overflow-hidden">
        <div className="px-4 py-3 border-b">
          <h2 className="text-sm font-semibold">Live Transfers ({activeList.length})</h2>
        </div>
        {activeList.length === 0 ? (
          <div className="p-6 text-center text-xs text-muted-foreground">
            No backups are currently running.
          </div>
        ) : (
          <div className="divide-y">
            {activeList.map((p) => (
              <div key={p.job_id} className="p-4 space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold">{p.job_name}</span>
                    <JobStatusBadge status={p.status} />
                  </div>
                  <div className="flex items-center gap-1.5">
                    {p.status === "running" ? (
                      <button
                        onClick={() => onPause(p.job_id)}
                        className="px-2 py-1 rounded border text-xs inline-flex items-center gap-1 hover:bg-muted"
                      >
                        <Pause className="w-3 h-3" /> Pause
                      </button>
                    ) : (
                      <button
                        onClick={() => onResume(p.job_id)}
                        className="px-2 py-1 rounded border text-xs inline-flex items-center gap-1 hover:bg-muted"
                      >
                        <Play className="w-3 h-3" /> Resume
                      </button>
                    )}
                    <button
                      onClick={() => onCancel(p.job_id)}
                      className="px-2 py-1 rounded border text-xs text-red-600 inline-flex items-center gap-1 hover:bg-muted"
                    >
                      <Square className="w-3 h-3" /> Cancel
                    </button>
                  </div>
                </div>
                <div className="h-2 w-full rounded-full bg-muted overflow-hidden">
                  <div
                    className="h-full bg-primary transition-all duration-150"
                    style={{ width: `${p.percent.toFixed(1)}%` }}
                  />
                </div>
                <div className="flex flex-wrap justify-between text-[11px] text-muted-foreground gap-2">
                  <span className="font-mono truncate max-w-md">
                    {p.current_file || "Scanning..."}
                  </span>
                  <span>
                    {p.processed_files}/{p.total_files} files · {formatBytes(p.transferred_bytes)} /{" "}
                    {formatBytes(p.total_bytes)} · {formatSpeed(p.speed_bytes_per_sec)}
                  </span>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Run History */}
      <div className="bg-card border rounded-lg overflow-hidden">
        <div className="px-4 py-3 border-b flex items-center justify-between gap-3">
          <h2 className="text-sm font-semibold">Run History</h2>
          <input
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            placeholder="Filter by job or status..."
            className="px-3 py-1 rounded-md border bg-background text-xs w-56"
          />
        </div>
        {filteredRuns.length === 0 ? (
          <div className="p-6 text-center text-xs text-muted-foreground">
            No matching backup runs found.
          </div>
        ) : (
          <table className="w-full text-left text-xs">
            <thead className="bg-muted/50 border-b text-muted-foreground">
              <tr>
                <th className="px-4 py-2 font-medium">Job</th>
                <th className="px-4 py-2 font-medium">Started</th>
                <th className="px-4 py-2 font-medium">Files</th>
                <th className="px-4 py-2 font-medium">Verified</th>
                <th className="px-4 py-2 font-medium">Skipped / Failed</th>
                <th className="px-4 py-2 font-medium">Transferred</th>
                <th className="px-4 py-2 font-medium">Status</th>
                <th className="px-4 py-2 font-medium text-right">Issues</th>
              </tr>
            </thead>
            <tbody className="divide-y">
              {filteredRuns.map((run) => (
                <tr key={run.id} className="hover:bg-muted/30">
                  <td className="px-4 py-2.5 font-medium">{run.job_name}</td>
                  <td className="px-4 py-2.5 text-muted-foreground">
                    {formatDate(run.started_at)}
                  </td>
                  <td className="px-4 py-2.5">
                    {run.processed_files}/{run.total_files}
                  </td>
                  <td className="px-4 py-2.5">{run.verified_files}</td>
                  <td className="px-4 py-2.5">
                    {run.skipped_files} / {run.failed_files}
                  </td>
                  <td className="px-4 py-2.5">{formatBytes(run.transferred_bytes)}</td>
                  <td className="px-4 py-2.5">
                    <JobStatusBadge status={run.status} />
                  </td>
                  <td className="px-4 py-2.5 text-right">
                    {run.skipped_files + run.failed_files > 0 ? (
                      <button
                        onClick={() => loadIssues(run.id)}
                        className="inline-flex items-center gap-1 text-amber-600 hover:underline"
                      >
                        <AlertTriangle className="w-3.5 h-3.5" />
                        View ({run.skipped_files + run.failed_files})
                      </button>
                    ) : (
                      <span className="text-muted-foreground">None</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* File Issues Drawer */}
      {selectedRunId && (
        <div className="bg-card border rounded-lg overflow-hidden">
          <div className="px-4 py-3 border-b flex items-center justify-between">
            <h3 className="text-xs font-semibold">
              Skipped & Failed Files for Run {selectedRunId.slice(0, 8)}
            </h3>
            <button
              onClick={() => setSelectedRunId(null)}
              className="text-xs text-muted-foreground hover:text-foreground"
            >
              Close
            </button>
          </div>
          <div className="divide-y max-h-64 overflow-y-auto">
            {issues.map((iss) => (
              <div key={iss.id} className="px-4 py-2 text-xs">
                <div className="font-mono text-[11px] truncate">{iss.file_path}</div>
                <div className="text-muted-foreground">
                  [{iss.issue_type}] {iss.reason}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
