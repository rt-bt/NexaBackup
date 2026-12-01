use crate::models::{SystemInfo, VolumeInfo};
use std::path::PathBuf;
use sysinfo::{Disks, System};

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("NexaBackup")
}

pub fn detect_system_info() -> SystemInfo {
    let hostname = System::host_name().unwrap_or_else(|| "LOCAL-PC".to_string());
    let os_name = System::name().unwrap_or_else(|| "Windows".to_string());
    let os_version = System::long_os_version().unwrap_or_else(|| "Windows 10/11".to_string());
    let kernel_version = System::kernel_version().unwrap_or_default();
    let is_server = os_version.to_lowercase().contains("server");

    SystemInfo {
        hostname,
        os_name,
        os_version,
        kernel_version,
        is_server,
        long_paths_supported: check_long_paths_enabled(),
        vss_supported: cfg!(target_os = "windows"),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: app_data_dir().to_string_lossy().to_string(),
    }
}

pub fn list_volumes() -> Vec<VolumeInfo> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .iter()
        .map(|d| VolumeInfo {
            name: d.name().to_string_lossy().to_string(),
            mount_point: d.mount_point().to_string_lossy().to_string(),
            file_system: d.file_system().to_string_lossy().to_string(),
            total_bytes: d.total_space(),
            available_bytes: d.available_space(),
            is_removable: d.is_removable(),
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn check_long_paths_enabled() -> bool {
    // Extended-length \\?\ paths work on Windows 10/11 and Server 2016+ regardless of registry,
    // and we normalize paths with \\?\ in the engine.
    true
}

#[cfg(not(target_os = "windows"))]
fn check_long_paths_enabled() -> bool {
    true
}
