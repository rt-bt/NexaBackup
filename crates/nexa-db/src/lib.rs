pub mod migrations;

use chrono::Utc;
use nexa_core::{
    AppSettings, BackupFileIssue, BackupFormat, BackupJob, BackupRun, BackupType, CompressionMode,
    CreateBackupJobInput, DashboardStats, Device, DeviceStatus, DeviceType, JobStatus, LogEntry,
    NexaError, Result, StorageLocation, SystemInfo,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| NexaError::Io {
                path: parent.to_string_lossy().to_string(),
                message: e.to_string(),
            })?;
        }

        let conn = Connection::open(db_path).map_err(|e| NexaError::Database(e.to_string()))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        migrations::run_migrations(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| NexaError::Database(e.to_string()))?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|e| NexaError::Database(format!("Mutex poisoned: {e}")))
    }

    pub fn ensure_local_device(&self, sys: &SystemInfo) -> Result<Device> {
        let conn = self.lock()?;
        let existing: Option<Device> = conn
            .query_row(
                "SELECT id, name, hostname, os_version, device_type, group_name, ip_address, status, is_local, last_seen_at, created_at FROM devices WHERE is_local = 1 LIMIT 1",
                [],
                Self::row_to_device,
            )
            .optional()
            .map_err(|e| NexaError::Database(e.to_string()))?;

        let now = Utc::now().to_rfc3339();
        if let Some(mut dev) = existing {
            conn.execute(
                "UPDATE devices SET hostname = ?1, os_version = ?2, last_seen_at = ?3, status = 'online' WHERE id = ?4",
                params![sys.hostname, sys.os_version, now, dev.id],
            )
            .map_err(|e| NexaError::Database(e.to_string()))?;
            dev.hostname = sys.hostname.clone();
            dev.os_version = sys.os_version.clone();
            dev.last_seen_at = now;
            dev.status = DeviceStatus::Online;
            return Ok(dev);
        }

        let dev_type = if sys.is_server {
            DeviceType::WindowsServer
        } else {
            DeviceType::DesktopPc
        };
        let group_name = if sys.is_server { "Servers" } else { "Clients" };
        let id = Uuid::new_v4().to_string();

        conn.execute(
            "INSERT INTO devices (id, name, hostname, os_version, device_type, group_name, ip_address, status, is_local, last_seen_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'online', 1, ?8, ?8)",
            params![
                id,
                format!("{} (This PC)", sys.hostname),
                sys.hostname,
                sys.os_version,
                serde_json::to_string(&dev_type).unwrap_or_else(|_| "\"desktop_pc\"".to_string()).trim_matches('"'),
                group_name,
                Some("127.0.0.1"),
                now,
            ],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        Ok(Device {
            id,
            name: format!("{} (This PC)", sys.hostname),
            hostname: sys.hostname.clone(),
            os_version: sys.os_version.clone(),
            device_type: dev_type,
            group_name: group_name.to_string(),
            ip_address: Some("127.0.0.1".to_string()),
            status: DeviceStatus::Online,
            is_local: true,
            last_seen_at: now.clone(),
            created_at: now,
        })
    }

    pub fn list_devices(&self) -> Result<Vec<Device>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, name, hostname, os_version, device_type, group_name, ip_address, status, is_local, last_seen_at, created_at FROM devices ORDER BY is_local DESC, name ASC")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_device)
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_remote_device(
        &self,
        id: &str,
        name: &str,
        hostname: &str,
        os_version: &str,
        device_type: &DeviceType,
        ip_address: Option<&str>,
    ) -> Result<Device> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        let dtype_str = enum_to_str(device_type);
        let group_name = if *device_type == DeviceType::WindowsServer {
            "Servers"
        } else {
            "Remote Devices"
        };

        conn.execute(
            "INSERT INTO devices (id, name, hostname, os_version, device_type, group_name, ip_address, status, is_local, last_seen_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'online', 0, ?8, ?8)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, hostname = excluded.hostname, os_version = excluded.os_version, ip_address = excluded.ip_address, status = 'online', last_seen_at = excluded.last_seen_at",
            params![id, name, hostname, os_version, dtype_str, group_name, ip_address, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        Ok(Device {
            id: id.to_string(),
            name: name.to_string(),
            hostname: hostname.to_string(),
            os_version: os_version.to_string(),
            device_type: device_type.clone(),
            group_name: group_name.to_string(),
            ip_address: ip_address.map(|s| s.to_string()),
            status: DeviceStatus::Online,
            is_local: false,
            last_seen_at: now.clone(),
            created_at: now,
        })
    }

    pub fn remove_device(&self, device_id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM devices WHERE id = ?1 AND is_local = 0",
            params![device_id],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn create_job(&self, input: CreateBackupJobInput, local_device_id: &str) -> Result<BackupJob> {
        if input.name.trim().is_empty() {
            return Err(NexaError::InvalidConfig("Job name cannot be empty".into()));
        }
        if input.source_paths.is_empty() {
            return Err(NexaError::InvalidConfig("At least one source path is required".into()));
        }
        if input.destination_path.trim().is_empty() {
            return Err(NexaError::InvalidConfig("Destination path is required".into()));
        }

        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let sources_json = serde_json::to_string(&input.source_paths)
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let exclusions_json = serde_json::to_string(&input.exclusions)
            .map_err(|e| NexaError::Database(e.to_string()))?;

        let btype = enum_to_str(&input.backup_type);
        let bfmt = enum_to_str(&input.backup_format);
        let comp = enum_to_str(&input.compression);

        conn.execute(
            "INSERT INTO backup_jobs (id, name, description, source_paths_json, destination_path, destination_device_id, backup_type, backup_format, compression, verify_after_backup, encrypt, exclusions_json, schedule_cron, schedule_label, status, last_size_bytes, last_file_count, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, NULL, ?13, 'idle', 0, 0, ?14, ?14)",
            params![
                id,
                input.name.trim(),
                input.description.trim(),
                sources_json,
                input.destination_path.trim(),
                local_device_id,
                btype,
                bfmt,
                comp,
                input.verify_after_backup as i32,
                input.encrypt as i32,
                exclusions_json,
                input.schedule_label,
                now,
            ],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        drop(conn);
        self.add_log(
            "INFO",
            "jobs",
            &format!("Created backup job '{}'", input.name.trim()),
            Some(&format!("Destination: {}", input.destination_path.trim())),
        )?;

        self.get_job(&id)?
            .ok_or_else(|| NexaError::JobNotFound(id))
    }

    pub fn get_job(&self, job_id: &str) -> Result<Option<BackupJob>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, name, description, source_paths_json, destination_path, destination_device_id, backup_type, compression, verify_after_backup, encrypt, exclusions_json, schedule_cron, schedule_label, status, last_run_at, next_run_at, last_size_bytes, last_file_count, created_at, updated_at, COALESCE(backup_format, 'direct') FROM backup_jobs WHERE id = ?1",
            params![job_id],
            Self::row_to_job,
        )
        .optional()
        .map_err(|e| NexaError::Database(e.to_string()))
    }

    pub fn list_jobs(&self) -> Result<Vec<BackupJob>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, name, description, source_paths_json, destination_path, destination_device_id, backup_type, compression, verify_after_backup, encrypt, exclusions_json, schedule_cron, schedule_label, status, last_run_at, next_run_at, last_size_bytes, last_file_count, created_at, updated_at, COALESCE(backup_format, 'direct') FROM backup_jobs ORDER BY updated_at DESC")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_job)
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn delete_job(&self, job_id: &str) -> Result<()> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM backup_jobs WHERE id = ?1", params![job_id])
            .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_due_scheduled_jobs(&self) -> Result<Vec<BackupJob>> {
        let jobs = self.list_jobs()?;
        let now = Utc::now();
        let mut due = Vec::new();
        for job in jobs {
            if job.status == JobStatus::Running {
                continue;
            }
            let Some(interval_secs) = parse_schedule_interval_secs(&job.schedule_label) else {
                continue;
            };
            let ref_time_str = job.last_run_at.as_deref().unwrap_or(&job.created_at);
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ref_time_str) {
                let elapsed = now.signed_duration_since(dt.with_timezone(&Utc)).num_seconds();
                if elapsed >= interval_secs {
                    due.push(job);
                }
            }
        }
        Ok(due)
    }

    pub fn mark_job_run_now(&self, job_id: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.update_job_status(job_id, &JobStatus::Completed, None, None, Some(&now))
    }

    pub fn update_job_schedule(&self, job_id: &str, schedule_label: &str) -> Result<()> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE backup_jobs SET schedule_label = ?1, updated_at = ?2 WHERE id = ?3",
            params![schedule_label, now, job_id],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn update_job_status(
        &self,
        job_id: &str,
        status: &JobStatus,
        last_size_bytes: Option<u64>,
        last_file_count: Option<u64>,
        last_run_at: Option<&str>,
    ) -> Result<()> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        let status_str = enum_to_str(status);
        conn.execute(
            "UPDATE backup_jobs SET status = ?1, updated_at = ?2,
             last_size_bytes = COALESCE(?3, last_size_bytes),
             last_file_count = COALESCE(?4, last_file_count),
             last_run_at = COALESCE(?5, last_run_at)
             WHERE id = ?6",
            params![
                status_str,
                now,
                last_size_bytes.map(|v| v as i64),
                last_file_count.map(|v| v as i64),
                last_run_at,
                job_id,
            ],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn create_run(&self, job_id: &str, job_name: &str) -> Result<BackupRun> {
        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO backup_runs (id, job_id, job_name, status, started_at) VALUES (?1, ?2, ?3, 'running', ?4)",
            params![id, job_id, job_name, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        Ok(BackupRun {
            id,
            job_id: job_id.to_string(),
            job_name: job_name.to_string(),
            status: JobStatus::Running,
            started_at: now,
            finished_at: None,
            total_files: 0,
            processed_files: 0,
            skipped_files: 0,
            failed_files: 0,
            total_bytes: 0,
            transferred_bytes: 0,
            verified_files: 0,
            error_message: None,
        })
    }

    pub fn finish_run(&self, run: &BackupRun) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE backup_runs SET status = ?1, finished_at = ?2, total_files = ?3, processed_files = ?4, skipped_files = ?5, failed_files = ?6, total_bytes = ?7, transferred_bytes = ?8, verified_files = ?9, error_message = ?10 WHERE id = ?11",
            params![
                enum_to_str(&run.status),
                run.finished_at,
                run.total_files as i64,
                run.processed_files as i64,
                run.skipped_files as i64,
                run.failed_files as i64,
                run.total_bytes as i64,
                run.transferred_bytes as i64,
                run.verified_files as i64,
                run.error_message,
                run.id,
            ],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<BackupRun>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, job_id, job_name, status, started_at, finished_at, total_files, processed_files, skipped_files, failed_files, total_bytes, transferred_bytes, verified_files, error_message FROM backup_runs ORDER BY started_at DESC LIMIT ?1")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let status_str: String = row.get(3)?;
                Ok(BackupRun {
                    id: row.get(0)?,
                    job_id: row.get(1)?,
                    job_name: row.get(2)?,
                    status: str_to_job_status(&status_str),
                    started_at: row.get(4)?,
                    finished_at: row.get(5)?,
                    total_files: row.get::<_, i64>(6)? as u64,
                    processed_files: row.get::<_, i64>(7)? as u64,
                    skipped_files: row.get::<_, i64>(8)? as u64,
                    failed_files: row.get::<_, i64>(9)? as u64,
                    total_bytes: row.get::<_, i64>(10)? as u64,
                    transferred_bytes: row.get::<_, i64>(11)? as u64,
                    verified_files: row.get::<_, i64>(12)? as u64,
                    error_message: row.get(13)?,
                })
            })
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn record_file_issue(
        &self,
        run_id: &str,
        file_path: &str,
        issue_type: &str,
        reason: &str,
    ) -> Result<()> {
        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO backup_file_issues (id, run_id, file_path, issue_type, reason, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, run_id, file_path, issue_type, reason, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_file_issues(&self, run_id: &str) -> Result<Vec<BackupFileIssue>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, run_id, file_path, issue_type, reason, created_at FROM backup_file_issues WHERE run_id = ?1 ORDER BY created_at DESC LIMIT 500")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![run_id], |row| {
                Ok(BackupFileIssue {
                    id: row.get(0)?,
                    run_id: row.get(1)?,
                    file_path: row.get(2)?,
                    issue_type: row.get(3)?,
                    reason: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn record_backup_file(
        &self,
        job_id: &str,
        run_id: &str,
        relative_path: &str,
        source_path: &str,
        dest_path: &str,
        file_size: u64,
        modified_ns: i64,
        blake3_hash: &str,
        verified: bool,
    ) -> Result<()> {
        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO backup_files (id, job_id, run_id, relative_path, source_path, dest_path, file_size, modified_ns, blake3_hash, verified, backed_up_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id,
                job_id,
                run_id,
                relative_path,
                source_path,
                dest_path,
                file_size as i64,
                modified_ns,
                blake3_hash,
                verified as i32,
                now,
            ],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn get_latest_file_record(
        &self,
        job_id: &str,
        relative_path: &str,
    ) -> Result<Option<(u64, i64, String)>> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT file_size, modified_ns, blake3_hash FROM backup_files WHERE job_id = ?1 AND relative_path = ?2 ORDER BY backed_up_at DESC LIMIT 1",
            params![job_id, relative_path],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|e| NexaError::Database(e.to_string()))
    }

    pub fn add_log(
        &self,
        level: &str,
        category: &str,
        message: &str,
        details: Option<&str>,
    ) -> Result<()> {
        let conn = self.lock()?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO logs (level, category, message, details, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![level, category, message, details, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_logs(&self, limit: usize) -> Result<Vec<LogEntry>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, level, category, message, details, created_at FROM logs ORDER BY id DESC LIMIT ?1")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(LogEntry {
                    id: row.get(0)?,
                    level: row.get(1)?,
                    category: row.get(2)?,
                    message: row.get(3)?,
                    details: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.lock()?;
        let json: Option<String> = conn
            .query_row(
                "SELECT value_json FROM application_settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| NexaError::Database(e.to_string()))?;

        match json {
            Some(s) => serde_json::from_str(&s).map_err(|e| NexaError::Database(e.to_string())),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.lock()?;
        let json =
            serde_json::to_string(settings).map_err(|e| NexaError::Database(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO application_settings (key, value_json, updated_at) VALUES ('app_settings', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![json, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn upsert_storage_location(&self, name: &str, path: &str, storage_type: &str) -> Result<StorageLocation> {
        let conn = self.lock()?;
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO storage_locations (id, name, path, storage_type, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET name = excluded.name, storage_type = excluded.storage_type",
            params![id, name, path, storage_type, now],
        )
        .map_err(|e| NexaError::Database(e.to_string()))?;

        let row = conn
            .query_row(
                "SELECT id, name, path, storage_type, total_bytes, available_bytes, used_by_backups_bytes FROM storage_locations WHERE path = ?1",
                params![path],
                |r| {
                    Ok(StorageLocation {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        path: r.get(2)?,
                        storage_type: r.get(3)?,
                        total_bytes: r.get::<_, i64>(4)? as u64,
                        available_bytes: r.get::<_, i64>(5)? as u64,
                        used_by_backups_bytes: r.get::<_, i64>(6)? as u64,
                        is_writable: Path::new(path).exists(),
                    })
                },
            )
            .map_err(|e| NexaError::Database(e.to_string()))?;
        Ok(row)
    }

    pub fn list_storage_locations(&self) -> Result<Vec<StorageLocation>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, name, path, storage_type, total_bytes, available_bytes, used_by_backups_bytes FROM storage_locations ORDER BY name ASC")
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                let path: String = r.get(2)?;
                let writable = Path::new(&path).exists();
                Ok(StorageLocation {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    path,
                    storage_type: r.get(3)?,
                    total_bytes: r.get::<_, i64>(4)? as u64,
                    available_bytes: r.get::<_, i64>(5)? as u64,
                    used_by_backups_bytes: r.get::<_, i64>(6)? as u64,
                    is_writable: writable,
                })
            })
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| NexaError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_dashboard_stats(&self) -> Result<DashboardStats> {
        let conn = self.lock()?;
        let total_devices: i64 = conn
            .query_row("SELECT COUNT(*) FROM devices", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let online_devices: i64 = conn
            .query_row("SELECT COUNT(*) FROM devices WHERE status = 'online'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let total_jobs: i64 = conn
            .query_row("SELECT COUNT(*) FROM backup_jobs", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let running_jobs: i64 = conn
            .query_row("SELECT COUNT(*) FROM backup_jobs WHERE status = 'running'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let completed_jobs: i64 = conn
            .query_row("SELECT COUNT(*) FROM backup_jobs WHERE status = 'completed'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let failed_jobs: i64 = conn
            .query_row("SELECT COUNT(*) FROM backup_jobs WHERE status = 'failed'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let paused_jobs: i64 = conn
            .query_row("SELECT COUNT(*) FROM backup_jobs WHERE status = 'paused'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let total_backup_bytes: i64 = conn
            .query_row("SELECT COALESCE(SUM(last_size_bytes), 0) FROM backup_jobs", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let last_backup_at: Option<String> = conn
            .query_row("SELECT MAX(finished_at) FROM backup_runs WHERE status = 'completed'", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;
        let next_scheduled_at: Option<String> = conn
            .query_row("SELECT MIN(next_run_at) FROM backup_jobs WHERE next_run_at IS NOT NULL", [], |r| r.get(0))
            .map_err(|e| NexaError::Database(e.to_string()))?;

        Ok(DashboardStats {
            total_devices: total_devices as u64,
            online_devices: online_devices as u64,
            offline_devices: (total_devices - online_devices).max(0) as u64,
            total_backup_bytes: total_backup_bytes as u64,
            total_storage_used_bytes: total_backup_bytes as u64,
            total_jobs: total_jobs as u64,
            running_jobs: running_jobs as u64,
            completed_jobs: completed_jobs as u64,
            failed_jobs: failed_jobs as u64,
            paused_jobs: paused_jobs as u64,
            last_backup_at,
            next_scheduled_at,
        })
    }

    fn row_to_device(row: &rusqlite::Row<'_>) -> rusqlite::Result<Device> {
        let dtype_str: String = row.get(4)?;
        let status_str: String = row.get(7)?;
        let dtype = serde_json::from_str(&format!("\"{dtype_str}\"")).unwrap_or(DeviceType::DesktopPc);
        let status = serde_json::from_str(&format!("\"{status_str}\"")).unwrap_or(DeviceStatus::Offline);
        Ok(Device {
            id: row.get(0)?,
            name: row.get(1)?,
            hostname: row.get(2)?,
            os_version: row.get(3)?,
            device_type: dtype,
            group_name: row.get(5)?,
            ip_address: row.get(6)?,
            status,
            is_local: row.get::<_, i32>(8)? != 0,
            last_seen_at: row.get(9)?,
            created_at: row.get(10)?,
        })
    }

    fn row_to_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<BackupJob> {
        let sources_json: String = row.get(3)?;
        let exclusions_json: String = row.get(10)?;
        let btype_str: String = row.get(6)?;
        let comp_str: String = row.get(7)?;
        let status_str: String = row.get(13)?;
        let bfmt_str: String = row.get(20)?;

        Ok(BackupJob {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            source_paths: serde_json::from_str(&sources_json).unwrap_or_default(),
            destination_path: row.get(4)?,
            destination_device_id: row.get(5)?,
            backup_type: serde_json::from_str(&format!("\"{btype_str}\""))
                .unwrap_or(BackupType::Incremental),
            backup_format: serde_json::from_str(&format!("\"{bfmt_str}\""))
                .unwrap_or(BackupFormat::Direct),
            compression: serde_json::from_str(&format!("\"{comp_str}\""))
                .unwrap_or(CompressionMode::Balanced),
            verify_after_backup: row.get::<_, i32>(8)? != 0,
            encrypt: row.get::<_, i32>(9)? != 0,
            exclusions: serde_json::from_str(&exclusions_json).unwrap_or_default(),
            schedule_cron: row.get(11)?,
            schedule_label: row.get(12)?,
            status: str_to_job_status(&status_str),
            last_run_at: row.get(14)?,
            next_run_at: row.get(15)?,
            last_size_bytes: row.get::<_, i64>(16)? as u64,
            last_file_count: row.get::<_, i64>(17)? as u64,
            created_at: row.get(18)?,
            updated_at: row.get(19)?,
        })
    }
}

fn enum_to_str<T: serde::Serialize>(val: &T) -> String {
    serde_json::to_string(val)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

pub fn today_date_folder() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn parse_schedule_interval_secs(label: &str) -> Option<i64> {
    let lower = label.trim().to_ascii_lowercase();
    if lower.is_empty() || lower == "manual" {
        return None;
    }
    if lower == "hourly" {
        return Some(3600);
    }
    if lower == "daily" {
        return Some(86400);
    }
    if lower == "weekly" {
        return Some(7 * 86400);
    }
    if lower == "monthly" {
        return Some(30 * 86400);
    }
    let nums: Vec<i64> = lower
        .split_whitespace()
        .filter_map(|w| w.parse::<i64>().ok())
        .collect();
    let n = nums.first().copied().unwrap_or(1).max(1);
    if lower.contains("minute") || lower.contains("min") {
        Some(n * 60)
    } else if lower.contains("hour") {
        Some(n * 3600)
    } else if lower.contains("day") {
        Some(n * 86400)
    } else {
        None
    }
}

fn str_to_job_status(s: &str) -> JobStatus {
    serde_json::from_str(&format!("\"{s}\"")).unwrap_or(JobStatus::Idle)
}
