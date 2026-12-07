import React, { useEffect, useState } from "react";
import { Laptop, Link2, Plus, Server, Shield, Smartphone, Trash2 } from "lucide-react";
import type { Device, PairingInfo, SystemInfo } from "@/types/nexa";
import { DeviceStatusBadge } from "@/components/StatusBadge";
import { api, formatDate, isTauriRuntime } from "@/lib/api";

interface DevicesPageProps {
  devices: Device[];
  systemInfo: SystemInfo | null;
  onRefresh?: () => void;
}

export const DevicesPage: React.FC<DevicesPageProps> = ({
  devices,
  systemInfo,
  onRefresh,
}) => {
  const isDesktop = isTauriRuntime();
  const [pairingInfo, setPairingInfo] = useState<PairingInfo | null>(null);

  // Mobile/Web -> PC LAN Pairing
  const [pcIp, setPcIp] = useState("");
  const [pairCode, setPairCode] = useState("");
  const [mobileName, setMobileName] = useState("");
  const [pairStatus, setPairStatus] = useState<{ ok: boolean; text: string } | null>(null);
  const [pairing, setPairing] = useState(false);

  // Desktop manual device add
  const [showManualForm, setShowManualForm] = useState(false);
  const [manualName, setManualName] = useState("");
  const [manualIp, setManualIp] = useState("");
  const [manualOs, setManualOs] = useState("Android / Mobile");

  useEffect(() => {
    if (isDesktop) {
      api.getPairingInfo().then(setPairingInfo).catch(() => {});
    }
  }, [isDesktop]);

  const handleLanPair = async (e: React.FormEvent) => {
    e.preventDefault();
    setPairing(true);
    setPairStatus(null);
    try {
      const list = await api.pairWithPcLan(pcIp, pairCode, mobileName);
      setPairStatus({
        ok: true,
        text: `Connected! ${list.length} devices are now synced.`,
      });
      onRefresh?.();
    } catch (err) {
      setPairStatus({
        ok: false,
        text: String(err),
      });
    } finally {
      setPairing(false);
    }
  };

  const handleManualAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!manualName.trim()) return;
    await api.pairRemoteDevice({
      name: manualName.trim(),
      hostname: manualName.trim(),
      os_version: manualOs,
      device_type: "laptop",
      ip_address: manualIp.trim() || undefined,
    });
    setManualName("");
    setManualIp("");
    setShowManualForm(false);
    onRefresh?.();
  };

  return (
    <div className="space-y-6">
      <div className="bg-card border rounded-lg p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold">Device Management ({devices.length})</h2>
          <p className="text-xs text-muted-foreground">
            Pair your Mobile (`NexaBackup.apk`) and PC (`NexaBackup.exe`) over the same Wi-Fi / Hotspot.
          </p>
        </div>
        <button
          onClick={() => setShowManualForm((v) => !v)}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
        >
          <Plus className="w-3.5 h-3.5" />
          Add Device
        </button>
      </div>

      {/* Desktop: Show PC's LAN IP & 6-Digit Pairing Code */}
      {isDesktop && pairingInfo && (
        <div className="bg-blue-50 dark:bg-blue-950/30 border border-blue-200 dark:border-blue-900 rounded-lg p-4 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2 text-xs font-semibold text-blue-900 dark:text-blue-200">
              <Shield className="w-4 h-4" />
              Pair Mobile / Another PC to This Computer
            </div>
            <p className="text-xs text-blue-700 dark:text-blue-300">
              Open <strong>NexaBackup.apk</strong> on your phone (or open{" "}
              <span className="font-mono font-semibold">
                http://{pairingInfo.lan_ip}:{pairingInfo.port}
              </span>{" "}
              in your phone browser) and enter this IP &amp; Pairing Code:
            </p>
          </div>
          <div className="flex items-center gap-4 shrink-0">
            <div className="bg-card border rounded-md px-3 py-1.5 text-center">
              <div className="text-[10px] text-muted-foreground uppercase">PC LAN IP</div>
              <div className="font-mono text-xs font-semibold">{pairingInfo.lan_ip}</div>
            </div>
            <div className="bg-card border rounded-md px-3 py-1.5 text-center">
              <div className="text-[10px] text-muted-foreground uppercase">Pairing Code</div>
              <div className="font-mono text-sm font-bold tracking-widest text-primary">
                {pairingInfo.pairing_code}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* Mobile / Web: Connect & Pair with PC */}
      {!isDesktop && (
        <form onSubmit={handleLanPair} className="bg-card border rounded-lg p-4 space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold">
            <Link2 className="w-4 h-4 text-primary" />
            Connect &amp; Pair with Windows PC (Same Wi-Fi / Hotspot)
          </div>
          <p className="text-xs text-muted-foreground">
            Enter your PC&apos;s LAN IP and 6-digit Pairing Code shown on your PC&apos;s NexaBackup Devices page.
          </p>
          {pairStatus && (
            <div
              className={`p-2.5 rounded text-xs ${
                pairStatus.ok
                  ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                  : "bg-red-50 text-red-700 border border-red-200"
              }`}
            >
              {pairStatus.text}
            </div>
          )}
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <input
              required
              value={pcIp}
              onChange={(e) => setPcIp(e.target.value)}
              placeholder="PC LAN IP (e.g. 192.168.1.15)"
              className="px-3 py-2 rounded-md border bg-background text-xs font-mono"
            />
            <input
              required
              value={pairCode}
              onChange={(e) => setPairCode(e.target.value)}
              placeholder="6-Digit Pairing Code"
              className="px-3 py-2 rounded-md border bg-background text-xs font-mono"
            />
            <input
              value={mobileName}
              onChange={(e) => setMobileName(e.target.value)}
              placeholder="This Phone Name (e.g. Aditya-Phone)"
              className="px-3 py-2 rounded-md border bg-background text-xs"
            />
          </div>
          <button
            disabled={pairing}
            type="submit"
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-md bg-primary text-primary-foreground text-xs font-medium"
          >
            <Smartphone className="w-3.5 h-3.5" />
            {pairing ? "Pairing..." : "Pair with PC"}
          </button>
        </form>
      )}

      {/* Manual Device Add Form */}
      {showManualForm && (
        <form onSubmit={handleManualAdd} className="bg-card border rounded-lg p-4 space-y-3">
          <div className="text-xs font-semibold">Add Device Manually</div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <input
              required
              value={manualName}
              onChange={(e) => setManualName(e.target.value)}
              placeholder="Device Name (e.g. My-Phone)"
              className="px-3 py-2 rounded-md border bg-background text-xs"
            />
            <input
              value={manualIp}
              onChange={(e) => setManualIp(e.target.value)}
              placeholder="IP Address (optional)"
              className="px-3 py-2 rounded-md border bg-background text-xs font-mono"
            />
            <input
              value={manualOs}
              onChange={(e) => setManualOs(e.target.value)}
              placeholder="OS (e.g. Android 14 / Windows 11)"
              className="px-3 py-2 rounded-md border bg-background text-xs"
            />
          </div>
          <div className="flex gap-2">
            <button
              type="submit"
              className="px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
            >
              Save Device
            </button>
            <button
              type="button"
              onClick={() => setShowManualForm(false)}
              className="px-3 py-1.5 rounded-md border text-xs"
            >
              Cancel
            </button>
          </div>
        </form>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {devices.map((dev) => (
          <div key={dev.id} className="bg-card border rounded-lg p-4 space-y-3">
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-2.5">
                <div className="w-9 h-9 rounded-md bg-primary/10 text-primary flex items-center justify-center">
                  {dev.device_type === "windows_server" ? (
                    <Server className="w-5 h-5" />
                  ) : (
                    <Laptop className="w-5 h-5" />
                  )}
                </div>
                <div>
                  <div className="text-sm font-semibold">{dev.name}</div>
                  <div className="text-xs text-muted-foreground">
                    {dev.hostname} · Group: {dev.group_name}
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <DeviceStatusBadge status={dev.status} />
                {!dev.is_local && (
                  <button
                    onClick={async () => {
                      await api.removeDevice(dev.id);
                      onRefresh?.();
                    }}
                    title="Remove Device"
                    className="p-1 text-muted-foreground hover:text-red-600"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2 pt-2 border-t text-xs">
              <div>
                <span className="text-muted-foreground">OS: </span>
                <span>{dev.os_version}</span>
              </div>
              <div>
                <span className="text-muted-foreground">IP: </span>
                <span className="font-mono">{dev.ip_address || "Local"}</span>
              </div>
              <div>
                <span className="text-muted-foreground">Long Paths: </span>
                <span>{systemInfo?.long_paths_supported ? "Supported" : "Standard"}</span>
              </div>
              <div>
                <span className="text-muted-foreground">Last Seen: </span>
                <span>{formatDate(dev.last_seen_at)}</span>
              </div>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
};
