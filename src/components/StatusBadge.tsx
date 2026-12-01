import React from "react";
import type { DeviceStatus, JobStatus } from "@/types/nexa";

export const JobStatusBadge: React.FC<{ status: JobStatus }> = ({ status }) => {
  const styles: Record<JobStatus, string> = {
    idle: "bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-300",
    running: "bg-blue-100 text-blue-700 dark:bg-blue-950 dark:text-blue-300",
    paused: "bg-amber-100 text-amber-700 dark:bg-amber-950 dark:text-amber-300",
    completed: "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300",
    failed: "bg-red-100 text-red-700 dark:bg-red-950 dark:text-red-300",
    interrupted: "bg-amber-100 text-amber-700 dark:bg-amber-950 dark:text-amber-300",
    cancelled: "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400",
  };

  return (
    <span
      className={`inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium capitalize ${
        styles[status] || styles.idle
      }`}
    >
      {status}
    </span>
  );
};

export const DeviceStatusBadge: React.FC<{ status: DeviceStatus }> = ({ status }) => {
  const styles: Record<DeviceStatus, string> = {
    online: "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300",
    offline: "bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400",
    pairing_pending: "bg-amber-100 text-amber-700 dark:bg-amber-950 dark:text-amber-300",
  };

  return (
    <span
      className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium capitalize ${
        styles[status]
      }`}
    >
      <span
        className={`w-1.5 h-1.5 rounded-full ${
          status === "online" ? "bg-emerald-500" : status === "pairing_pending" ? "bg-amber-500" : "bg-slate-400"
        }`}
      />
      {status.replace("_", " ")}
    </span>
  );
};
