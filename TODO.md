# NexaBackup Active TODO

## Phase 1: Project Foundation
- [ ] Initialize `package.json`, Vite, React 18+, TypeScript, Tailwind CSS, Lucide Icons
- [ ] Initialize Cargo workspace (`nexa-core`, `nexa-db`, `nexa-engine`, `src-tauri`)
- [ ] Install Rust toolchain (`rustup`) and verify Windows build environment
- [ ] Implement SQLite schema & migrations (`nexa-db`)
- [ ] Implement structured rotating logging (`nexa-core`)
- [ ] Build Tauri 2 application shell, branding/icons, tray, and 9-page navigation
- [ ] Wire Dashboard and Settings to real SQLite data

## Phase 2: Local Backup
- [ ] Implement multi-threaded file/folder/drive scanner with exclusions
- [ ] Implement 5-step Backup Wizard with native Windows pickers
- [ ] Implement real streaming copy engine + BLAKE3 verification + progress events
- [ ] Write & run automated tests for local backup
