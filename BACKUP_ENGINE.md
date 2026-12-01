# NexaBackup Engine Design

## 1. Pipeline Overview
1. **Scan**: Multi-threaded directory traversal (`walkdir` / `ignore` or parallel worker pool) with exclusion matching (`*.tmp`, `*.log`, custom globs, folder paths) and OS-level attribute/timestamp extraction.
2. **Change Detection**:
   - **Full**: Process all matched files.
   - **Incremental**: Compare `(size, modified_ns, file_id)` against the latest verified run; re-hash when metadata differs or when user triggers "Scan for Changes".
   - **Differential**: Compare against the latest verified *Full* backup run.
3. **Chunking & Streaming**:
   - Files above the chunk threshold (default 4 MiB) are streamed in fixed/bounded chunks without loading the full file into memory.
   - Each chunk is hashed with `BLAKE3`, optionally compressed with `zstd`, and optionally encrypted with `AES-256-GCM`.
4. **Checkpoint & Smart Resume**:
   - Every verified chunk is recorded in `backup_chunks` and `transfer_states` inside SQLite.
   - On interruption (network drop, sleep, restart), resuming re-validates source `(size, mtime)` and skips already-verified chunks. Incomplete destination files are never marked complete.
5. **Verification**:
   - Streaming hash verification during write and optional post-backup read-back verification.
   - Skipped, locked, or permission-denied files are logged explicitly with reason codes—never silently dropped.
6. **VSS Integration (Windows)**:
   - When backing up locked files on NTFS volumes, `nexa-engine` requests a Volume Shadow Copy snapshot via Windows VSS APIs (Phase 8), reads from the snapshot device path, and releases the snapshot immediately after completion.
