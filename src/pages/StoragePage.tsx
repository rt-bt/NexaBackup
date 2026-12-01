import React, { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderPlus, HardDrive } from "lucide-react";
import type { StorageLocation, VolumeInfo } from "@/types/nexa";
import { api, formatBytes } from "@/lib/api";

interface StoragePageProps {
  volumes: VolumeInfo[];
  locations: StorageLocation[];
  onRefresh: () => void;
}

export const StoragePage: React.FC<StoragePageProps> = ({
  volumes,
  locations,
  onRefresh,
}) => {
  const [adding, setAdding] = useState(false);

  const handleAddLocation = async () => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select Backup Storage Folder",
    });
    if (typeof selected === "string") {
      setAdding(true);
      try {
        const label = selected.split("\\").filter(Boolean).pop() || selected;
        await api.addStorageLocation(label, selected, "local");
        onRefresh();
      } finally {
        setAdding(false);
      }
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-sm font-semibold">Storage Locations & Volumes</h2>
          <p className="text-xs text-muted-foreground">
            Monitor available disk capacity and registered backup destinations.
          </p>
        </div>
        <button
          disabled={adding}
          onClick={handleAddLocation}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
        >
          <FolderPlus className="w-3.5 h-3.5" />
          Add Storage Location
        </button>
      </div>

      {/* Registered Storage Locations */}
      <div className="bg-card border rounded-lg overflow-hidden">
        <div className="px-4 py-3 border-b text-xs font-semibold">
          Registered Backup Destinations ({locations.length})
        </div>
        {locations.length === 0 ? (
          <div className="p-6 text-center text-xs text-muted-foreground">
            No custom storage locations registered yet.
          </div>
        ) : (
          <div className="divide-y">
            {locations.map((loc) => (
              <div key={loc.id} className="px-4 py-3 flex items-center justify-between text-xs">
                <div>
                  <div className="font-medium">{loc.name}</div>
                  <div className="font-mono text-[11px] text-muted-foreground">{loc.path}</div>
                </div>
                <span
                  className={`px-2 py-0.5 rounded-full text-[11px] font-medium ${
                    loc.is_writable
                      ? "bg-emerald-100 text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300"
                      : "bg-red-100 text-red-700"
                  }`}
                >
                  {loc.is_writable ? "Accessible" : "Offline"}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Detected Windows Volumes */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
        {volumes.map((v) => {
          const used = Math.max(0, v.total_bytes - v.available_bytes);
          const pct = v.total_bytes > 0 ? Math.round((used / v.total_bytes) * 100) : 0;
          return (
            <div key={v.mount_point} className="bg-card border rounded-lg p-4 space-y-2">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2 text-xs font-semibold">
                  <HardDrive className="w-4 h-4 text-primary" />
                  <span>
                    {v.mount_point} {v.name ? `(${v.name})` : ""}
                  </span>
                </div>
                <span className="text-[11px] text-muted-foreground">
                  {v.is_removable ? "Removable" : "Fixed"} · {v.file_system}
                </span>
              </div>
              <div className="h-2 w-full rounded-full bg-muted overflow-hidden">
                <div
                  className={`h-full rounded-full ${
                    pct > 90 ? "bg-red-500" : pct > 75 ? "bg-amber-500" : "bg-primary"
                  }`}
                  style={{ width: `${pct}%` }}
                />
              </div>
              <div className="flex justify-between text-[11px] text-muted-foreground">
                <span>{formatBytes(used)} used</span>
                <span>{formatBytes(v.available_bytes)} free / {formatBytes(v.total_bytes)}</span>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};
