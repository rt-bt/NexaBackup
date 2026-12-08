use std::process::Command;

/// Desktop & Start Menu shortcuts and installation are handled by the MSI / NSIS installers.
/// Avoids runtime self-copying and hidden PowerShell shortcut scripts that trigger AV heuristics.
pub fn ensure_windows_shortcuts() {}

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
