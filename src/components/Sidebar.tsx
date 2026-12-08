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

  const NAV_GROUPS: {
    heading: string;
    items: { id: NavSection; label: string; icon: React.ComponentType<{ className?: string }> }[];
  }[] = [
    {
      heading: "PROTECTION",
      items: [
        { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
        { id: "backup", label: "New Backup", icon: FolderUp },
        { id: "devices", label: "Devices & LAN", icon: Laptop },
        { id: "transfer", label: "Data Transfer", icon: ArrowRightLeft },
      ],
    },
    {
      heading: "OPERATIONS",
      items: [
        { id: "jobs", label: "Backup Jobs", icon: Briefcase },
        { id: "restore", label: "Restore", icon: RotateCcw },
        { id: "storage", label: "Storage Volumes", icon: HardDrive },
      ],
    },
    {
      heading: "SYSTEM",
      items: [
        { id: "activity", label: "Activity Monitor", icon: Activity },
        { id: "reports", label: "Reports & Logs", icon: FileBarChart2 },
        { id: "settings", label: "Settings & Update", icon: Settings },
      ],
    },
  ];

  const content = (
    <aside className="w-64 h-full shrink-0 border-r border-slate-800 bg-slate-950 text-slate-200 flex flex-col justify-between select-none">
      <div className="flex-1 overflow-y-auto">
        {/* Enterprise Brand Header */}
        <div className="px-3.5 py-3 border-b border-slate-800/90 bg-slate-900/70">
          <div className="flex items-center justify-between gap-2">
            <div className="bg-white rounded px-2 py-1.5 flex items-center justify-center shadow-sm w-full">
              <img
                src="/gemtech-logo.png"
                alt="Gemtech Logo"
                className="h-8 w-auto object-contain"
              />
            </div>
            {onCloseMobile && (
              <button
                onClick={onCloseMobile}
                className="md:hidden p-1.5 rounded hover:bg-slate-800 text-slate-400"
              >
                <X className="w-4 h-4" />
              </button>
            )}
          </div>
          <div className="mt-2 px-0.5 leading-tight">
            <div className="font-bold text-[13px] tracking-tight text-white">
              Gemtech BackUp Machine
            </div>
            <div className="text-[10px] text-slate-400 font-medium mt-0.5">
              Powered by Simran IT Solution
            </div>
          </div>
        </div>

        {/* Grouped Desktop Navigation */}
        <nav className="p-2.5 space-y-4">
          {NAV_GROUPS.map((group) => (
            <div key={group.heading} className="space-y-0.5">
              <div className="px-2.5 pb-1 text-[10px] font-semibold tracking-wider text-slate-500">
                {group.heading}
              </div>
              {group.items.map((item) => {
                const Icon = item.icon;
                const isActive = active === item.id;
                return (
                  <button
                    key={item.id}
                    onClick={() => handleNav(item.id)}
                    className={`w-full flex items-center gap-2.5 px-2.5 py-2 rounded-r text-xs font-medium transition-colors border-l-2 ${
                      isActive
                        ? "border-red-500 bg-red-600/15 text-white"
                        : "border-transparent text-slate-400 hover:bg-slate-900 hover:text-slate-100"
                    }`}
                  >
                    <Icon className={`w-4 h-4 shrink-0 ${isActive ? "text-red-400" : ""}`} />
                    <span className="truncate">{item.label}</span>
                    {item.id === "activity" && runningList.length > 0 && (
                      <span className="ml-auto inline-flex items-center justify-center px-1.5 py-0.5 text-[10px] font-semibold rounded bg-red-600 text-white">
                        {runningList.length}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          ))}
        </nav>
      </div>

      {/* Bottom Desktop Status Strip */}
      <div className="p-3 border-t border-slate-800 bg-slate-900/80">
        <div className="flex items-center gap-2">
          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              runningList.length > 0 ? "bg-red-500 animate-pulse" : "bg-emerald-500"
            }`}
          />
          <span className="text-[11px] font-semibold text-slate-200 truncate">
            {runningList.length > 0
              ? `${runningList.length} active operation${runningList.length > 1 ? "s" : ""}`
              : "Backup Engine Online"}
          </span>
        </div>
        <div className="mt-1 text-[10px] text-slate-400 font-mono truncate">
          HOST: {hostname || "LOCAL-PC"}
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
