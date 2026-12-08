import React, { useState } from "react";
import { DownloadCloud, RefreshCw, Save } from "lucide-react";
import type { AppSettings, CompressionMode, SystemInfo, UpdateCheckResult } from "@/types/nexa";
import { api, isTauriRuntime } from "@/lib/api";

interface SettingsPageProps {
  settings: AppSettings;
  systemInfo: SystemInfo | null;
  onSaved: (updated: AppSettings) => void;
}

export const SettingsPage: React.FC<SettingsPageProps> = ({
  settings,
  systemInfo,
  onSaved,
}) => {
  const [form, setForm] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [updateMsg, setUpdateMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const canSelfUpdate =
    isTauriRuntime() || (typeof location !== "undefined" && location.port === "17420");

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setUpdateMsg(null);
    try {
      const info = await api.checkForUpdate();
      setUpdateInfo(info);
      setUpdateMsg({
        ok: true,
        text: info.update_available
          ? `New update v${info.latest_version} is available! (Current: v${info.current_version})`
          : `You are on the latest version (v${info.current_version}).`,
      });
    } catch (err) {
      setUpdateMsg({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true);
    setUpdateMsg(null);
    try {
      const msg = await api.installAppUpdate();
      setUpdateMsg({ ok: true, text: msg });
    } catch (err) {
      setUpdateMsg({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
      setInstallingUpdate(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setSavedMsg(null);
    try {
      await api.saveSettings(form);
      onSaved(form);
      setSavedMsg("Settings saved to SQLite database.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="max-w-3xl space-y-6">
      <div className="bg-card border rounded-lg p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold">Application & Engine Settings</h2>
            <p className="text-xs text-muted-foreground">
              Persisted in SQLite and applied to backup jobs.
            </p>
          </div>
          <button
            disabled={saving}
            onClick={handleSave}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
          >
            <Save className="w-3.5 h-3.5" />
            Save Settings
          </button>
        </div>

        {savedMsg && (
          <div className="p-2.5 rounded bg-emerald-50 dark:bg-emerald-950/40 border border-emerald-200 dark:border-emerald-900 text-xs text-emerald-700 dark:text-emerald-300">
            {savedMsg}
          </div>
        )}

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-2">
          <div>
            <label className="block text-xs font-medium mb-1">Theme</label>
            <select
              value={form.theme}
              onChange={(e) => setForm({ ...form, theme: e.target.value })}
              className="w-full px-3 py-2 rounded-md border bg-background text-xs"
            >
              <option value="light">Light (Default)</option>
              <option value="dark">Dark</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">Default Compression</label>
            <select
              value={form.default_compression}
              onChange={(e) =>
                setForm({ ...form, default_compression: e.target.value as CompressionMode })
              }
              className="w-full px-3 py-2 rounded-md border bg-background text-xs"
            >
              <option value="none">None</option>
              <option value="fast">Fast</option>
              <option value="balanced">Balanced</option>
              <option value="maximum">Maximum</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">Transfer Threads</label>
            <input
              type="number"
              min={1}
              max={16}
              value={form.transfer_threads}
              onChange={(e) =>
                setForm({ ...form, transfer_threads: Number(e.target.value) || 4 })
              }
              className="w-full px-3 py-2 rounded-md border bg-background text-xs"
            />
          </div>

          <div>
            <label className="block text-xs font-medium mb-1">Buffer Size (KB)</label>
            <input
              type="number"
              min={64}
              max={16384}
              value={form.buffer_size_kb}
              onChange={(e) =>
                setForm({ ...form, buffer_size_kb: Number(e.target.value) || 1024 })
              }
              className="w-full px-3 py-2 rounded-md border bg-background text-xs"
            />
          </div>
        </div>

        <div className="space-y-2 pt-2">
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={form.default_verify}
              onChange={(e) => setForm({ ...form, default_verify: e.target.checked })}
            />
            Verify backed-up files by default (BLAKE3)
          </label>
          <label className="flex items-center gap-2 text-xs">
            <input
              type="checkbox"
              checked={form.notifications_enabled}
              onChange={(e) => setForm({ ...form, notifications_enabled: e.target.checked })}
            />
            Enable desktop notifications
          </label>
        </div>
      </div>

      {/* About & OS Compatibility + App Updates */}
      <div className="bg-card border rounded-lg p-5 space-y-3 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold">App Updates &amp; Windows Environment</h3>
            <p className="text-xs text-muted-foreground">
              Check for the latest NexaBackup release and update automatically.
            </p>
          </div>
          {canSelfUpdate && (
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={checkingUpdate || installingUpdate}
                onClick={handleCheckUpdate}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent disabled:opacity-60"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? "animate-spin" : ""}`} />
                {checkingUpdate ? "Checking..." : "Check for Updates"}
              </button>
              {updateInfo?.update_available && (
                <button
                  type="button"
                  disabled={installingUpdate}
                  onClick={handleInstallUpdate}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-60"
                >
                  <DownloadCloud className="w-3.5 h-3.5" />
                  {installingUpdate
                    ? "Downloading & Restarting..."
                    : `Update to v${updateInfo.latest_version}`}
                </button>
              )}
            </div>
          )}
        </div>

        {updateMsg && (
          <div
            className={`p-2.5 rounded text-xs ${
              updateMsg.ok
                ? "bg-emerald-50 dark:bg-emerald-950/40 border border-emerald-200 dark:border-emerald-900 text-emerald-700 dark:text-emerald-300"
                : "bg-red-50 dark:bg-red-950/40 border border-red-200 dark:border-red-900 text-red-700 dark:text-red-300"
            }`}
          >
            {updateMsg.text}
          </div>
        )}

        <div className="grid grid-cols-2 gap-2 pt-1">
          <div className="text-muted-foreground">Product Name</div>
          <div className="font-semibold">Gemtech BackUp Machine</div>
          <div className="text-muted-foreground">Powered By</div>
          <div className="text-xs font-medium">Simran IT Solution</div>
          <div className="text-muted-foreground">Product Version</div>
          <div className="font-mono">v{systemInfo?.app_version ?? "1.0.7"}</div>
          <div className="text-muted-foreground">Host OS</div>
          <div>{systemInfo?.os_version ?? "Detecting..."}</div>
          <div className="text-muted-foreground">Extended Long Paths (\\?\)</div>
          <div>{systemInfo?.long_paths_supported ? "Enabled" : "Disabled"}</div>
          <div className="text-muted-foreground">Local Data Directory</div>
          <div className="font-mono truncate">{systemInfo?.data_dir ?? "-"}</div>
        </div>
      </div>
    </div>
  );
};
