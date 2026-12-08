use nexa_db::Database;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const RETENTION_DAYS: u64 = 50;

#[derive(Debug, Clone, Serialize)]
pub struct BackupSnapshot {
    pub path: String,
    pub day_folder: String,
    pub job_name: String,
    pub size_bytes: u64,
    pub age_days: u64,
    pub protected: bool,
    pub auto_delete_in_days: i64,
}

pub fn list_backup_snapshots(db: &Database, receive_dir: &Path) -> Vec<BackupSnapshot> {
    let roots = collect_backup_roots(db, receive_dir);
    let now_secs = now_unix_secs();
    let mut out = Vec::new();

    for root in roots {
        let Ok(day_entries) = fs::read_dir(&root) else {
            continue;
        };
        for day_entry in day_entries.flatten() {
            let day_path = day_entry.path();
            if !day_path.is_dir() {
                continue;
            }
            let day_name = day_entry.file_name().to_string_lossy().to_string();
            if !is_date_folder(&day_name) {
                continue;
            }

            let Ok(job_entries) = fs::read_dir(&day_path) else {
                continue;
            };
            for job_entry in job_entries.flatten() {
                let job_path = job_entry.path();
                if !job_path.is_dir() {
                    continue;
                }
                let job_name = job_entry.file_name().to_string_lossy().to_string();
                let protected = job_path.join(".nexa_keep").exists();
                let modified_secs = fs::metadata(&job_path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(now_secs);
                let age_days = now_secs.saturating_sub(modified_secs) / 86400;
                let auto_delete_in_days = if protected {
                    -1
                } else {
                    (RETENTION_DAYS as i64) - (age_days as i64)
                };
                let size_bytes = dir_size(&job_path);

                out.push(BackupSnapshot {
                    path: job_path.to_string_lossy().to_string(),
                    day_folder: day_name.clone(),
                    job_name,
                    size_bytes,
                    age_days,
                    protected,
                    auto_delete_in_days,
                });
            }
        }
    }

    out.sort_by(|a, b| b.day_folder.cmp(&a.day_folder).then(a.job_name.cmp(&b.job_name)));
    out
}

pub fn set_snapshot_protected(path: &str, protected: bool) -> Result<(), String> {
    let dir = PathBuf::from(path);
    if !dir.exists() || !dir.is_dir() {
        return Err("Backup folder not found.".into());
    }
    let marker = dir.join(".nexa_keep");
    if protected {
        fs::write(&marker, b"keep").map_err(|e| e.to_string())?;
    } else if marker.exists() {
        fs::remove_file(&marker).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Deletes day-wise backup folders older than 50 days unless marked protected (`.nexa_keep`).
pub fn cleanup_expired_backups(db: &Database, receive_dir: &Path) -> usize {
    let snapshots = list_backup_snapshots(db, receive_dir);
    let mut deleted = 0;

    for snap in snapshots {
        if snap.protected || snap.age_days < RETENTION_DAYS {
            continue;
        }
        let path = PathBuf::from(&snap.path);
        if fs::remove_dir_all(&path).is_ok() {
            deleted += 1;
            let _ = db.add_log(
                "INFO",
                "retention",
                &format!(
                    "Auto-deleted expired backup '{}' ({}, {} days old)",
                    snap.job_name, snap.day_folder, snap.age_days
                ),
                None,
            );
            if let Some(parent) = path.parent() {
                if fs::read_dir(parent).map(|mut it| it.next().is_none()).unwrap_or(false) {
                    let _ = fs::remove_dir(parent);
                }
            }
        }
    }
    deleted
}

fn collect_backup_roots(db: &Database, receive_dir: &Path) -> Vec<PathBuf> {
    let mut set = HashSet::new();
    set.insert(receive_dir.to_path_buf());
    if let Ok(jobs) = db.list_jobs() {
        for job in jobs {
            if !job.destination_path.starts_with("remote://") && !job.destination_path.is_empty() {
                set.insert(PathBuf::from(&job.destination_path));
            }
        }
    }
    set.into_iter().collect()
}

fn is_date_folder(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn dir_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            total += fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        } else if p.is_dir() {
            total += dir_size(&p);
        }
    }
    total
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
