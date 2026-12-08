import React from "react";
import {
  Activity,
  ArrowRightLeft,
  Briefcase,
  FileBarChart2,
  FolderUp,
  HardDrive,
  Laptop,
  LayoutDashboard,
  RotateCcw,
  Settings,
  ShieldCheck,
  X,
} from "lucide-react";
import type { BackupProgressEvent, NavSection } from "@/types/nexa";

interface SidebarProps {
  active: NavSection;
  onNavigate: (section: NavSection) => void;
  activeProgress: Record<string, BackupProgressEvent>;
  hostname: string;
  mobileOpen?: boolean;
  onCloseMobile?: () => void;
}

const NAV_ITEMS: { id: NavSection; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "backup", label: "Backup", icon: FolderUp },
  { id: "devices", label: "Devices", icon: Laptop },
  { id: "transfer", label: "Data Transfer", icon: ArrowRightLeft },
  { id: "jobs", label: "Backup Jobs", icon: Briefcase },
  { id: "restore", label: "Restore", icon: RotateCcw },
  { id: "storage", label: "Storage", icon: HardDrive },
  { id: "activity", label: "Activity", icon: Activity },
  { id: "reports", label: "Reports", icon: FileBarChart2 },
  { id: "settings", label: "Settings", icon: Settings },
];

export const Sidebar: React.FC<SidebarProps> = ({
  active,
  onNavigate,
  activeProgress,
  hostname,
  mobileOpen = false,
  onCloseMobile,
}) => {
  const runningList = Object.values(activeProgress).filter(
    (p) => p.status === "running" || p.status === "paused"
  );

  const handleNav = (id: NavSection) => {
    onNavigate(id);
    onCloseMobile?.();
  };

  const content = (
    <aside className="w-60 h-full shrink-0 border-r bg-card flex flex-col justify-between select-none">
      <div>
        <div className="h-14 px-4 flex items-center justify-between border-b">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-blue-600 to-indigo-600 flex items-center justify-center text-white shadow-sm">
              <ShieldCheck className="w-5 h-5" />
            </div>
            <div className="leading-tight">
              <div className="font-semibold text-sm tracking-tight">NexaBackup</div>
              <div className="text-[11px] text-muted-foreground">Fast. Secure. Reliable.</div>
            </div>
          </div>
          {onCloseMobile && (
            <button
              onClick={onCloseMobile}
              className="md:hidden p-1.5 rounded-md hover:bg-muted text-muted-foreground"
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>

        <nav className="p-2.5 space-y-0.5">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = active === item.id;
            return (
              <button
                key={item.id}
                onClick={() => handleNav(item.id)}
                className={`w-full flex items-center gap-2.5 px-3 py-2 rounded-md text-sm font-medium transition-colors ${
                  isActive
                    ? "bg-primary/10 text-primary"
                    : "text-muted-foreground hover:bg-muted hover:text-foreground"
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" />
                <span className="truncate">{item.label}</span>
                {item.id === "activity" && runningList.length > 0 && (
                  <span className="ml-auto inline-flex items-center justify-center px-1.5 py-0.5 text-[10px] font-semibold rounded-full bg-primary text-primary-foreground">
                    {runningList.length}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      <div className="p-3 border-t bg-muted/40">
        <div className="flex items-center gap-2">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              runningList.length > 0 ? "bg-blue-500 animate-pulse" : "bg-emerald-500"
            }`}
          />
          <span className="text-xs font-medium truncate">
            {runningList.length > 0
              ? `${runningList.length} backup${runningList.length > 1 ? "s" : ""} active`
              : "Engine Ready"}
          </span>
        </div>
        <div className="mt-1 text-[11px] text-muted-foreground truncate">
          Host: {hostname || "Local PC"}
        </div>
      </div>
    </aside>
  );

  return (
    <>
      <div className="hidden md:flex h-full">{content}</div>
      {mobileOpen && (
        <div className="fixed inset-0 z-50 md:hidden flex">
          <div className="fixed inset-0 bg-black/40" onClick={onCloseMobile} />
          <div className="relative z-10 h-full">{content}</div>
        </div>
      )}
    </>
  );
};
