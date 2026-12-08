import React, { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowRightLeft,
  FolderOpen,
  Pause,
  Play,
  Plus,
  Send,
  Trash2,
  Zap,
} from "lucide-react";
import type { Device, TransferItem } from "@/types/nexa";
import { api, formatBytes, isTauriRuntime } from "@/lib/api";

interface TransferPageProps {
  devices: Device[];
  initialTargetIp?: string;
}

export const TransferPage: React.FC<TransferPageProps> = ({
  devices,
  initialTargetIp,
}) => {
  const isDesktop = isTauriRuntime();
  const isLocalWeb = typeof location !== "undefined" && location.port === "17420";
  const hasHostAccess = isDesktop || isLocalWeb;
  const remoteDevices = devices.filter((d) => !d.is_local && d.ip_address);

  const [targetIp, setTargetIp] = useState(
    initialTargetIp || remoteDevices[0]?.ip_address || ""
  );
  const [destFolder, setDestFolder] = useState("");
  const [sourcePaths, setSourcePaths] = useState<string[]>([]);
  const [manualPath, setManualPath] = useState("");
  const [receiveDir, setReceiveDir] = useState("");
  const [transfers, setTransfers] = useState<TransferItem[]>([]);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (initialTargetIp) {
      setTargetIp(initialTargetIp);
    } else if (!targetIp && remoteDevices[0]?.ip_address) {
      setTargetIp(remoteDevices[0].ip_address);
    }
  }, [initialTargetIp, remoteDevices, targetIp]);

  const refreshTransfers = useCallback(async () => {
    const list = await api.listTransfers().catch(() => []);
    setTransfers(list);
  }, []);

  useEffect(() => {
    refreshTransfers();
    api.getReceiveDir().then(setReceiveDir).catch(() => {});
  }, [refreshTransfers]);

  useEffect(() => {
    if (isDesktop) {
      const unlisten = listen<TransferItem>("transfer-updated", (event) => {
        const updated = event.payload;
        setTransfers((prev) => {
          const exists = prev.some((t) => t.id === updated.id);
          if (!exists) return [updated, ...prev];
          return prev.map((t) => (t.id === updated.id ? updated : t));
        });
      });
      return () => {
        unlisten.then((f) => f());
      };
    }

    const hasRunning = transfers.some((t) => t.status === "running");
    const timer = setInterval(refreshTransfers, hasRunning ? 500 : 3000);
    return () => clearInterval(timer);
  }, [isDesktop, transfers, refreshTransfers]);

  const pickFolders = async () => {
    if (isDesktop) {
      const selected = await open({ directory: true, multiple: true });
      if (Array.isArray(selected)) {
        setSourcePaths((prev) => Array.from(new Set([...prev, ...selected])));
      } else if (typeof selected === "string") {
        setSourcePaths((prev) => Array.from(new Set([...prev, selected])));
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("folder");
      if (selected.length > 0) {
        setSourcePaths((prev) => Array.from(new Set([...prev, ...selected])));
      }
    }
  };

  const pickFiles = async () => {
    if (isDesktop) {
      const selected = await open({ directory: false, multiple: true });
      if (Array.isArray(selected)) {
        setSourcePaths((prev) => Array.from(new Set([...prev, ...selected])));
      } else if (typeof selected === "string") {
        setSourcePaths((prev) => Array.from(new Set([...prev, selected])));
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("files");
      if (selected.length > 0) {
        setSourcePaths((prev) => Array.from(new Set([...prev, ...selected])));
      }
    }
  };

  const addManualPath = () => {
    const trimmed = manualPath.trim();
    if (!trimmed) return;
    setSourcePaths((prev) => Array.from(new Set([...prev, trimmed])));
    setManualPath("");
  };

  const handleStart = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!targetIp.trim()) {
      setError("Please select a target device or enter its IP address.");
      return;
    }
    if (sourcePaths.length === 0) {
      setError("Please add at least one file or folder to send.");
      return;
    }
    setStarting(true);
    try {
      const targetDev = remoteDevices.find((d) => d.ip_address === targetIp.trim());
      await api.startLanTransfer({
        target_ip: targetIp.trim(),
        target_name: targetDev?.name || targetIp.trim(),
        source_paths: sourcePaths,
        dest_folder: destFolder.trim() || undefined,
      });
      setSourcePaths([]);
      setDestFolder("");
      await refreshTransfers();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setStarting(false);
    }
  };

  const handlePause = async (id: string) => {
    await api.pauseLanTransfer(id).catch(() => {});
    await refreshTransfers();
  };

  const handleResume = async (id: string) => {
    setError(null);
    try {
      await api.resumeLanTransfer(id);
      await refreshTransfers();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDelete = async (id: string) => {
    await api.deleteLanTransfer(id).catch(() => {});
    await refreshTransfers();
  };

  return (
    <div className="space-y-6">
      <div className="bg-card border rounded-lg p-4 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="w-9 h-9 rounded-md bg-primary/10 text-primary flex items-center justify-center">
            <Zap className="w-5 h-5" />
          </div>
          <div>
            <h2 className="text-sm font-semibold">
              High-Speed LAN Data Transfer (Resumable)
            </h2>
            <p className="text-xs text-muted-foreground">
              Direct 1 MB buffered TCP stream on port <span className="font-mono">17422</span> with byte-level Pause &amp; Resume.
            </p>
          </div>
        </div>
        {receiveDir && (
          <div className="text-xs bg-muted/40 border rounded-md px-3 py-1.5">
            <span className="text-muted-foreground">Incoming files saved to: </span>
            <span className="font-mono font-medium">{receiveDir}</span>
          </div>
        )}
      </div>

      {/* New Transfer Form */}
      <form onSubmit={handleStart} className="bg-card border rounded-lg p-4 space-y-4">
        <div className="flex items-center gap-2 text-xs font-semibold">
          <ArrowRightLeft className="w-4 h-4 text-primary" />
          Send Files / Folders to Another Device
        </div>

        {error && (
          <div className="p-2.5 rounded text-xs bg-red-50 text-red-700 border border-red-200 dark:bg-red-950/30 dark:text-red-300 dark:border-red-900">
            {error}
          </div>
        )}

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div className="space-y-1">
            <label className="text-xs text-muted-foreground">Target Device / LAN IP</label>
            {remoteDevices.length > 0 && (
              <select
                value={targetIp}
                onChange={(e) => setTargetIp(e.target.value)}
                className="w-full px-3 py-2 rounded-md border bg-background text-xs mb-1.5"
              >
                <option value="">-- Select Connected Device --</option>
                {remoteDevices.map((d) => (
                  <option key={d.id} value={d.ip_address || ""}>
                    {d.name} ({d.ip_address})
                  </option>
                ))}
              </select>
            )}
            <input
              value={targetIp}
              onChange={(e) => setTargetIp(e.target.value)}
              placeholder="Target LAN IP (e.g. 192.168.10.34)"
              className="w-full px-3 py-2 rounded-md border bg-background text-xs font-mono"
            />
          </div>

          <div className="space-y-1">
            <label className="text-xs text-muted-foreground">
              Destination Folder Name (optional)
            </label>
            <input
              value={destFolder}
              onChange={(e) => setDestFolder(e.target.value)}
              placeholder="e.g. Server_Data_Backup"
              className="w-full px-3 py-2 rounded-md border bg-background text-xs"
            />
          </div>
        </div>

        {/* Source Selector */}
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            {hasHostAccess && (
              <>
                <button
                  type="button"
                  onClick={pickFolders}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  Select Folders
                </button>
                <button
                  type="button"
                  onClick={pickFiles}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Select Files
                </button>
              </>
            )}
            <div className="flex-1 flex gap-2 min-w-[240px]">
              <input
                value={manualPath}
                onChange={(e) => setManualPath(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    addManualPath();
                  }
                }}
                placeholder="Enter local folder or file path (e.g. D:\Data)"
                className="flex-1 px-3 py-1.5 rounded-md border bg-background text-xs font-mono"
              />
              <button
                type="button"
                onClick={addManualPath}
                className="px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent"
              >
                Add Path
              </button>
            </div>
          </div>

          {sourcePaths.length > 0 && (
            <div className="border rounded-md p-2 space-y-1 max-h-32 overflow-y-auto bg-muted/20">
              {sourcePaths.map((p) => (
                <div key={p} className="flex items-center justify-between text-xs font-mono px-2 py-1">
                  <span className="truncate">{p}</span>
                  <button
                    type="button"
                    onClick={() => setSourcePaths((prev) => prev.filter((x) => x !== p))}
                    className="text-muted-foreground hover:text-red-600 ml-2"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        <button
          type="submit"
          disabled={starting}
          className="inline-flex items-center gap-1.5 px-4 py-2 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-60"
        >
          <Send className="w-3.5 h-3.5" />
          {starting ? "Starting..." : "Start Super-Speed Transfer"}
        </button>
      </form>

      {/* Active & Past Transfers */}
      <div className="space-y-3">
        <h3 className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          Transfers ({transfers.length})
        </h3>
        {transfers.length === 0 ? (
          <div className="bg-card border rounded-lg p-6 text-center text-xs text-muted-foreground">
            No transfers yet. Select a target device and folders above to start a high-speed resumable transfer.
          </div>
        ) : (
          <div className="space-y-3">
            {transfers.map((t) => {
              const pct =
                t.total_bytes > 0
                  ? Math.min(100, Math.round((t.transferred_bytes / t.total_bytes) * 100))
                  : 0;
              return (
                <div key={t.id} className="bg-card border rounded-lg p-4 space-y-2.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <div className="text-sm font-semibold">
                        To: {t.target_name} ({t.target_ip}) → <span className="font-mono text-xs">{t.dest_folder}</span>
                      </div>
                      <div className="text-xs text-muted-foreground">
                        {t.files_done}/{t.files_total} files · {formatBytes(t.transferred_bytes)} / {formatBytes(t.total_bytes)} ({pct}%)
                        {t.status === "running" && t.speed_mbps > 0 && (
                          <span className="ml-2 font-semibold text-emerald-600">
                            ⚡ {t.speed_mbps.toFixed(1)} MB/s
                          </span>
                        )}
                      </div>
                    </div>

                    <div className="flex items-center gap-2">
                      <span
                        className={`px-2 py-0.5 rounded text-[11px] font-medium capitalize ${
                          t.status === "completed"
                            ? "bg-emerald-100 text-emerald-700"
                            : t.status === "running"
                            ? "bg-blue-100 text-blue-700"
                            : t.status === "paused"
                            ? "bg-amber-100 text-amber-700"
                            : "bg-red-100 text-red-700"
                        }`}
                      >
                        {t.status}
                      </span>

                      {t.status === "running" && (
                        <button
                          onClick={() => handlePause(t.id)}
                          className="inline-flex items-center gap-1 px-2.5 py-1 rounded border text-xs font-medium hover:bg-accent"
                        >
                          <Pause className="w-3.5 h-3.5" />
                          Pause
                        </button>
                      )}
                      {(t.status === "paused" || t.status === "failed") && (
                        <button
                          onClick={() => handleResume(t.id)}
                          className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-primary text-primary-foreground text-xs font-medium"
                        >
                          <Play className="w-3.5 h-3.5" />
                          Resume
                        </button>
                      )}
                      <button
                        onClick={() => handleDelete(t.id)}
                        title="Remove"
                        className="p-1 text-muted-foreground hover:text-red-600"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>

                  <div className="w-full h-2 bg-muted rounded-full overflow-hidden">
                    <div
                      className={`h-full transition-all ${
                        t.status === "completed"
                          ? "bg-emerald-500"
                          : t.status === "failed"
                          ? "bg-red-500"
                          : "bg-primary"
                      }`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>

                  {t.current_file && (
                    <div className="text-[11px] text-muted-foreground font-mono truncate">
                      {t.status === "completed" ? "All files transferred." : `Current: ${t.current_file}`}
                    </div>
                  )}
                  {t.error && (
                    <div className="text-xs text-red-600">
                      Error: {t.error} (Click Resume to continue from last byte)
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
