import React, { useState } from "react";
import { RotateCcw } from "lucide-react";
import type { BackupJob, BackupRun } from "@/types/nexa";
import { formatBytes, formatDate } from "@/lib/api";

interface RestorePageProps {
  jobs: BackupJob[];
  runs: BackupRun[];
}

export const RestorePage: React.FC<RestorePageProps> = ({ jobs, runs }) => {
  const [selectedJobId, setSelectedJobId] = useState<string>(jobs[0]?.id ?? "");
  const completedRuns = runs.filter(
    (r) => r.job_id === selectedJobId && r.status === "completed"
  );

  return (
    <div className="space-y-6">
      <div className="bg-card border rounded-lg p-5 space-y-4">
        <div className="flex items-center gap-2">
          <RotateCcw className="w-4 h-4 text-primary" />
          <h2 className="text-sm font-semibold">Restore Backup</h2>
        </div>
        <p className="text-xs text-muted-foreground">
          Select a backup job and verified restore point. Full 7-step restore wizard (selective file/folder restore, conflict resolution, and alternate device target) is scheduled for Phase 7; meanwhile, verified backups are stored directly in their destination folder in clean original hierarchy.
        </p>

        <div className="max-w-md">
          <label className="block text-xs font-medium mb-1">Select Backup Job</label>
          <select
            value={selectedJobId}
            onChange={(e) => setSelectedJobId(e.target.value)}
            className="w-full px-3 py-2 rounded-md border bg-background text-xs"
          >
            {jobs.length === 0 && <option value="">No jobs available</option>}
            {jobs.map((j) => (
              <option key={j.id} value={j.id}>
                {j.name} ({j.destination_path})
              </option>
            ))}
          </select>
        </div>

        <div className="border rounded-md divide-y">
          {completedRuns.length === 0 ? (
            <div className="p-6 text-center text-xs text-muted-foreground">
              No completed restore points found for the selected job.
            </div>
          ) : (
            completedRuns.map((r) => (
              <div key={r.id} className="px-4 py-3 flex items-center justify-between text-xs">
                <div>
                  <div className="font-medium">
                    Restore Point · {formatDate(r.finished_at ?? r.started_at)}
                  </div>
                  <div className="text-[11px] text-muted-foreground">
                    {r.processed_files} files ({formatBytes(r.transferred_bytes)}) ·{" "}
                    {r.verified_files} BLAKE3 verified
                  </div>
                </div>
                <span className="px-2 py-0.5 rounded bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300 text-[11px] font-medium">
                  Verified Ready
                </span>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
