use nexa_core::{NexaError, Result};
use rusqlite::Connection;

const MIGRATION_001_INIT: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS device_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    hostname TEXT NOT NULL,
    os_version TEXT NOT NULL,
    device_type TEXT NOT NULL,
    group_name TEXT NOT NULL DEFAULT 'Clients',
    ip_address TEXT,
    status TEXT NOT NULL DEFAULT 'online',
    is_local INTEGER NOT NULL DEFAULT 0,
    last_seen_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_jobs (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    source_paths_json TEXT NOT NULL,
    destination_path TEXT NOT NULL,
    destination_device_id TEXT NOT NULL,
    backup_type TEXT NOT NULL DEFAULT 'incremental',
    compression TEXT NOT NULL DEFAULT 'balanced',
    verify_after_backup INTEGER NOT NULL DEFAULT 1,
    encrypt INTEGER NOT NULL DEFAULT 0,
    exclusions_json TEXT NOT NULL DEFAULT '[]',
    schedule_cron TEXT,
    schedule_label TEXT NOT NULL DEFAULT 'Manual',
    status TEXT NOT NULL DEFAULT 'idle',
    last_run_at TEXT,
    next_run_at TEXT,
    last_size_bytes INTEGER NOT NULL DEFAULT 0,
    last_file_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_sources (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    source_kind TEXT NOT NULL DEFAULT 'folder'
);

CREATE TABLE IF NOT EXISTS backup_destinations (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    device_id TEXT NOT NULL,
    path TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_runs (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    job_name TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    total_files INTEGER NOT NULL DEFAULT 0,
    processed_files INTEGER NOT NULL DEFAULT 0,
    skipped_files INTEGER NOT NULL DEFAULT 0,
    failed_files INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    transferred_bytes INTEGER NOT NULL DEFAULT 0,
    verified_files INTEGER NOT NULL DEFAULT 0,
    error_message TEXT
);

CREATE TABLE IF NOT EXISTS backup_files (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    run_id TEXT NOT NULL REFERENCES backup_runs(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    source_path TEXT NOT NULL,
    dest_path TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    modified_ns INTEGER NOT NULL,
    blake3_hash TEXT NOT NULL,
    verified INTEGER NOT NULL DEFAULT 0,
    backed_up_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_backup_files_job_rel ON backup_files(job_id, relative_path);

CREATE TABLE IF NOT EXISTS backup_versions (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    version_number INTEGER NOT NULL,
    file_size INTEGER NOT NULL,
    blake3_hash TEXT NOT NULL,
    storage_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_chunks (
    id TEXT PRIMARY KEY,
    chunk_hash TEXT NOT NULL,
    chunk_size INTEGER NOT NULL,
    ref_count INTEGER NOT NULL DEFAULT 1,
    storage_path TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS transfer_states (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES backup_runs(id) ON DELETE CASCADE,
    source_path TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    modified_ns INTEGER NOT NULL,
    bytes_copied INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS backup_file_issues (
    id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL REFERENCES backup_runs(id) ON DELETE CASCADE,
    file_path TEXT NOT NULL,
    issue_type TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS schedules (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES backup_jobs(id) ON DELETE CASCADE,
    frequency TEXT NOT NULL,
    cron_expr TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    next_run_at TEXT
);

CREATE TABLE IF NOT EXISTS restore_jobs (
    id TEXT PRIMARY KEY,
    source_job_id TEXT NOT NULL,
    target_path TEXT NOT NULL,
    status TEXT NOT NULL,
    files_restored INTEGER NOT NULL DEFAULT 0,
    bytes_restored INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE TABLE IF NOT EXISTS storage_locations (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    storage_type TEXT NOT NULL,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    available_bytes INTEGER NOT NULL DEFAULT 0,
    used_by_backups_bytes INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS security_events (
    id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    severity TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS application_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    level TEXT NOT NULL,
    category TEXT NOT NULL,
    message TEXT NOT NULL,
    details TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_logs_created_at ON logs(created_at DESC);
"#;

pub fn run_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
    )
    .map_err(|e| NexaError::Database(e.to_string()))?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

    if current_version < 1 {
        conn.execute_batch(MIGRATION_001_INIT)
            .map_err(|e| NexaError::Database(e.to_string()))?;
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (1, datetime('now'))",
            [],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
    }

    if current_version < 2 {
        let _ = conn.execute(
            "ALTER TABLE backup_jobs ADD COLUMN backup_format TEXT NOT NULL DEFAULT 'direct'",
            [],
        );
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (2, datetime('now'))",
            [],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
    }

    Ok(())
}
