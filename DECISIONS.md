# NexaBackup Technical Decisions

## TD-001: Multi-Crate Rust Workspace
- **Decision**: Split Rust code into `nexa-core`, `nexa-db`, `nexa-engine`, `nexa-net`, `nexa-service`, and `src-tauri`.
- **Rationale**: Allows the Windows Background Service (`nexa-service`) and the Tauri Desktop App (`src-tauri`) to share the exact same backup engine, database, and networking code without linking UI dependencies into the background service.

## TD-002: SQLite (`rusqlite` with `bundled` feature) in WAL Mode
- **Decision**: Use `rusqlite` with bundled SQLite 3 and `PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;`.
- **Rationale**: Eliminates external DLL dependencies on target Windows 10/11 and Server 2016–2025 machines, supports concurrent reads from the UI while the engine writes checkpoints, and guarantees crash-safe transactions.

## TD-003: BLAKE3 for Content & Chunk Hashing
- **Decision**: Use `blake3` for file and chunk integrity hashing.
- **Rationale**: Cryptographically strong, significantly faster than SHA-256 on modern x86_64 CPUs (SIMD/AVX2), and supports streaming incremental updates without loading large files into RAM.

## TD-004: Zstd for Compression
- **Decision**: Use `zstd` for chunk/file compression.
- **Rationale**: Superior speed-to-ratio trade-off across levels (Fast, Balanced, Maximum) and skips incompressible formats efficiently.

## TD-005: Tauri 2 + React + TypeScript + Tailwind CSS
- **Decision**: Build the desktop UI with Tauri 2, React, TypeScript, Tailwind CSS, and Lucide Icons.
- **Rationale**: Native WebView2 footprint on Windows 10/11 and Server, strict Rust IPC boundary, and clean Windows 11-inspired desktop styling.

## TD-006: Windows Long-Path & Unicode Support
- **Decision**: Normalize Windows paths internally to extended-length `\\?\` UNC/local paths when invoking `std::fs` / Windows APIs where supported, while displaying human-readable paths in the UI.
- **Rationale**: Prevents `MAX_PATH` (260-char) failures on deep folder hierarchies.
