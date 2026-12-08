use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;
use tauri::AppHandle;

const VERSION_CHECK_URL: &str =
    "https://raw.githubusercontent.com/rt-bt/NexaBackup/main/package.json";
const MSI_DOWNLOAD_URL: &str =
    "https://drive.usercontent.google.com/download?id=1P-PSlhtXWraW6ygWODRWAVPLoUCvt1z0&export=download&confirm=t";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub download_url: String,
}

pub fn check_for_update() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let out = Command::new("curl.exe")
        .args(["-fsSL", "--max-time", "15", VERSION_CHECK_URL])
        .output()
        .map_err(|e| format!("Failed to run curl.exe: {e}"))?;

    if !out.status.success() {
        return Err("Could not reach GitHub to check for updates.".into());
    }

    let json: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid version response: {e}"))?;
    let latest = json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if latest.is_empty() {
        return Err("Could not read latest version from GitHub.".into());
    }

    let update_available = is_newer_version(&latest, &current);
    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest,
        update_available,
        download_url: MSI_DOWNLOAD_URL.to_string(),
    })
}

pub fn download_and_install_update(app: AppHandle) -> Result<String, String> {
    let downloads_dir = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Downloads"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = fs::create_dir_all(&downloads_dir);
    let msi_path = downloads_dir.join("Gemtech_BackUp_Machine_Update.msi");
    let _ = fs::remove_file(&msi_path);

    let out = Command::new("curl.exe")
        .args([
            "-fL",
            "--max-time",
            "180",
            "-o",
            &msi_path.to_string_lossy(),
            MSI_DOWNLOAD_URL,
        ])
        .output()
        .map_err(|e| format!("Failed to start download: {e}"))?;

    if !out.status.success() || !is_valid_msi(&msi_path) {
        let _ = fs::remove_file(&msi_path);
        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "Update download failed. Please check your internet connection.".into()
        } else {
            format!("Update download failed: {err_msg}")
        });
    }

    Command::new("msiexec.exe")
        .args(["/i", &msi_path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("Failed to launch MSI installer: {e}"))?;

    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        app.exit(0);
    });

    Ok("Update installer downloaded! Launching Gemtech BackUp Machine setup...".into())
}

fn is_valid_msi(path: &PathBuf) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < 1_000_000 {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && magic == [0xD0, 0xCF, 0x11, 0xE0]
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> (u64, u64, u64) {
        let mut parts = v.trim().trim_start_matches('v').split('.');
        let maj = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let min = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let pat = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        (maj, min, pat)
    };
    parse(latest) > parse(current)
}
