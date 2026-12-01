import React from "react";
import { Laptop, Server, Shield } from "lucide-react";
import type { Device, SystemInfo } from "@/types/nexa";
import { DeviceStatusBadge } from "@/components/StatusBadge";
import { formatDate } from "@/lib/api";

interface DevicesPageProps {
  devices: Device[];
  systemInfo: SystemInfo | null;
}

export const DevicesPage: React.FC<DevicesPageProps> = ({ devices, systemInfo }) => {
  return (
    <div className="space-y-6">
      <div className="bg-card border rounded-lg p-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold">Device Management</h2>
          <p className="text-xs text-muted-foreground">
            Manage local and paired Windows PCs / Servers. Remote LAN & Internet pairing arrives in Phases 4–6.
          </p>
        </div>
        <div className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-muted text-xs text-muted-foreground">
          <Shield className="w-3.5 h-3.5" />
          Cryptographic Pairing Ready (Phase 4)
        </div>
      </div>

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
              <DeviceStatusBadge status={dev.status} />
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
