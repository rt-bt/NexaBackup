import React, { useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  FilePlus,
  FolderPlus,
  HardDrive,
  Play,
  Save,
  Smartphone,
  Trash2,
} from "lucide-react";
import type {
  BackupFormat,
  BackupProgressEvent,
  BackupType,
  CompressionMode,
  CreateBackupJobInput,
  Device,
  VolumeInfo,
} from "@/types/nexa";
import {
  api,
  appendWebLog,
  formatBytes,
  isTauriRuntime,
  saveWebRun,
} from "@/lib/api";
import { executeBrowserBackup } from "@/lib/browserBackup";

interface BackupWizardPageProps {
  volumes: VolumeInfo[];
  devices?: Device[];
  onCreated: (startImmediately: boolean, jobId: string) => void;
  onBrowserProgress?: (evt: BackupProgressEvent | null) => void;
}

const STEPS = [
  "Select Source",
  "Save As (Destination)",
  "Backup Options",
  "Schedule",
  "Review",
];

const DEFAULT_EXCLUSIONS = ["*.tmp", "*.temp", "*.log", "*.cache", "Thumbs.db"];

export const BackupWizardPage: React.FC<BackupWizardPageProps> = ({
  volumes,
  devices = [],
  onCreated,
  onBrowserProgress,
}) => {
  const isDesktop = isTauriRuntime();
  const isLocalWeb = typeof location !== "undefined" && location.port === "17420";
  const hasHostAccess = isDesktop || isLocalWeb;
  const remoteDevices = devices.filter((d) => !d.is_local && d.ip_address);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const folderInputRef = useRef<HTMLInputElement>(null);

  const [step, setStep] = useState(0);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [sources, setSources] = useState<string[]>([]);
  const [manualSource, setManualSource] = useState("");
  const [browserFiles, setBrowserFiles] = useState<File[]>([]);
  const [customCount, setCustomCount] = useState("1");
  const [customUnit, setCustomUnit] = useState<"Minutes" | "Hours" | "Days">("Hours");
  const [keepForever, setKeepForever] = useState(false);
  const [exclusions, setExclusions] = useState<string[]>(DEFAULT_EXCLUSIONS);
  const [newExclusion, setNewExclusion] = useState("");
  const [destination, setDestination] = useState(
    isDesktop ? "" : "Device Download (.tar archive)"
  );
  const [backupType, setBackupType] = useState<BackupType>("incremental");
  const [backupFormat, setBackupFormat] = useState<BackupFormat>("direct");
  const [compression, setCompression] = useState<CompressionMode>("balanced");
  const [verifyAfter, setVerifyAfter] = useState(true);
  const [encrypt, setEncrypt] = useState(false);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [scheduleLabel, setScheduleLabel] = useState("Manual");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const pickFolders = async () => {
    if (isDesktop) {
      const selected = await open({
        directory: true,
        multiple: true,
        title: "Select Folders to Back Up",
      });
      if (Array.isArray(selected)) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      } else if (typeof selected === "string") {
        setSources((prev) => Array.from(new Set([...prev, selected])));
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("folder");
      if (selected.length > 0) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      }
    } else {
      folderInputRef.current?.click();
    }
  };

  const pickFiles = async () => {
    if (isDesktop) {
      const selected = await open({
        directory: false,
        multiple: true,
        title: "Select Files to Back Up",
      });
      if (Array.isArray(selected)) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      } else if (typeof selected === "string") {
        setSources((prev) => Array.from(new Set([...prev, selected])));
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("files");
      if (selected.length > 0) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      }
    } else {
      fileInputRef.current?.click();
    }
  };

  const pickDrive = async () => {
    if (isDesktop) {
      const selected = await open({
        directory: true,
        multiple: true,
        title: "Select Drive Root (e.g. C:\\, D:\\) to Back Up",
      });
      if (Array.isArray(selected)) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      } else if (typeof selected === "string") {
        setSources((prev) => Array.from(new Set([...prev, selected])));
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("folder");
      if (selected.length > 0) {
        setSources((prev) => Array.from(new Set([...prev, ...selected])));
      }
    } else {
      folderInputRef.current?.click();
    }
  };

  const handleBrowserFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const picked = Array.from(e.target.files ?? []);
    if (picked.length === 0) return;
    setBrowserFiles((prev) => [...prev, ...picked]);
    const labels = picked.map(
      (f) => (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name
    );
    setSources((prev) => Array.from(new Set([...prev, ...labels])));
    e.target.value = "";
  };

  const pickDestination = async () => {
    if (isDesktop) {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Select Backup Destination Folder",
      });
      if (typeof selected === "string") {
        setDestination(selected);
      }
    } else if (isLocalWeb) {
      const selected = await api.pickLocalPaths("folder");
      if (selected[0]) {
        setDestination(selected[0]);
      }
    }
  };

  const handleSave = async (startNow: boolean) => {
    setError(null);
    setSaving(true);
    try {
      const jobName = name.trim() || `Backup ${new Date().toLocaleDateString()}`;
      const input: CreateBackupJobInput = {
        name: jobName,
        description,
        source_paths: sources,
        destination_path: destination,
        backup_type: backupType,
        backup_format: backupFormat,
        compression,
        verify_after_backup: verifyAfter,
        encrypt,
        exclusions: keepForever
          ? Array.from(new Set([...exclusions, "__NEXA_KEEP_FOREVER__"]))
          : exclusions,
        schedule_label: scheduleLabel,
      };
      const created = await api.createJob(input);

      if (startNow) {
        const useBackend =
          isDesktop ||
          destination.startsWith("remote://") ||
          (typeof location !== "undefined" && location.port === "17420");
        if (useBackend) {
          await api.startJob(created.id);
        } else {
          if (browserFiles.length === 0) {
            throw new Error("Please select files, folders, or a drive from your device first.");
          }
          const { run, archiveBlob, filename } = await executeBrowserBackup(
            created.id,
            created.name,
            browserFiles,
            verifyAfter,
            (evt) => onBrowserProgress?.(evt)
          );
          saveWebRun(run);
          appendWebLog(
            "INFO",
            "backup",
            `Completed mobile/web backup '${created.name}' (${run.processed_files} files, ${formatBytes(run.transferred_bytes)})`
          );
          onBrowserProgress?.(null);

          const url = URL.createObjectURL(archiveBlob);
          const a = document.createElement("a");
          a.href = url;
          a.download = filename;
          a.click();
          URL.revokeObjectURL(url);
        }
      }
      onCreated(startNow, created.id);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const canNext =
    (step === 0 && sources.length > 0) ||
    (step === 1 && destination.trim().length > 0) ||
    step === 2 ||
    step === 3;

  return (
    <div className="max-w-4xl mx-auto space-y-6">
      <input
        ref={fileInputRef}
        type="file"
        multiple
        className="hidden"
        onChange={handleBrowserFileChange}
      />
      <input
        ref={folderInputRef}
        type="file"
        multiple
        {...({ webkitdirectory: "", directory: "" } as React.InputHTMLAttributes<HTMLInputElement>)}
        className="hidden"
        onChange={handleBrowserFileChange}
      />

      <div className="bg-card border rounded-lg p-4">
        <div className="flex items-center justify-between">
          {STEPS.map((label, idx) => (
            <div key={label} className="flex items-center gap-2">
              <div
                className={`w-6 h-6 rounded-full flex items-center justify-center text-xs font-semibold ${
                  idx < step
                    ? "bg-emerald-600 text-white"
                    : idx === step
                    ? "bg-primary text-primary-foreground"
                    : "bg-muted text-muted-foreground"
                }`}
              >
                {idx < step ? <Check className="w-3.5 h-3.5" /> : idx + 1}
              </div>
              <span
                className={`text-xs font-medium hidden sm:inline ${
                  idx === step ? "text-foreground" : "text-muted-foreground"
                }`}
              >
                {label}
              </span>
            </div>
          ))}
        </div>
      </div>

      <div className="bg-card border rounded-lg p-4 md:p-6 space-y-5">
        {error && (
          <div className="p-3 rounded-md bg-red-50 dark:bg-red-950/50 border border-red-200 dark:border-red-900 text-xs text-red-700 dark:text-red-300">
            {error}
          </div>
        )}

        {step === 0 && (
          <div className="space-y-4">
            <div className="flex items-start justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold">Step 1: Select Backup Source</h2>
                <p className="text-xs text-muted-foreground">
                  Choose individual files, folders, or an entire drive to back up.
                </p>
              </div>
              {!isDesktop && (
                <span className="inline-flex items-center gap-1 px-2 py-1 rounded bg-blue-50 dark:bg-blue-950/50 text-blue-700 dark:text-blue-300 text-[11px] font-medium shrink-0">
                  <Smartphone className="w-3.5 h-3.5" />
                  Web / Mobile Mode
                </span>
              )}
            </div>

            <div className="flex flex-wrap gap-2">
              <button
                onClick={pickFiles}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-md bg-primary text-primary-foreground text-xs font-medium hover:opacity-95"
              >
                <FilePlus className="w-4 h-4" />
                {isDesktop ? "Add Files" : "Select Photos / Files"}
              </button>
              <button
                onClick={pickFolders}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-md border bg-background hover:bg-muted text-xs font-medium"
              >
                <FolderPlus className="w-4 h-4" />
                Add Folders
              </button>
              <button
                onClick={pickDrive}
                className="inline-flex items-center gap-1.5 px-3 py-2 rounded-md border bg-background hover:bg-muted text-xs font-medium"
              >
                <HardDrive className="w-4 h-4 text-primary" />
                Select Drive (File-Level)
              </button>
            </div>

            <div className="flex gap-2">
              <input
                value={manualSource}
                onChange={(e) => setManualSource(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    const p = manualSource.trim();
                    if (p) {
                      setSources((prev) => Array.from(new Set([...prev, p])));
                      setManualSource("");
                    }
                  }
                }}
                placeholder="Or enter folder/drive path directly (e.g. D:\Data or C:\Users)"
                className="flex-1 px-3 py-1.5 rounded-md border bg-background text-xs font-mono"
              />
              <button
                type="button"
                onClick={() => {
                  const p = manualSource.trim();
                  if (p) {
                    setSources((prev) => Array.from(new Set([...prev, p])));
                    setManualSource("");
                  }
                }}
                className="px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent"
              >
                Add Path
              </button>
            </div>

            {/* Drive Backup Section (Always Visible) */}
            <div className="p-3 rounded-md border bg-muted/25 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <div className="text-xs font-medium">
                  Drive Backup (C:\, D:\, External &amp; USB Drives)
                </div>
                {!isDesktop && (
                  <a
                    href="https://drive.usercontent.google.com/download?id=1k3hFCDW-eAaKNxhqDWFR1EjlqvUPxBmq&export=download&confirm=t"
                    target="_blank"
                    rel="noreferrer"
                    className="inline-flex items-center gap-1 text-[11px] text-primary hover:underline font-medium"
                  >
                    <Download className="w-3 h-3" />
                    Download NexaBackup.exe for Full Drive Access
                  </a>
                )}
              </div>

              {hasHostAccess ? (
                <div className="flex flex-wrap gap-2">
                  {volumes.map((v) => (
                    <button
                      key={v.mount_point}
                      onClick={() =>
                        setSources((prev) => Array.from(new Set([...prev, v.mount_point])))
                      }
                      className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md border bg-background hover:bg-muted text-xs"
                    >
                      <HardDrive className="w-3.5 h-3.5 text-primary" />
                      <span>{v.mount_point}</span>
                      <span className="text-[11px] text-muted-foreground">
                        ({formatBytes(v.total_bytes)})
                      </span>
                    </button>
                  ))}
                </div>
              ) : (
                <p className="text-[11px] text-muted-foreground">
                  In browser mode, click <strong>Select Drive (File-Level)</strong> to pick a drive root folder, or download the <strong>Windows Desktop Setup</strong> for direct C:\ / D:\ / VSS drive backup.
                </p>
              )}
            </div>

            <div className="border rounded-md divide-y max-h-56 overflow-y-auto">
              {sources.length === 0 ? (
                <div className="p-6 text-center text-xs text-muted-foreground">
                  No sources selected yet.
                </div>
              ) : (
                sources.map((src) => (
                  <div
                    key={src}
                    className="px-3 py-2 flex items-center justify-between gap-2 text-xs"
                  >
                    <span className="font-mono truncate">{src}</span>
                    <button
                      onClick={() => {
                        setSources((prev) => prev.filter((s) => s !== src));
                        setBrowserFiles((prev) =>
                          prev.filter(
                            (f) =>
                              ((f as File & { webkitRelativePath?: string })
                                .webkitRelativePath || f.name) !== src
                          )
                        );
                      }}
                      className="text-muted-foreground hover:text-red-600 p-1"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))
              )}
            </div>

            <div className="space-y-2 pt-2 border-t">
              <div className="text-xs font-medium">Exclusion Rules</div>
              <div className="flex flex-wrap gap-1.5">
                {exclusions.map((ex) => (
                  <span
                    key={ex}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-muted text-xs font-mono"
                  >
                    {ex}
                    <button
                      onClick={() => setExclusions((prev) => prev.filter((x) => x !== ex))}
                      className="text-muted-foreground hover:text-foreground ml-1"
                    >
                      ×
                    </button>
                  </span>
                ))}
              </div>
              <div className="flex gap-2">
                <input
                  value={newExclusion}
                  onChange={(e) => setNewExclusion(e.target.value)}
                  placeholder="Add pattern (e.g. *.iso)"
                  className="flex-1 px-3 py-1.5 rounded-md border bg-background text-xs"
                />
                <button
                  onClick={() => {
                    if (newExclusion.trim()) {
                      setExclusions((prev) =>
                        Array.from(new Set([...prev, newExclusion.trim()]))
                      );
                      setNewExclusion("");
                    }
                  }}
                  className="px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium"
                >
                  Add Rule
                </button>
              </div>
            </div>
          </div>
        )}

        {step === 1 && (
          <div className="space-y-4">
            <div>
              <h2 className="text-sm font-semibold">Step 2: Save As (Select PC or Local Destination)</h2>
              <p className="text-xs text-muted-foreground">
                Choose a connected PC/Server to auto-transfer backups over LAN, or select a local drive/folder.
              </p>
            </div>

            {remoteDevices.length > 0 && (
              <div className="space-y-2">
                <div className="text-xs font-semibold text-primary">
                  Save As → Remote PC / Server (Automatic LAN Transfer)
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                  {remoteDevices.map((dev) => {
                    const folderSlug = (name.trim() || "NexaBackup").replace(/[^a-zA-Z0-9_-]/g, "_");
                    const remoteVal = `remote://${dev.ip_address}/${folderSlug}`;
                    const selected = destination.startsWith(`remote://${dev.ip_address}/`);
                    return (
                      <button
                        key={dev.id}
                        type="button"
                        onClick={() => setDestination(remoteVal)}
                        className={`p-3 rounded-md border text-left transition-colors ${
                          selected
                            ? "border-primary bg-primary/10"
                            : "hover:border-primary"
                        }`}
                      >
                        <div className="text-xs font-semibold flex items-center justify-between">
                          <span>{dev.name}</span>
                          <span className="font-mono text-[11px] text-primary">{dev.ip_address}</span>
                        </div>
                        <div className="text-[11px] text-muted-foreground mt-1">
                          Auto-saves to {dev.name} (Downloads\NexaBackup_Received\{folderSlug})
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            <div className="flex gap-2">
              <input
                value={destination}
                onChange={(e) => setDestination(e.target.value)}
                placeholder="e.g. D:\NexaBackups or remote://192.168.1.254/Backup"
                className="flex-1 px-3 py-2 rounded-md border bg-background text-xs font-mono"
              />
              {hasHostAccess && (
                <button
                  onClick={pickDestination}
                  className="px-3 py-2 rounded-md bg-primary text-primary-foreground text-xs font-medium"
                >
                  Browse...
                </button>
              )}
            </div>
            {hasHostAccess && (
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-2">
                {volumes.map((v) => (
                  <button
                    key={v.mount_point}
                    onClick={() =>
                      setDestination(`${v.mount_point.replace(/\\$/, "")}\\NexaBackups`)
                    }
                    className="p-3 rounded-md border text-left hover:border-primary transition-colors"
                  >
                    <div className="text-xs font-semibold flex items-center justify-between">
                      <span>
                        {v.mount_point} {v.name ? `(${v.name})` : ""}
                      </span>
                      <span className="text-[11px] text-muted-foreground">
                        {v.is_removable ? "External / USB" : "Local Drive"}
                      </span>
                    </div>
                    <div className="text-[11px] text-muted-foreground mt-1">
                      {formatBytes(v.available_bytes)} available of {formatBytes(v.total_bytes)}
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {step === 2 && (
          <div className="space-y-4">
            <div>
              <h2 className="text-sm font-semibold">Step 3: Backup Options</h2>
              <p className="text-xs text-muted-foreground">
                Configure job name, backup strategy, and integrity verification.
              </p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <div>
                <label className="block text-xs font-medium mb-1">Job Name</label>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="e.g. Drive D & Documents"
                  className="w-full px-3 py-2 rounded-md border bg-background text-xs"
                />
              </div>
              <div>
                <label className="block text-xs font-medium mb-1">Backup Strategy</label>
                <select
                  value={backupType}
                  onChange={(e) => setBackupType(e.target.value as BackupType)}
                  className="w-full px-3 py-2 rounded-md border bg-background text-xs"
                >
                  <option value="incremental">Incremental (Recommended)</option>
                  <option value="differential">Differential</option>
                  <option value="full">Full Backup</option>
                </select>
              </div>
              <div className="sm:col-span-2">
                <label className="block text-xs font-medium mb-1">
                  Backup Output Format (Raw Folder / Archive / ISO)
                </label>
                <div className="grid grid-cols-1 sm:grid-cols-4 gap-2">
                  {[
                    { id: "direct", title: "Raw Same Folder", desc: "Exact original files & folders" },
                    { id: "zip", title: "Archive (.zip)", desc: "Standard compressed ZIP" },
                    { id: "rar", title: "Archive (.rar)", desc: "Uses WinRAR if installed" },
                    { id: "iso", title: "Disk Image (.iso)", desc: "Mountable ISO-9660 image" },
                  ].map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => setBackupFormat(opt.id as BackupFormat)}
                      className={`p-2.5 rounded-md border text-left transition-colors ${
                        backupFormat === opt.id
                          ? "border-primary bg-primary/10 text-primary"
                          : "bg-background hover:bg-muted"
                      }`}
                    >
                      <div className="text-xs font-semibold">{opt.title}</div>
                      <div className="text-[11px] text-muted-foreground">{opt.desc}</div>
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center gap-2">
                <input
                  id="verify"
                  type="checkbox"
                  checked={verifyAfter}
                  onChange={(e) => setVerifyAfter(e.target.checked)}
                />
                <label htmlFor="verify" className="text-xs font-medium">
                  Verify every file with cryptographic hash ({isDesktop ? "BLAKE3" : "SHA-256"})
                </label>
              </div>
              <div className="flex items-center gap-2">
                <input
                  id="keep-forever"
                  type="checkbox"
                  checked={keepForever}
                  onChange={(e) => setKeepForever(e.target.checked)}
                />
                <label htmlFor="keep-forever" className="text-xs font-medium">
                  Protect from 50-day auto-delete (Keep Forever — uncheck to auto-delete after 50 days)
                </label>
              </div>
            </div>

            <button
              onClick={() => setShowAdvanced((v) => !v)}
              className="text-xs text-primary hover:underline"
            >
              {showAdvanced ? "Hide Advanced Settings" : "Show Advanced Settings"}
            </button>

            {showAdvanced && (
              <div className="p-4 rounded-md border bg-muted/30 space-y-3">
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                  <div>
                    <label className="block text-xs font-medium mb-1">Compression</label>
                    <select
                      value={compression}
                      onChange={(e) => setCompression(e.target.value as CompressionMode)}
                      className="w-full px-3 py-2 rounded-md border bg-background text-xs"
                    >
                      <option value="none">None</option>
                      <option value="fast">Fast</option>
                      <option value="balanced">Balanced</option>
                      <option value="maximum">Maximum</option>
                    </select>
                  </div>
                  <div>
                    <label className="block text-xs font-medium mb-1">Description</label>
                    <input
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      placeholder="Optional notes"
                      className="w-full px-3 py-2 rounded-md border bg-background text-xs"
                    />
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    id="encrypt"
                    type="checkbox"
                    checked={encrypt}
                    onChange={(e) => setEncrypt(e.target.checked)}
                  />
                  <label htmlFor="encrypt" className="text-xs">
                    Mark job for encrypted vault storage
                  </label>
                </div>
              </div>
            )}
          </div>
        )}

        {step === 3 && (
          <div className="space-y-4">
            <div>
              <h2 className="text-sm font-semibold">Step 4: Schedule (Auto Backup &amp; Transfer)</h2>
              <p className="text-xs text-muted-foreground">
                Select minute-wise, hour-wise, or day-wise automatic backup &amp; transfer to your chosen PC.
              </p>
            </div>
            <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
              {[
                "Manual",
                "Every 1 Minute",
                "Every 5 Minutes",
                "Every 15 Minutes",
                "Every 30 Minutes",
                "Hourly",
                "Daily",
                "Every 2 Days",
                "Every 7 Days",
                "Monthly",
              ].map((opt) => (
                <button
                  key={opt}
                  type="button"
                  onClick={() => setScheduleLabel(opt)}
                  className={`px-3 py-2.5 rounded-md border text-xs font-medium transition-colors ${
                    scheduleLabel === opt
                      ? "border-primary bg-primary/10 text-primary"
                      : "bg-background hover:bg-muted"
                  }`}
                >
                  {opt}
                </button>
              ))}
            </div>

            <div className="border rounded-md p-3 bg-muted/20 flex flex-wrap items-center gap-2">
              <span className="text-xs font-medium">Custom Interval: Every</span>
              <input
                type="number"
                min={1}
                max={999}
                value={customCount}
                onChange={(e) => setCustomCount(e.target.value)}
                className="w-20 px-2.5 py-1.5 rounded border bg-background text-xs font-mono"
              />
              <select
                value={customUnit}
                onChange={(e) => setCustomUnit(e.target.value as "Minutes" | "Hours" | "Days")}
                className="px-2.5 py-1.5 rounded border bg-background text-xs"
              >
                <option value="Minutes">Minutes</option>
                <option value="Hours">Hours</option>
                <option value="Days">Days</option>
              </select>
              <button
                type="button"
                onClick={() => {
                  const n = Math.max(1, parseInt(customCount || "1", 10) || 1);
                  setScheduleLabel(`Every ${n} ${customUnit}`);
                }}
                className="px-3 py-1.5 rounded bg-primary text-primary-foreground text-xs font-medium"
              >
                Apply ({`Every ${Math.max(1, parseInt(customCount || "1", 10) || 1)} ${customUnit}`})
              </button>
            </div>
          </div>
        )}

        {step === 4 && (
          <div className="space-y-4">
            <div>
              <h2 className="text-sm font-semibold">Step 5: Review & Confirm</h2>
              <p className="text-xs text-muted-foreground">
                Verify your backup configuration before saving or starting.
              </p>
            </div>
            <div className="border rounded-md divide-y text-xs">
              <div className="p-3 flex justify-between">
                <span className="text-muted-foreground">Job Name</span>
                <span className="font-medium">
                  {name.trim() || `Backup ${new Date().toLocaleDateString()}`}
                </span>
              </div>
              <div className="p-3 flex justify-between gap-4">
                <span className="text-muted-foreground shrink-0">Sources ({sources.length})</span>
                <span className="font-mono text-right truncate">{sources.join(", ")}</span>
              </div>
              <div className="p-3 flex justify-between gap-4">
                <span className="text-muted-foreground shrink-0">Destination</span>
                <span className="font-mono text-right truncate">{destination}</span>
              </div>
              <div className="p-3 flex justify-between">
                <span className="text-muted-foreground">Strategy &amp; Format</span>
                <span className="capitalize font-medium">
                  {backupType} · {backupFormat === "direct" ? "Direct Files/Folders" : `.${backupFormat} Archive`} ·{" "}
                  {verifyAfter ? "Hash Verified" : "No Verify"}
                </span>
              </div>
              <div className="p-3 flex justify-between">
                <span className="text-muted-foreground">Schedule</span>
                <span className="font-medium">{scheduleLabel}</span>
              </div>
            </div>
          </div>
        )}

        <div className="pt-4 border-t flex items-center justify-between">
          <button
            disabled={step === 0}
            onClick={() => setStep((s) => Math.max(0, s - 1))}
            className="inline-flex items-center gap-1 px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium disabled:opacity-40"
          >
            <ChevronLeft className="w-3.5 h-3.5" />
            Back
          </button>

          {step < STEPS.length - 1 ? (
            <button
              disabled={!canNext}
              onClick={() => setStep((s) => Math.min(STEPS.length - 1, s + 1))}
              className="inline-flex items-center gap-1 px-4 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-40"
            >
              Next
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          ) : (
            <div className="flex items-center gap-2">
              <button
                disabled={saving}
                onClick={() => handleSave(false)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium"
              >
                <Save className="w-3.5 h-3.5" />
                Save Job
              </button>
              <button
                disabled={saving}
                onClick={() => handleSave(true)}
                className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
              >
                <Play className="w-3.5 h-3.5" />
                {saving ? "Backing up..." : "Start Backup"}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
