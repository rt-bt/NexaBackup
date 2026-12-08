use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    DesktopPc,
    Laptop,
    WindowsServer,
    ExternalDrive,
    NetworkShare,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Online,
    Offline,
    PairingPending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub hostname: String,
    pub os_version: String,
    pub device_type: DeviceType,
    pub group_name: String,
    pub ip_address: Option<String>,
    pub status: DeviceStatus,
    pub is_local: bool,
    pub last_seen_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupType {
    Full,
    Incremental,
    Differential,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompressionMode {
    None,
    Fast,
    Balanced,
    Maximum,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupFormat {
    Direct,
    Zip,
    Rar,
    Iso,
}

impl Default for BackupFormat {
    fn default() -> Self {
        Self::Direct
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Idle,
    Running,
    Paused,
    Completed,
    Failed,
    Interrupted,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupJob {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source_paths: Vec<String>,
    pub destination_path: String,
    pub destination_device_id: String,
    pub backup_type: BackupType,
    #[serde(default)]
    pub backup_format: BackupFormat,
    pub compression: CompressionMode,
    pub verify_after_backup: bool,
    pub encrypt: bool,
    pub exclusions: Vec<String>,
    pub schedule_cron: Option<String>,
    pub schedule_label: String,
    pub status: JobStatus,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
    pub last_size_bytes: u64,
    pub last_file_count: u64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBackupJobInput {
    pub name: String,
    pub description: String,
    pub source_paths: Vec<String>,
    pub destination_path: String,
    pub backup_type: BackupType,
    #[serde(default)]
    pub backup_format: BackupFormat,
    pub compression: CompressionMode,
    pub verify_after_backup: bool,
    pub encrypt: bool,
    pub exclusions: Vec<String>,
    pub schedule_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRun {
    pub id: String,
    pub job_id: String,
    pub job_name: String,
    pub status: JobStatus,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub total_files: u64,
    pub processed_files: u64,
    pub skipped_files: u64,
    pub failed_files: u64,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub verified_files: u64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupFileIssue {
    pub id: String,
    pub run_id: String,
    pub file_path: String,
    pub issue_type: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupProgressEvent {
    pub run_id: String,
    pub job_id: String,
    pub job_name: String,
    pub status: JobStatus,
    pub current_file: String,
    pub total_files: u64,
    pub processed_files: u64,
    pub skipped_files: u64,
    pub failed_files: u64,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub speed_bytes_per_sec: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageLocation {
    pub id: String,
    pub name: String,
    pub path: String,
    pub storage_type: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_by_backups_bytes: u64,
    pub is_writable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: i64,
    pub level: String,
    pub category: String,
    pub message: String,
    pub details: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub total_devices: u64,
    pub online_devices: u64,
    pub offline_devices: u64,
    pub total_backup_bytes: u64,
    pub total_storage_used_bytes: u64,
    pub total_jobs: u64,
    pub running_jobs: u64,
    pub completed_jobs: u64,
    pub failed_jobs: u64,
    pub paused_jobs: u64,
    pub last_backup_at: Option<String>,
    pub next_scheduled_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub start_on_boot: bool,
    pub default_compression: CompressionMode,
    pub default_verify: bool,
    pub transfer_threads: u32,
    pub buffer_size_kb: u32,
    pub bandwidth_limit_mbps: u32,
    pub global_exclusions: Vec<String>,
    pub notifications_enabled: bool,
    pub onboarding_completed: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            start_on_boot: true,
            default_compression: CompressionMode::Balanced,
            default_verify: true,
            transfer_threads: 4,
            buffer_size_kb: 1024,
            bandwidth_limit_mbps: 0,
            global_exclusions: vec![
                "*.tmp".to_string(),
                "*.temp".to_string(),
                "Thumbs.db".to_string(),
                "desktop.ini".to_string(),
                "$RECYCLE.BIN".to_string(),
                "System Volume Information".to_string(),
            ],
            notifications_enabled: true,
            onboarding_completed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub kernel_version: String,
    pub is_server: bool,
    pub long_paths_supported: bool,
    pub vss_supported: bool,
    pub app_version: String,
    pub data_dir: String,
}
