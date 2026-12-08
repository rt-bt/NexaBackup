use serde::Serialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;
use tauri::AppHandle;

const VERSION_CHECK_URL: &str =
    "https://raw.githubusercontent.com/rt-bt/NexaBackup/main/package.json";
const EXE_DOWNLOAD_URLS: [&str; 2] = [
    "https://github.com/rt-bt/NexaBackup/releases/download/windows-latest/NexaBackup.exe",
    "https://drive.usercontent.google.com/download?id=1k3hFCDW-eAaKNxhqDWFR1EjlqvUPxBmq&export=download&confirm=t",
];

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub download_url: String,
}

pub fn check_for_update() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let script = format!(
        "(Invoke-RestMethod -Uri '{VERSION_CHECK_URL}' -TimeoutSec 10).version"
    );

    let out = run_hidden_powershell(&script)?;
    let latest = out.trim().trim_matches('"').to_string();
    if latest.is_empty() {
        return Err("Could not fetch latest version from GitHub.".into());
    }

    let update_available = is_newer_version(&latest, &current);
    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest,
        update_available,
        download_url: EXE_DOWNLOAD_URLS[0].to_string(),
    })
}

pub fn download_and_install_update(app: AppHandle) -> Result<String, String> {
    let temp_exe = std::env::temp_dir().join("NexaBackup_update.exe");
    let _ = fs::remove_file(&temp_exe);

    let mut downloaded = false;
    let mut last_err = String::new();

    for url in EXE_DOWNLOAD_URLS {
        let dest_escaped = temp_exe.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Invoke-WebRequest -Uri '{url}' -OutFile '{dest_escaped}' -UseBasicParsing -TimeoutSec 180"
        );
        match run_hidden_powershell(&script) {
            Ok(_) if is_valid_pe_exe(&temp_exe) => {
                downloaded = true;
                break;
            }
            Ok(_) => {
                last_err = "Downloaded file was not a valid Windows executable.".into();
                let _ = fs::remove_file(&temp_exe);
            }
            Err(e) => {
                last_err = e;
            }
        }
    }

    if !downloaded {
        return Err(format!("Update download failed: {last_err}"));
    }

    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let local_app_exe = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("NexaBackup")
        .join("NexaBackup.exe");

    let temp_str = temp_exe.to_string_lossy().replace('\'', "''");
    let curr_str = current_exe.to_string_lossy().replace('\'', "''");
    let local_str = local_app_exe.to_string_lossy().replace('\'', "''");

    let replace_script = format!(
        "Start-Sleep -Seconds 2; \
         Get-Process -Name '*nexabackup*' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; \
         Start-Sleep -Milliseconds 700; \
         Copy-Item -Force '{temp_str}' '{curr_str}'; \
         if ('{curr_str}' -ne '{local_str}') {{ \
           New-Item -ItemType Directory -Force -Path (Split-Path '{local_str}') | Out-Null; \
           Copy-Item -Force '{temp_str}' '{local_str}' \
         }}; \
         Remove-Item -Force '{temp_str}' -ErrorAction SilentlyContinue; \
         Start-Process '{curr_str}'"
    );

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &replace_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to launch updater: {e}"))?;
    }

    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        app.exit(0);
    });

    Ok("Update downloaded! NexaBackup is restarting with the new version...".into())
}

fn is_valid_pe_exe(path: &PathBuf) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < 1_000_000 {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 2];
    f.read_exact(&mut magic).is_ok() && &magic == b"MZ"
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

fn run_hidden_powershell(script: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("PowerShell error: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() {
                "Request failed".into()
            } else {
                err
            });
        }
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = script;
        Err("Self-update is only supported on Windows.".into())
    }
}
