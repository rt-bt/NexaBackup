import React from "react";
import { Download, FileBarChart2 } from "lucide-react";
import type { BackupJob, BackupRun, LogEntry } from "@/types/nexa";
import { formatBytes, formatDate } from "@/lib/api";

interface ReportsPageProps {
  jobs: BackupJob[];
  runs: BackupRun[];
  logs: LogEntry[];
}

export const ReportsPage: React.FC<ReportsPageProps> = ({ jobs, runs, logs }) => {
  const exportRunsCsv = () => {
    const headers = [
      "Run ID",
      "Job Name",
      "Status",
      "Started At",
      "Finished At",
      "Total Files",
      "Processed Files",
      "Verified Files",
      "Skipped Files",
      "Failed Files",
      "Transferred Bytes",
    ];
    const rows = runs.map((r) => [
      r.id,
      `"${r.job_name.replace(/"/g, '""')}"`,
      r.status,
      r.started_at,
      r.finished_at ?? "",
      r.total_files,
      r.processed_files,
      r.verified_files,
      r.skipped_files,
      r.failed_files,
      r.transferred_bytes,
    ]);
    const csv = [headers.join(","), ...rows.map((row) => row.join(","))].join("\n");
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `nexabackup-report-${new Date().toISOString().slice(0, 10)}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-6">
      <div className="bg-card border rounded-lg p-4 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <FileBarChart2 className="w-4 h-4 text-primary" />
          <div>
            <h2 className="text-sm font-semibold">Backup & Verification Reports</h2>
            <p className="text-xs text-muted-foreground">
              Generated directly from SQLite run history and verification records.
            </p>
          </div>
        </div>
        <button
          disabled={runs.length === 0}
          onClick={exportRunsCsv}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-45"
        >
          <Download className="w-3.5 h-3.5" />
          Export CSV
        </button>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="bg-card border rounded-lg p-4">
          <div className="text-xs text-muted-foreground">Total Jobs</div>
          <div className="text-xl font-semibold mt-1">{jobs.length}</div>
        </div>
        <div className="bg-card border rounded-lg p-4">
          <div className="text-xs text-muted-foreground">Total Recorded Runs</div>
          <div className="text-xl font-semibold mt-1">{runs.length}</div>
        </div>
        <div className="bg-card border rounded-lg p-4">
          <div className="text-xs text-muted-foreground">Total Verified Data</div>
          <div className="text-xl font-semibold mt-1">
            {formatBytes(runs.reduce((acc, r) => acc + r.transferred_bytes, 0))}
          </div>
        </div>
      </div>

      {/* System Audit Logs */}
      <div className="bg-card border rounded-lg overflow-hidden">
        <div className="px-4 py-3 border-b text-xs font-semibold">
          Recent Structured Logs ({logs.length})
        </div>
        <div className="max-h-96 overflow-y-auto divide-y font-mono text-[11px]">
          {logs.map((l) => (
            <div key={l.id} className="px-4 py-2 flex items-start gap-3">
              <span className="text-muted-foreground shrink-0">{formatDate(l.created_at)}</span>
              <span
                className={`font-semibold shrink-0 w-12 ${
                  l.level === "ERROR"
                    ? "text-red-600"
                    : l.level === "WARN"
                    ? "text-amber-600"
                    : "text-blue-600"
                }`}
              >
                {l.level}
              </span>
              <span className="text-muted-foreground shrink-0">[{l.category}]</span>
              <span className="break-all">{l.message}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
