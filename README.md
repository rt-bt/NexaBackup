# NexaBackup

**Fast. Secure. Reliable.**

NexaBackup is a production-oriented Windows multi-PC backup, recovery, synchronization, and remote backup application built with **Tauri 2**, **React**, **TypeScript**, **Tailwind CSS**, and a high-performance **Rust** core engine.

## Downloads

### Google Drive (Direct Links)
- **NexaBackup Folder (All Files)**: [Open Google Drive Folder](https://drive.google.com/drive/folders/1uDP88B4h4OuELLkUfYzmd6-AUwng5xyB)
- **Windows Installer (.msi)**: [Download Gemtech_BackUp_Machine.msi](https://drive.usercontent.google.com/download?id=1P-PSlhtXWraW6ygWODRWAVPLoUCvt1z0&export=download&confirm=t)
- **Windows App (.exe)**: [Download Gemtech_BackUp_Machine.exe](https://drive.usercontent.google.com/download?id=1k3hFCDW-eAaKNxhqDWFR1EjlqvUPxBmq&export=download&confirm=t)
- **Android App (.apk)**: [Download NexaBackup.apk](https://drive.usercontent.google.com/download?id=1rvtJfeDL5ClnEUIT4t5suGCDDlblaitK&export=download&confirm=t)

### GitHub Releases
- **Windows Installer (.msi)**: [Download NexaBackup.msi](https://github.com/rt-bt/NexaBackup/releases/download/windows-latest/NexaBackup.msi)
- **Windows Setup (.exe)**: [Download NexaBackup-Setup.exe](https://github.com/rt-bt/NexaBackup/releases/download/windows-latest/NexaBackup-Setup.exe)
- **Windows Portable (.exe)**: [Download NexaBackup.exe](https://github.com/rt-bt/NexaBackup/releases/download/windows-latest/NexaBackup.exe)
- **Android App (.apk)**: [Download NexaBackup.apk](https://github.com/rt-bt/NexaBackup/releases/download/android-latest/NexaBackup.apk)

## Key Capabilities (Planned & Implemented)

- **Multi-Mode Backup**: File-level, folder-level, and drive-level file backup; incremental and differential strategies; chunk-based transfer with smart resume.
- **Multi-PC & Server Support**: Windows 10/11 (64-bit) and Windows Server 2016/2019/2022/2025 over LAN, WAN, and Internet (direct + encrypted relay fallback).
- **Security First**: Authenticated device pairing, TLS/QUIC transport encryption, authenticated at-rest encryption (AES-256-GCM / ChaCha20-Poly1305), and ransomware-resistant retention controls.
- **Windows Integration**: Native Windows Background Service, Volume Shadow Copy Service (VSS) for locked files, system tray integration, and MSI/EXE installer.

## Project Structure

```
NexaBackup/
├── src/                    # React + TypeScript + Tailwind CSS frontend
├── src-tauri/              # Tauri 2 desktop host & IPC bridge
├── crates/
│   ├── nexa-core/          # Shared types, errors, config, crypto primitives
│   ├── nexa-db/            # SQLite database, migrations, repositories
│   ├── nexa-engine/        # Multi-threaded scanner, chunker, hasher, copy/restore
│   ├── nexa-net/           # LAN discovery, pairing, TLS/QUIC transport
│   └── nexa-service/       # Windows Background Service & scheduler
├── docs/                   # Additional technical guides
└── *.md                    # Architecture, Roadmap, Features, Security, Testing docs
```

## Documentation

- [ARCHITECTURE.md](file:///d:/Project/NexaBackup/ARCHITECTURE.md) — Modular system design & IPC boundaries
- [ROADMAP.md](file:///d:/Project/NexaBackup/ROADMAP.md) — 10-phase incremental development plan
- [FEATURES.md](file:///d:/Project/NexaBackup/FEATURES.md) — Live feature completion tracker
- [DECISIONS.md](file:///d:/Project/NexaBackup/DECISIONS.md) — Technical & architectural decision log
- [BACKUP_ENGINE.md](file:///d:/Project/NexaBackup/BACKUP_ENGINE.md) — Chunking, hashing, incremental, resume, and VSS design
- [SECURITY.md](file:///d:/Project/NexaBackup/SECURITY.md) — Threat model, encryption, pairing, and ransomware protection
- [NETWORKING.md](file:///d:/Project/NexaBackup/NETWORKING.md) — LAN, WAN, Internet, NAT traversal, and relay architecture
- [WINDOWS_SERVICE.md](file:///d:/Project/NexaBackup/WINDOWS_SERVICE.md) — Windows Service, IPC, and OS compatibility matrix
- [TESTING.md](file:///d:/Project/NexaBackup/TESTING.md) — Test strategy, verification matrix, and executed results
- [CHANGELOG.md](file:///d:/Project/NexaBackup/CHANGELOG.md) — Versioned change history
- [TODO.md](file:///d:/Project/NexaBackup/TODO.md) — Active backlog and next tasks
