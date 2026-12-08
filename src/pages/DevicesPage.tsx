import React, { useEffect, useRef, useState } from "react";
import { Download, Laptop, Link2, Plus, QrCode, RefreshCw, Server, Shield, Smartphone, Trash2, Upload } from "lucide-react";
import QRCode from "qrcode";
import jsQR from "jsqr";
import type { Device, PairingInfo, SystemInfo } from "@/types/nexa";
import { DeviceStatusBadge } from "@/components/StatusBadge";
import { api, formatDate, isTauriRuntime } from "@/lib/api";

interface DevicesPageProps {
  devices: Device[];
  systemInfo: SystemInfo | null;
  onRefresh?: () => void;
  onTransferTo?: (ip: string) => void;
}

export const DevicesPage: React.FC<DevicesPageProps> = ({
  devices,
  systemInfo,
  onRefresh,
  onTransferTo,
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
  const [scanning, setScanning] = useState(false);
  const [qrDataUrl, setQrDataUrl] = useState<string | null>(null);
  const [qrStatus, setQrStatus] = useState<{ ok: boolean; text: string } | null>(null);
  const [qrConnecting, setQrConnecting] = useState(false);
  const qrInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    api.getPairingInfo().then(setPairingInfo).catch(() => {});
    if (!isDesktop && onRefresh) {
      const timer = setInterval(() => {
        onRefresh();
      }, 5000);
      return () => clearInterval(timer);
    }
  }, [isDesktop, onRefresh]);

  useEffect(() => {
    if (!pairingInfo) {
      setQrDataUrl(null);
      return;
    }
    const payload = JSON.stringify({
      app: "nexabackup",
      v: 1,
      ip: pairingInfo.lan_ip,
      port: pairingInfo.port,
      code: pairingInfo.pairing_code,
      name: systemInfo?.hostname ?? "NexaBackup-System",
    });
    QRCode.toDataURL(payload, { width: 220, margin: 2 })
      .then(setQrDataUrl)
      .catch(() => setQrDataUrl(null));
  }, [pairingInfo, systemInfo?.hostname]);

  const handleDownloadQr = () => {
    if (!qrDataUrl) return;
    const a = document.createElement("a");
    a.href = qrDataUrl;
    a.download = `nexabackup-qr-${systemInfo?.hostname || "system"}.png`;
    a.click();
  };

  const handleQrUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;

    setQrConnecting(true);
    setQrStatus(null);
    try {
      const dataUrl = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result));
        reader.onerror = () => reject(new Error("Could not read QR image file"));
        reader.readAsDataURL(file);
      });

      const img = await new Promise<HTMLImageElement>((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(new Error("Invalid image file"));
        image.src = dataUrl;
      });

      const canvas = document.createElement("canvas");
      canvas.width = img.width;
      canvas.height = img.height;
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error("Canvas context unavailable");
      ctx.drawImage(img, 0, 0);
      const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);

      const decoded = jsQR(imageData.data, imageData.width, imageData.height);
      if (!decoded?.data) {
        throw new Error("No valid QR code found in the uploaded image.");
      }

      const parsed = JSON.parse(decoded.data) as {
        app?: string;
        ip?: string;
        port?: number;
        code?: string;
        name?: string;
      };
      if (parsed.app !== "nexabackup" || !parsed.ip || !parsed.code) {
        throw new Error("This QR code is not a NexaBackup pairing QR code.");
      }

      const list = await api.connectPeerViaQr(parsed.ip, parsed.port ?? 17420, parsed.code);
      setQrStatus({
        ok: true,
        text: `Connected locally to ${parsed.name || parsed.ip} (${parsed.ip})! ${list.length} devices synced.`,
      });
      onRefresh?.();
    } catch (err) {
      setQrStatus({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setQrConnecting(false);
    }
  };

  const handleScanNetwork = async () => {
    setScanning(true);
    try {
      await api.scanLanDevices();
      onRefresh?.();
    } finally {
      setScanning(false);
    }
  };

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
            LAN devices running NexaBackup are auto-discovered automatically, or pair via IP &amp; code.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={handleScanNetwork}
            disabled={scanning}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border text-xs font-medium hover:bg-accent disabled:opacity-60"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
            {scanning ? "Scanning..." : "Scan Network"}
          </button>
          <button
            onClick={() => setShowManualForm((v) => !v)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium"
          >
            <Plus className="w-3.5 h-3.5" />
            Add Device
          </button>
        </div>
      </div>

      {/* QR Code Local Connect (Generate on Backup System / Upload on Restore System) */}
      <div className="bg-card border rounded-lg p-4 space-y-4">
        <div className="flex items-center gap-2 text-xs font-semibold">
          <QrCode className="w-4 h-4 text-primary" />
          QR Code Local Connect (Backup ↔ Restore System)
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {pairingInfo && qrDataUrl && (
            <div className="border rounded-md p-3 flex items-center gap-4 bg-muted/20">
              <img
                src={qrDataUrl}
                alt="NexaBackup System QR Code"
                className="w-28 h-28 rounded border bg-white p-1 shrink-0"
              />
              <div className="space-y-2">
                <div className="text-xs font-semibold">
                  1. Backup System QR ({systemInfo?.hostname || pairingInfo.lan_ip})
                </div>
                <p className="text-[11px] text-muted-foreground">
                  Download or scan this QR code from the system you want to restore/connect to.
                </p>
                <button
                  type="button"
                  onClick={handleDownloadQr}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md border bg-background text-xs font-medium hover:bg-accent"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download QR (.png)
                </button>
              </div>
            </div>
          )}

          <div className="border rounded-md p-3 flex flex-col justify-between gap-3 bg-muted/20">
            <div className="space-y-1">
              <div className="text-xs font-semibold">
                {pairingInfo ? "2. Upload QR Code (Connect Another System)" : "Upload System QR Code to Connect Locally"}
              </div>
              <p className="text-[11px] text-muted-foreground">
                Upload the QR code image generated on the source system to pair both systems over LAN.
              </p>
            </div>
            {qrStatus && (
              <div
                className={`p-2 rounded text-xs ${
                  qrStatus.ok
                    ? "bg-emerald-50 text-emerald-700 border border-emerald-200 dark:bg-emerald-950/30 dark:text-emerald-300 dark:border-emerald-900"
                    : "bg-red-50 text-red-700 border border-red-200 dark:bg-red-950/30 dark:text-red-300 dark:border-red-900"
                }`}
              >
                {qrStatus.text}
              </div>
            )}
            <div>
              <input
                ref={qrInputRef}
                type="file"
                accept="image/*"
                onChange={handleQrUpload}
                className="hidden"
              />
              <button
                type="button"
                disabled={qrConnecting}
                onClick={() => qrInputRef.current?.click()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium disabled:opacity-60"
              >
                <Upload className="w-3.5 h-3.5" />
                {qrConnecting ? "Connecting..." : "Upload QR Code"}
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Desktop: Show PC's LAN IP & 6-Digit Pairing Code */}
      {pairingInfo && (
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
                {!dev.is_local && dev.ip_address && onTransferTo && (
                  <button
                    onClick={() => onTransferTo(dev.ip_address!)}
                    className="px-2 py-1 rounded border text-[11px] font-medium hover:bg-accent"
                  >
                    Send Data
                  </button>
                )}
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
