import React, { useState } from "react";
import { Bell, Download, Menu, Moon, Plus, Smartphone, Sun } from "lucide-react";
import type { LogEntry, NavSection } from "@/types/nexa";
import { formatDate, isTauriRuntime } from "@/lib/api";

interface TopBarProps {
  title: string;
  subtitle: string;
  theme: "light" | "dark";
  onToggleTheme: () => void;
  onNavigate: (section: NavSection) => void;
  onOpenMobileMenu: () => void;
  logs: LogEntry[];
}

export const TopBar: React.FC<TopBarProps> = ({
  title,
  subtitle,
  theme,
  onToggleTheme,
  onNavigate,
  onOpenMobileMenu,
  logs,
}) => {
  const [showNotifications, setShowNotifications] = useState(false);
  const recentAlerts = logs.slice(0, 8);
  const isDesktop = isTauriRuntime();

  return (
    <header className="h-14 shrink-0 border-b bg-card px-4 md:px-6 flex items-center justify-between gap-2 relative">
      <div className="flex items-center gap-2.5 min-w-0">
        <button
          onClick={onOpenMobileMenu}
          className="md:hidden p-2 rounded-md border bg-background hover:bg-muted text-muted-foreground"
          aria-label="Open menu"
        >
          <Menu className="w-4 h-4" />
        </button>
        <div className="min-w-0">
          <h1 className="text-sm md:text-base font-semibold tracking-tight truncate">{title}</h1>
          <p className="text-[11px] md:text-xs text-muted-foreground truncate hidden sm:block">
            {subtitle}
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2 shrink-0">
        {(isDesktop || (typeof location !== "undefined" && location.port === "17420")) && (
          <button
            onClick={() => onNavigate("settings")}
            title="Check for App Updates"
            className="inline-flex items-center gap-1.5 px-2.5 md:px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
          >
            <Download className="w-3.5 h-3.5 text-primary" />
            <span className="hidden sm:inline">Update</span>
          </button>
        )}
        {!isDesktop && (
          <>
            <a
              href="https://drive.usercontent.google.com/download?id=1P-PSlhtXWraW6ygWODRWAVPLoUCvt1z0&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              title="Download Windows Installer (.msi)"
              className="inline-flex items-center gap-1.5 px-2.5 md:px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
            >
              <Download className="w-3.5 h-3.5 text-primary" />
              <span className="hidden sm:inline">Windows .msi</span>
            </a>
            <a
              href="https://drive.usercontent.google.com/download?id=1k3hFCDW-eAaKNxhqDWFR1EjlqvUPxBmq&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              title="Download Windows App (.exe)"
              className="inline-flex items-center gap-1.5 px-2.5 md:px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
            >
              <Download className="w-3.5 h-3.5 text-primary" />
              <span className="hidden sm:inline">Windows .exe</span>
            </a>
            <a
              href="https://drive.usercontent.google.com/download?id=1rvtJfeDL5ClnEUIT4t5suGCDDlblaitK&export=download&confirm=t"
              target="_blank"
              rel="noreferrer"
              title="Download Android APK"
              className="inline-flex items-center gap-1.5 px-2.5 md:px-3 py-1.5 rounded-md border bg-background hover:bg-muted text-xs font-medium transition-colors"
            >
              <Smartphone className="w-3.5 h-3.5 text-emerald-600" />
              <span className="hidden sm:inline">Android .apk</span>
            </a>
          </>
        )}

        <button
          onClick={() => onNavigate("backup")}
          className="inline-flex items-center gap-1.5 px-2.5 md:px-3 py-1.5 rounded-md bg-primary text-primary-foreground text-xs font-medium hover:opacity-95 transition-opacity"
        >
          <Plus className="w-3.5 h-3.5" />
          <span className="hidden sm:inline">Create Backup</span>
          <span className="sm:hidden">Backup</span>
        </button>

        <button
          onClick={onToggleTheme}
          title={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
          className="p-2 rounded-md border bg-background hover:bg-muted text-muted-foreground hover:text-foreground transition-colors"
        >
          {theme === "light" ? <Moon className="w-4 h-4" /> : <Sun className="w-4 h-4" />}
        </button>

        <button
          onClick={() => setShowNotifications((v) => !v)}
          title="Notifications"
          className="p-2 rounded-md border bg-background hover:bg-muted text-muted-foreground hover:text-foreground transition-colors relative"
        >
          <Bell className="w-4 h-4" />
          {recentAlerts.some((l) => l.level === "ERROR" || l.level === "WARN") && (
            <span className="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-amber-500" />
          )}
        </button>
      </div>

      {showNotifications && (
        <div className="absolute right-4 md:right-6 top-14 mt-1 w-80 sm:w-96 bg-card border rounded-lg shadow-lg z-50 overflow-hidden">
          <div className="px-4 py-2.5 border-b flex items-center justify-between">
            <span className="text-xs font-semibold">Recent Notifications & Events</span>
            <button
              onClick={() => {
                setShowNotifications(false);
                onNavigate("activity");
              }}
              className="text-xs text-primary hover:underline"
            >
              View All
            </button>
          </div>
          <div className="max-h-80 overflow-y-auto divide-y">
            {recentAlerts.length === 0 ? (
              <div className="p-4 text-xs text-muted-foreground text-center">
                No recent events recorded.
              </div>
            ) : (
              recentAlerts.map((log) => (
                <div key={log.id} className="px-4 py-2.5 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className={`font-semibold ${
                        log.level === "ERROR"
                          ? "text-red-600 dark:text-red-400"
                          : log.level === "WARN"
                          ? "text-amber-600 dark:text-amber-400"
                          : "text-blue-600 dark:text-blue-400"
                      }`}
                    >
                      {log.level} · {log.category}
                    </span>
                    <span className="text-[11px] text-muted-foreground">
                      {formatDate(log.created_at)}
                    </span>
                  </div>
                  <p className="mt-1 text-foreground break-words">{log.message}</p>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </header>
  );
};
