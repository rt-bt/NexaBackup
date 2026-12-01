# NexaBackup Development Roadmap

Development proceeds strictly in phases. Each phase must compile, pass its tests, and be documented before advancing.

## Phase 1: Project Foundation (Current)
- [x] Workspace & documentation scaffolding
- [ ] Tauri 2 + React + TypeScript + Tailwind CSS + Lucide Icons initialization
- [ ] Rust workspace (`nexa-core`, `nexa-db`, `nexa-engine`, `src-tauri`)
- [ ] SQLite database with versioned migrations
- [ ] Structured rotating logging (`tracing`)
- [ ] Windows 11-inspired application shell, 9-item sidebar navigation, light/dark theme
- [ ] Live Dashboard wired to SQLite & Rust backend
- [ ] Settings UI persisted to SQLite

## Phase 2: Local Backup
- [ ] Native Windows file, folder, and drive pickers
- [ ] Multi-threaded file/folder/drive scanner with long-path & Unicode support
- [ ] Exclusion rules (extensions, wildcards, folders, presets)
- [ ] Streaming copy engine with real progress events (bytes, files, speed, ETA)
- [ ] Pause, Resume, Cancel, Retry controls
- [ ] Post-backup BLAKE3 hash verification & skipped/failed file reporting

## Phase 3: Advanced Backup Engine
- [ ] Content-defined / fixed-size chunking with persistent `backup_chunks` & `transfer_states`
- [ ] Incremental & differential backup policies
- [ ] Smart resume across app/service restarts and interruptions
- [ ] Zstd compression (None, Fast, Balanced, Maximum)
- [ ] File versioning & retention policies
- [ ] Reference-tracked deduplication & safe garbage collection

## Phase 4: LAN & PC-to-PC
- [ ] LAN device discovery (UDP multicast / mDNS)
- [ ] Cryptographic device pairing with expiring codes & rate limiting
- [ ] Mutual TLS / QUIC transport
- [ ] PC-to-PC and PC-to-Server transfers with bandwidth control

## Phase 5: Multi-Device Management
- [ ] Device groups (Office, Home, Servers, Clients, Remote, Custom)
- [ ] Centralized job assignment & backup policies
- [ ] Concurrent job queue & conflict prevention

## Phase 6: WAN & Internet Connectivity
- [ ] WAN connection profiles & backup windows
- [ ] NAT traversal / direct connection & encrypted relay fallback
- [ ] End-to-end encryption (relay never sees plaintext)

## Phase 7: Restore System
- [ ] 7-step Restore Wizard
- [ ] Single file, multi-file, folder, full backup, and version restore
- [ ] Conflict resolution (Replace, Skip, Rename, Alternate folder)
- [ ] Remote restore to another device

## Phase 8: Windows Integration & Advanced Features
- [ ] Windows Background Service (`nexa-service`) & named-pipe IPC
- [ ] Volume Shadow Copy Service (VSS) for locked files
- [ ] Real backup scheduler & missed-job handling
- [ ] Bandwidth controller, Storage Management, CSV/PDF Reports, Windows Toast Notifications, Wake-on-LAN

## Phase 9: Security Hardening
- [ ] At-rest encryption (password & key-based) + recovery key
- [ ] Ransomware-resistant storage, bulk-change anomaly detection, retention lock
- [ ] Security audit logs & device revocation

## Phase 10: Release & Installer
- [ ] WiX (MSI) / NSIS (EXE) Windows installer with service registration
- [ ] Upgrade, repair, uninstall with data preservation options
- [ ] Compatibility matrix validation across Windows 10/11 and Server 2016–2025
