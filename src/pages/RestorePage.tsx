import React, { useCallback, useEffect, useState } from "react";
import { Lock, LockOpen, RotateCcw, Trash2 } from "lucide-react";
import type { BackupJob, BackupRun, BackupSnapshot } from "@/types/nexa";
import { api, formatBytes, formatDate } from "@/lib/api";

interface RestorePageProps {
  jobs: BackupJob[];
  runs: BackupRun[];
}

export const RestorePage: React.FC<RestorePageProps> = ({ jobs, runs }) => {
  const [selectedJobId, setSelectedJobId] = useState<string>(jobs[0]?.id ?? "");
  const [snapshots, setSnapshots] = useState<BackupSnapshot[]>([]);
  const [cleaning, setCleaning] = useState(false);

  const loadSnapshots = useCallback(async () => {
    const list = await api.listBackupSnapshots().catch(() => []);
    setSnapshots(list);
  }, []);

  useEffect(() => {
    loadSnapshots();
  }, [loadSnapshots]);

  const handleToggleProtect = async (snap: BackupSnapshot) => {
    await api.setSnapshotProtected(snap.path, !snap.protected).catch(() => {});
    await loadSnapshots();
  };

  const handleCleanup = async () => {
    setCleaning(true);
    try {
      await api.runRetentionCleanup();
      await loadSnapshots();
    } finally {
      setCleaning(false);
    }
  };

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

      {/* Day-Wise Backup Folders & 50-Day Auto-Delete / Protect Manager */}
      <div className="bg-card border rounded-lg p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">
              Day-Wise Backups &amp; 50-Day Retention ({snapshots.length})
            </h3>
            <p className="text-xs text-muted-foreground">
              Unprotected backups are auto-deleted after 50 days. Mark any backup as{" "}
              <strong>Protected</strong> to keep it permanently.
            </p>
          </div>
          <button
            type="button"
            disabled={cleaning}
            onClick={handleCleanup}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent disabled:opacity-60"
          >
            <Trash2 className="w-3.5 h-3.5 text-red-600" />
            {cleaning ? "Cleaning..." : "Clean Expired (>50d) Now"}
          </button>
        </div>

        <div className="border rounded-md divide-y">
          {snapshots.length === 0 ? (
            <div className="p-6 text-center text-xs text-muted-foreground">
              No day-wise backup folders found yet. Backups are saved under YYYY-MM-DD folders automatically.
            </div>
          ) : (
            snapshots.map((snap) => (
              <div
                key={snap.path}
                className="px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs"
              >
                <div className="min-w-0 flex-1">
                  <div className="font-semibold flex items-center gap-2">
                    <span className="font-mono px-1.5 py-0.5 rounded bg-muted text-[11px]">
                      {snap.day_folder}
                    </span>
                    <span className="truncate">{snap.job_name}</span>
                  </div>
                  <div className="text-[11px] text-muted-foreground mt-0.5 font-mono truncate">
                    {snap.path} · {formatBytes(snap.size_bytes)} · {snap.age_days}d old
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <span
                    className={`px-2 py-0.5 rounded text-[11px] font-medium ${
                      snap.protected
                        ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-950/40 dark:text-emerald-300"
                        : "bg-amber-100 text-amber-700 dark:bg-amber-950/40 dark:text-amber-300"
                    }`}
                  >
                    {snap.protected
                      ? "Protected (Keep >50d)"
                      : `Auto-delete in ${Math.max(0, snap.auto_delete_in_days)}d`}
                  </span>
                  <button
                    type="button"
                    onClick={() => handleToggleProtect(snap)}
                    className="inline-flex items-center gap-1 px-2.5 py-1 rounded border text-xs font-medium hover:bg-accent"
                  >
                    {snap.protected ? (
                      <>
                        <LockOpen className="w-3.5 h-3.5" />
                        Allow 50d Delete
                      </>
                    ) : (
                      <>
                        <Lock className="w-3.5 h-3.5 text-emerald-600" />
                        Protect (Keep)
                      </>
                    )}
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
