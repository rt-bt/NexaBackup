# Changelog

## [0.1.0-alpha] - Phase 1 & Phase 2 Foundation
- Created full project architecture, roadmap, feature tracker, security, networking, engine, Windows service, and testing documentation.
- Initialized multi-crate Rust workspace (`nexa-core`, `nexa-db`, `nexa-engine`, `src-tauri`) and React + TypeScript + Tailwind CSS + Tauri 2 frontend.
- Implemented SQLite database in WAL mode with 17 tables and versioned migrations (`nexa-db`).
- Implemented structured rotating logging (`tracing-appender`) and SQLite audit logs.
- Built 9-page Windows 11-inspired desktop UI (Dashboard, 5-step Backup Wizard, Devices, Backup Jobs, Restore, Storage, Activity Monitor, Reports with CSV export, Settings) with Light/Dark theme and System Tray.
- Implemented real streaming local file/folder/drive backup engine with `\\?\` extended path handling, `globset` exclusions, atomic `.nexapart` writes, BLAKE3 hash verification, incremental skip, and pause/resume/cancel controls.
- Verified with `npm run build` and `cargo test -p nexa-engine` (2/2 passed).
