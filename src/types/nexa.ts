export type DeviceType =
  | "desktop_pc"
  | "laptop"
  | "windows_server"
  | "external_drive"
  | "network_share";

export type DeviceStatus = "online" | "offline" | "pairing_pending";

export interface Device {
  id: string;
  name: string;
  hostname: string;
  os_version: string;
  device_type: DeviceType;
  group_name: string;
  ip_address: string | null;
  status: DeviceStatus;
  is_local: boolean;
  last_seen_at: string;
  created_at: string;
}

export type BackupType = "full" | "incremental" | "differential";
export type BackupFormat = "direct" | "zip" | "rar" | "iso";
export type CompressionMode = "none" | "fast" | "balanced" | "maximum";
export type JobStatus =
  | "idle"
  | "running"
  | "paused"
  | "completed"
  | "failed"
  | "interrupted"
  | "cancelled";

export interface BackupJob {
  id: string;
  name: string;
  description: string;
  source_paths: string[];
  destination_path: string;
  destination_device_id: string;
  backup_type: BackupType;
  backup_format: BackupFormat;
  compression: CompressionMode;
  verify_after_backup: boolean;
  encrypt: boolean;
  exclusions: string[];
  schedule_cron: string | null;
  schedule_label: string;
  status: JobStatus;
  last_run_at: string | null;
  next_run_at: string | null;
  last_size_bytes: number;
  last_file_count: number;
  created_at: string;
  updated_at: string;
}

export interface CreateBackupJobInput {
  name: string;
  description: string;
  source_paths: string[];
  destination_path: string;
  backup_type: BackupType;
  backup_format: BackupFormat;
  compression: CompressionMode;
  verify_after_backup: boolean;
  encrypt: boolean;
  exclusions: string[];
  schedule_label: string;
}

export interface BackupRun {
  id: string;
  job_id: string;
  job_name: string;
  status: JobStatus;
  started_at: string;
  finished_at: string | null;
  total_files: number;
  processed_files: number;
  skipped_files: number;
  failed_files: number;
  total_bytes: number;
  transferred_bytes: number;
  verified_files: number;
  error_message: string | null;
}

export interface BackupFileIssue {
  id: string;
  run_id: string;
  file_path: string;
  issue_type: string;
  reason: string;
  created_at: string;
}

export interface BackupProgressEvent {
  run_id: string;
  job_id: string;
  job_name: string;
  status: JobStatus;
  current_file: string;
  total_files: number;
  processed_files: number;
  skipped_files: number;
  failed_files: number;
  total_bytes: number;
  transferred_bytes: number;
  speed_bytes_per_sec: number;
  percent: number;
}

export interface StorageLocation {
  id: string;
  name: string;
  path: string;
  storage_type: string;
  total_bytes: number;
  available_bytes: number;
  used_by_backups_bytes: number;
  is_writable: boolean;
}

export interface LogEntry {
  id: number;
  level: string;
  category: string;
  message: string;
  details: string | null;
  created_at: string;
}

export interface DashboardStats {
  total_devices: number;
  online_devices: number;
  offline_devices: number;
  total_backup_bytes: number;
  total_storage_used_bytes: number;
  total_jobs: number;
  running_jobs: number;
  completed_jobs: number;
  failed_jobs: number;
  paused_jobs: number;
  last_backup_at: string | null;
  next_scheduled_at: string | null;
}

export interface AppSettings {
  theme: string;
  start_on_boot: boolean;
  default_compression: CompressionMode;
  default_verify: boolean;
  transfer_threads: number;
  buffer_size_kb: number;
  bandwidth_limit_mbps: number;
  global_exclusions: string[];
  notifications_enabled: boolean;
  onboarding_completed: boolean;
}

export interface VolumeInfo {
  name: string;
  mount_point: string;
  file_system: string;
  total_bytes: number;
  available_bytes: number;
  is_removable: boolean;
}

export interface SystemInfo {
  hostname: string;
  os_name: string;
  os_version: string;
  kernel_version: string;
  is_server: boolean;
  long_paths_supported: boolean;
  vss_supported: boolean;
  app_version: string;
  data_dir: string;
}

export interface PairingInfo {
  lan_ip: string;
  port: number;
  pairing_code: string;
}

export interface TransferItem {
  id: string;
  target_ip: string;
  target_name: string;
  source_paths: string[];
  dest_folder: string;
  status: "running" | "paused" | "completed" | "failed";
  total_bytes: number;
  transferred_bytes: number;
  files_total: number;
  files_done: number;
  current_file: string;
  speed_mbps: number;
  error: string | null;
  updated_at: number;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  download_url: string;
}

export interface BackupSnapshot {
  path: string;
  day_folder: string;
  job_name: string;
  size_bytes: number;
  age_days: number;
  protected: boolean;
  auto_delete_in_days: number;
}

export type NavSection =
  | "dashboard"
  | "backup"
  | "devices"
  | "transfer"
  | "jobs"
  | "restore"
  | "storage"
  | "activity"
  | "reports"
  | "settings";
