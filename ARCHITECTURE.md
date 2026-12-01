# NexaBackup Architecture

## 1. Architectural Principles

1. **Strict Separation of Concerns**: The React/TypeScript UI never performs file copying, hashing, encryption, or network transfers. All heavy lifting runs in Rust crates.
2. **Service-Independent Engine**: `nexa-engine` and `nexa-db` are pure Rust libraries usable by both the Tauri desktop app (`src-tauri`) and the Windows Background Service (`nexa-service`).
3. **Crash-Safe Persistence**: SQLite in WAL mode with explicit transactions and schema migrations ensures transfer checkpoints survive abrupt shutdowns or network drops.
4. **Least Privilege & Zero-Trust Networking**: Unauthenticated devices cannot access backup endpoints. Pairing uses time-limited cryptographic verification; IPC between UI and Service validates every command.

## 2. Workspace Crate Topology

```
+-------------------------------------------------------------------+
|                     Desktop UI (React + TS)                       |
|  Dashboard | Wizard | Devices | Jobs | Restore | Storage | Logs   |
+---------------------------------+---------------------------------+
                                  | Tauri IPC (invoke / events)
+---------------------------------v---------------------------------+
|                    Tauri Host (src-tauri)                         |
|  System Tray | Native Dialogs | IPC Bridge | Local Engine Runner  |
+----------------+----------------------------------+---------------+
                 |                                  | Named Pipe / gRPC (planned)
                 |                                  v
                 |                   +------------------------------+
                 |                   | Windows Service (nexa-service)|
                 |                   | Scheduler | Queue | Retry    |
                 |                   +--------------+---------------+
                 |                                  |
                 v                                  v
+-------------------------------------------------------------------+
|                  Core Backup Engine (nexa-engine)                 |
|  Scanner | Chunker | BLAKE3 Hasher | Zstd | Crypto | VSS | Verify |
+----------------+----------------------------------+---------------+
                 |                                  |
                 v                                  v
+---------------------------------+ +-------------------------------+
|     Database Layer (nexa-db)    | |   Networking Layer (nexa-net) |
|  SQLite (WAL) | Migrations      | |  mDNS/UDP | TLS/QUIC | Relay  |
+---------------------------------+ +-------------------------------+
                 |                                  |
                 +----------------+-----------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|                     Core Primitives (nexa-core)                   |
|  Domain Models | Error Types | OS Compat Checks | Structured Logs |
+-------------------------------------------------------------------+
```

## 3. Component Responsibilities

- **`nexa-core`**: Canonical domain structs (`Device`, `BackupJob`, `BackupRun`, `BackupFile`, `ChunkMeta`, `TransferState`), `NexaError` enum, OS version & capability detection (`Windows 10/11`, `Server 2016-2025`), and `tracing`-based structured logging with secret redaction.
- **`nexa-db`**: SQLite connection pool (`rusqlite` with bundled SQLite), versioned SQL migrations, transactional repositories for jobs, runs, files, chunks, versions, devices, storage locations, schedules, and audit logs.
- **`nexa-engine`**: Multi-threaded directory walker (`ignore`/`walkdir` with Windows long-path `\\?\` handling), streaming chunker, `BLAKE3` content hashing, `zstd` compression, `AES-256-GCM` / `ChaCha20-Poly1305` authenticated encryption, incremental/differential change detection, smart resume, restore, and verification.
- **`nexa-net`**: LAN discovery, cryptographic pairing, TLS 1.3 / QUIC transport, bandwidth throttling, and relay client fallback.
- **`nexa-service`**: Windows Service Control Manager (SCM) integration, background job queue, scheduler, network/power state listeners, and authenticated named-pipe IPC.
- **`src-tauri` + `src/`**: Windows 11-inspired desktop interface, system tray, real-time progress events, native file/folder/drive pickers.
