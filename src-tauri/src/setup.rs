use std::path::PathBuf;
use std::process::Command;

/// Installs NexaBackup.exe into %LOCALAPPDATA%\NexaBackup\NexaBackup.exe (if run from elsewhere)
/// and creates Desktop + Start Menu shortcuts pointing to it with the embedded icon.
pub fn ensure_windows_shortcuts() {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };

        let install_dir = dirs_local_app_data().join("NexaBackup");
        let _ = std::fs::create_dir_all(&install_dir);
        let installed_exe = install_dir.join("NexaBackup.exe");

        // Copy executable to %LOCALAPPDATA%\NexaBackup\NexaBackup.exe if running from Downloads/Temp
        let target_exe = if current_exe != installed_exe {
            if std::fs::copy(&current_exe, &installed_exe).is_ok() {
                installed_exe
            } else {
                current_exe
            }
        } else {
            installed_exe
        };

        let exe_str = target_exe.to_string_lossy().replace('\'', "''");
        let work_dir = target_exe
            .parent()
            .map(|p| p.to_string_lossy().replace('\'', "''"))
            .unwrap_or_default();

        // Create Desktop and Start Menu shortcuts using WScript.Shell
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $desktop = [Environment]::GetFolderPath('Desktop'); \
             $s1 = $ws.CreateShortcut((Join-Path $desktop 'NexaBackup.lnk')); \
             $s1.TargetPath = '{exe_str}'; \
             $s1.WorkingDirectory = '{work_dir}'; \
             $s1.IconLocation = '{exe_str},0'; \
             $s1.Description = 'NexaBackup - Fast. Secure. Reliable.'; \
             $s1.Save(); \
             $programs = [Environment]::GetFolderPath('Programs'); \
             $s2 = $ws.CreateShortcut((Join-Path $programs 'NexaBackup.lnk')); \
             $s2.TargetPath = '{exe_str}'; \
             $s2.WorkingDirectory = '{work_dir}'; \
             $s2.IconLocation = '{exe_str},0'; \
             $s2.Description = 'NexaBackup - Fast. Secure. Reliable.'; \
             $s2.Save()"
        );

        let _ = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps_script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

pub fn open_in_default_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        // Use rundll32 url.dll,FileProtocolHandler which reliably opens the default browser
        // even when launched from a GUI subsystem app without a console window.
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
}

#[cfg(target_os = "windows")]
fn dirs_local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
