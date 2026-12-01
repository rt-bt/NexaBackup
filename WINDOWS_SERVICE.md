# NexaBackup Windows Service & Compatibility

## 1. Supported Operating Systems
- **Desktop**: Windows 10 (64-bit), Windows 11 (64-bit)
- **Server**: Windows Server 2016, 2019, 2022, 2025

## 2. OS Compatibility Checks
At startup, `nexa-core::platform` queries Windows build numbers and capabilities rather than assuming uniform behavior:
- Long-path awareness (`\\?\` prefix & registry `LongPathsEnabled` status)
- VSS availability and service privileges
- Windows Toast Notification support (Desktop vs. Server Core/Session 0)

## 3. Windows Background Service (`nexa-service`)
- Registers with Windows Service Control Manager (SCM) to run in Session 0 without requiring an interactive user login.
- Owns the job scheduler, transfer queue, retry loop, and network/power state monitors.
- Communicates with the Tauri Desktop UI over an authenticated Windows Named Pipe (`\\.\pipe\NexaBackupService`).
