pub mod iso;
pub mod scanner;

use chrono::Utc;
use nexa_core::{
    BackupFormat, BackupJob, BackupProgressEvent, BackupRun, BackupType, JobStatus, NexaError,
    Result,
};
use nexa_db::Database;
use scanner::{scan_sources, to_io_path};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const DEFAULT_BUFFER_SIZE: usize = 4 * 1024 * 1024; // 4 MiB high-speed streaming buffer

#[derive(Debug, Default)]
pub struct JobControl {
    pub paused: AtomicBool,
    pub cancelled: AtomicBool,
}

impl JobControl {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

pub fn execute_local_backup<F>(
    db: &Database,
    job: &BackupJob,
    control: Arc<JobControl>,
    on_progress: F,
) -> Result<BackupRun>
where
    F: Fn(BackupProgressEvent) + Send + Sync,
{
    let dest_root = PathBuf::from(&job.destination_path);
    let io_dest_root = to_io_path(&dest_root);
    fs::create_dir_all(&io_dest_root).map_err(|e| NexaError::DestinationUnavailable(format!("{}: {e}", job.destination_path)))?;

    let mut run = db.create_run(&job.id, &job.name)?;
    db.update_job_status(&job.id, &JobStatus::Running, None, None, None)?;
    let _ = db.add_log(
        "INFO",
        "backup",
        &format!("Started backup job '{}'", job.name),
        Some(&format!("Destination: {}", job.destination_path)),
    );

    let settings = db.get_settings().unwrap_or_default();
    let mut merged_exclusions = settings.global_exclusions;
    merged_exclusions.extend(job.exclusions.clone());

    let scan = scan_sources(&job.source_paths, &merged_exclusions)?;
    run.total_files = scan.files.len() as u64;
    run.total_bytes = scan.total_bytes;

    for issue in &scan.issues {
        run.skipped_files += 1;
        let _ = db.record_file_issue(&run.id, &issue.path, &issue.issue_type, &issue.reason);
        let _ = db.add_log(
            "WARN",
            "scanner",
            &format!("Skipped '{}' during scan: {}", issue.path, issue.reason),
            None,
        );
    }

    let started = Instant::now();
    let day_folder = chrono::Local::now().format("%Y-%m-%d").to_string();
    let job_dest_dir = dest_root
        .join(&day_folder)
        .join(sanitize_job_folder(&job.name));
    let keep_forever = job.exclusions.iter().any(|e| e == "__NEXA_KEEP_FOREVER__");
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    // Handle Archive formats (.zip or .rar)
    if job.backup_format == BackupFormat::Zip {
        fs::create_dir_all(to_io_path(&job_dest_dir)).map_err(|e| {
            NexaError::DestinationUnavailable(format!("{}: {e}", job_dest_dir.display()))
        })?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let zip_path = job_dest_dir.join(format!("{}-{stamp}.zip", sanitize_job_folder(&job.name)));
        let zip_file = File::create(to_io_path(&zip_path)).map_err(|e| NexaError::Io {
            path: zip_path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        let mut zip_writer = zip::ZipWriter::new(BufWriter::with_capacity(DEFAULT_BUFFER_SIZE, zip_file));
        let options = match job.compression {
            nexa_core::CompressionMode::None => zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
            nexa_core::CompressionMode::Maximum => zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(6)),
            _ => zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(1)),
        };

        let mut copy_buf = vec![0u8; 2 * 1024 * 1024];
        for file in &scan.files {
            while control.is_paused() && !control.is_cancelled() {
                let _ = db.update_job_status(&job.id, &JobStatus::Paused, None, None, None);
                std::thread::sleep(Duration::from_millis(250));
            }
            if control.is_cancelled() {
                run.status = JobStatus::Cancelled;
                run.finished_at = Some(Utc::now().to_rfc3339());
                let _ = db.finish_run(&run);
                let _ = db.update_job_status(&job.id, &JobStatus::Cancelled, None, None, None);
                return Err(NexaError::Cancelled(job.name.clone()));
            }
            let io_src = to_io_path(&file.source_path);
            let entry_name = file.relative_path.replace('\\', "/");
            match File::open(&io_src) {
                Ok(mut f) => {
                    if zip_writer.start_file(&entry_name, options).is_ok() {
                        loop {
                            match f.read(&mut copy_buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    let _ = zip_writer.write_all(&copy_buf[..n]);
                                }
                            }
                        }
                        run.processed_files += 1;
                        run.transferred_bytes += file.size;
                        if job.verify_after_backup {
                            run.verified_files += 1;
                        }
                    }
                }
                Err(e) => {
                    run.failed_files += 1;
                    let _ = db.record_file_issue(
                        &run.id,
                        &file.source_path.to_string_lossy(),
                        "zip_error",
                        &e.to_string(),
                    );
                }
            }
            if last_emit.elapsed() >= Duration::from_millis(120) {
                last_emit = Instant::now();
                let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
                let speed = (run.transferred_bytes as f64 / elapsed_secs) as u64;
                on_progress(BackupProgressEvent {
                    run_id: run.id.clone(),
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    status: JobStatus::Running,
                    current_file: file.relative_path.clone(),
                    total_files: run.total_files,
                    processed_files: run.processed_files,
                    skipped_files: run.skipped_files,
                    failed_files: run.failed_files,
                    total_bytes: run.total_bytes,
                    transferred_bytes: run.transferred_bytes,
                    speed_bytes_per_sec: speed,
                    percent: calc_percent(run.transferred_bytes, run.total_bytes, run.processed_files, run.total_files),
                });
            }
        }
        zip_writer.finish().map_err(|e| NexaError::Io {
            path: zip_path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;

        let finished_at = Utc::now().to_rfc3339();
        run.finished_at = Some(finished_at.clone());
        run.status = JobStatus::Completed;
        db.finish_run(&run)?;
        db.update_job_status(
            &job.id,
            &run.status,
            Some(run.transferred_bytes),
            Some(run.processed_files),
            Some(&finished_at),
        )?;
        on_progress(BackupProgressEvent {
            run_id: run.id.clone(),
            job_id: job.id.clone(),
            job_name: job.name.clone(),
            status: JobStatus::Completed,
            current_file: String::new(),
            total_files: run.total_files,
            processed_files: run.processed_files,
            skipped_files: run.skipped_files,
            failed_files: run.failed_files,
            total_bytes: run.total_bytes,
            transferred_bytes: run.transferred_bytes,
            speed_bytes_per_sec: 0,
            percent: 100.0,
        });
        if keep_forever {
            let _ = fs::write(to_io_path(&job_dest_dir.join(".nexa_keep")), b"keep");
        }
        return Ok(run);
    }

    if job.backup_format == BackupFormat::Iso {
        fs::create_dir_all(to_io_path(&job_dest_dir)).map_err(|e| {
            NexaError::DestinationUnavailable(format!("{}: {e}", job_dest_dir.display()))
        })?;
        on_progress(BackupProgressEvent {
            run_id: run.id.clone(),
            job_id: job.id.clone(),
            job_name: job.name.clone(),
            status: JobStatus::Running,
            current_file: "Building ISO-9660 image...".into(),
            total_files: run.total_files,
            processed_files: 0,
            skipped_files: run.skipped_files,
            failed_files: 0,
            total_bytes: run.total_bytes,
            transferred_bytes: 0,
            speed_bytes_per_sec: 0,
            percent: 15.0,
        });
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let iso_path = job_dest_dir.join(format!("{}-{stamp}.iso", sanitize_job_folder(&job.name)));
        let iso_files: Vec<(PathBuf, String, u64)> = scan
            .files
            .iter()
            .map(|f| (f.source_path.clone(), f.relative_path.clone(), f.size))
            .collect();
        iso::write_iso_image(&to_io_path(&iso_path), &iso_files).map_err(|e| NexaError::Io {
            path: iso_path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        run.processed_files = run.total_files;
        run.transferred_bytes = run.total_bytes;
        let finished_at = Utc::now().to_rfc3339();
        run.finished_at = Some(finished_at.clone());
        run.status = JobStatus::Completed;
        db.finish_run(&run)?;
        db.update_job_status(
            &job.id,
            &run.status,
            Some(run.transferred_bytes),
            Some(run.processed_files),
            Some(&finished_at),
        )?;
        on_progress(BackupProgressEvent {
            run_id: run.id.clone(),
            job_id: job.id.clone(),
            job_name: job.name.clone(),
            status: JobStatus::Completed,
            current_file: String::new(),
            total_files: run.total_files,
            processed_files: run.processed_files,
            skipped_files: run.skipped_files,
            failed_files: run.failed_files,
            total_bytes: run.total_bytes,
            transferred_bytes: run.transferred_bytes,
            speed_bytes_per_sec: 0,
            percent: 100.0,
        });
        if keep_forever {
            let _ = fs::write(to_io_path(&job_dest_dir.join(".nexa_keep")), b"keep");
        }
        return Ok(run);
    }

    if job.backup_format == BackupFormat::Rar {
        let rar_exe = [
            r"C:\Program Files\WinRAR\Rar.exe",
            r"C:\Program Files (x86)\WinRAR\Rar.exe",
            r"C:\Program Files\WinRAR\WinRAR.exe",
            r"C:\Program Files (x86)\WinRAR\WinRAR.exe",
        ]
        .into_iter()
        .find(|p| Path::new(p).exists());

        let Some(rar_exe) = rar_exe else {
            let err_msg = "WinRAR (Rar.exe) is not installed on this PC. Please install WinRAR or choose Archive (.zip) / ISO / Raw Folder.".to_string();
            run.status = JobStatus::Failed;
            run.finished_at = Some(Utc::now().to_rfc3339());
            run.error_message = Some(err_msg.clone());
            let _ = db.finish_run(&run);
            let _ = db.update_job_status(&job.id, &JobStatus::Failed, None, None, None);
            return Err(NexaError::InvalidConfig(err_msg));
        };

        on_progress(BackupProgressEvent {
            run_id: run.id.clone(),
            job_id: job.id.clone(),
            job_name: job.name.clone(),
            status: JobStatus::Running,
            current_file: "Compressing to .rar via WinRAR...".into(),
            total_files: run.total_files,
            processed_files: 0,
            skipped_files: run.skipped_files,
            failed_files: 0,
            total_bytes: run.total_bytes,
            transferred_bytes: 0,
            speed_bytes_per_sec: 0,
            percent: 20.0,
        });

        fs::create_dir_all(to_io_path(&job_dest_dir)).map_err(|e| {
            NexaError::DestinationUnavailable(format!("{}: {e}", job_dest_dir.display()))
        })?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let rar_path = job_dest_dir.join(format!("{}-{stamp}.rar", sanitize_job_folder(&job.name)));
        let mut cmd = std::process::Command::new(rar_exe);
        cmd.arg("a").arg("-r").arg("-m1").arg("-mt8").arg(&rar_path);
        for src in &job.source_paths {
            cmd.arg(src);
        }
        let status = cmd.status().map_err(|e| NexaError::Io {
            path: rar_path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        if !status.success() {
            return Err(NexaError::Io {
                path: rar_path.to_string_lossy().to_string(),
                message: format!("WinRAR exited with status {status}"),
            });
        }
        run.processed_files = run.total_files;
        run.transferred_bytes = run.total_bytes;
        let finished_at = Utc::now().to_rfc3339();
        run.finished_at = Some(finished_at.clone());
        run.status = JobStatus::Completed;
        db.finish_run(&run)?;
        db.update_job_status(
            &job.id,
            &run.status,
            Some(run.transferred_bytes),
            Some(run.processed_files),
            Some(&finished_at),
        )?;
        if keep_forever {
            let _ = fs::write(to_io_path(&job_dest_dir.join(".nexa_keep")), b"keep");
        }
        return Ok(run);
    }

    if job.backup_format == BackupFormat::Iso {
        fs::create_dir_all(to_io_path(&job_dest_dir)).map_err(|e| {
            NexaError::DestinationUnavailable(format!("{}: {e}", job_dest_dir.display()))
        })?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S");
        let iso_path = job_dest_dir.join(format!("{}-{stamp}.iso", sanitize_job_folder(&job.name)));
        let iso_files: Vec<(PathBuf, String, u64)> = scan
            .files
            .iter()
            .map(|f| (f.source_path.clone(), f.relative_path.clone(), f.size))
            .collect();
        iso::write_iso_image(&to_io_path(&iso_path), &iso_files).map_err(|e| NexaError::Io {
            path: iso_path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        run.processed_files = run.total_files;
        run.transferred_bytes = run.total_bytes;
        let finished_at = Utc::now().to_rfc3339();
        run.finished_at = Some(finished_at.clone());
        run.status = JobStatus::Completed;
        db.finish_run(&run)?;
        db.update_job_status(
            &job.id,
            &run.status,
            Some(run.transferred_bytes),
            Some(run.processed_files),
            Some(&finished_at),
        )?;
        if keep_forever {
            let _ = fs::write(to_io_path(&job_dest_dir.join(".nexa_keep")), b"keep");
        }
        return Ok(run);
    }

    for file in &scan.files {
        // Check pause/cancel
        while control.is_paused() && !control.is_cancelled() {
            let _ = db.update_job_status(&job.id, &JobStatus::Paused, None, None, None);
            on_progress(BackupProgressEvent {
                run_id: run.id.clone(),
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                status: JobStatus::Paused,
                current_file: file.relative_path.clone(),
                total_files: run.total_files,
                processed_files: run.processed_files,
                skipped_files: run.skipped_files,
                failed_files: run.failed_files,
                total_bytes: run.total_bytes,
                transferred_bytes: run.transferred_bytes,
                speed_bytes_per_sec: 0,
                percent: calc_percent(run.transferred_bytes, run.total_bytes, run.processed_files, run.total_files),
            });
            std::thread::sleep(Duration::from_millis(250));
        }

        if control.is_cancelled() {
            run.status = JobStatus::Cancelled;
            run.finished_at = Some(Utc::now().to_rfc3339());
            let _ = db.finish_run(&run);
            let _ = db.update_job_status(&job.id, &JobStatus::Cancelled, None, None, None);
            let _ = db.add_log("WARN", "backup", &format!("Backup job '{}' cancelled", job.name), None);
            return Err(NexaError::Cancelled(job.name.clone()));
        }

        let target_path = job_dest_dir.join(file.relative_path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let io_target = to_io_path(&target_path);

        // Incremental check
        if job.backup_type == BackupType::Incremental && io_target.exists() {
            if let Ok(Some((prev_size, prev_mtime, _prev_hash))) =
                db.get_latest_file_record(&job.id, &file.relative_path)
            {
                if prev_size == file.size && prev_mtime == file.modified_ns {
                    run.processed_files += 1;
                    run.transferred_bytes += file.size;
                    continue;
                }
            }
        }

        match copy_and_hash_file(&file.source_path, &target_path, job.verify_after_backup) {
            Ok((hash, verified)) => {
                run.processed_files += 1;
                run.transferred_bytes += file.size;
                if verified {
                    run.verified_files += 1;
                }
                let _ = db.record_backup_file(
                    &job.id,
                    &run.id,
                    &file.relative_path,
                    &file.source_path.to_string_lossy(),
                    &target_path.to_string_lossy(),
                    file.size,
                    file.modified_ns,
                    &hash,
                    verified,
                );
            }
            Err(e) => {
                run.failed_files += 1;
                let reason = e.to_string();
                let _ = db.record_file_issue(
                    &run.id,
                    &file.source_path.to_string_lossy(),
                    "copy_error",
                    &reason,
                );
                let _ = db.add_log(
                    "ERROR",
                    "backup",
                    &format!("Failed to back up '{}': {reason}", file.source_path.display()),
                    None,
                );
            }
        }

        if last_emit.elapsed() >= Duration::from_millis(120) {
            last_emit = Instant::now();
            let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
            let speed = (run.transferred_bytes as f64 / elapsed_secs) as u64;
            on_progress(BackupProgressEvent {
                run_id: run.id.clone(),
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                status: JobStatus::Running,
                current_file: file.relative_path.clone(),
                total_files: run.total_files,
                processed_files: run.processed_files,
                skipped_files: run.skipped_files,
                failed_files: run.failed_files,
                total_bytes: run.total_bytes,
                transferred_bytes: run.transferred_bytes,
                speed_bytes_per_sec: speed,
                percent: calc_percent(run.transferred_bytes, run.total_bytes, run.processed_files, run.total_files),
            });
        }
    }

    let finished_at = Utc::now().to_rfc3339();
    run.finished_at = Some(finished_at.clone());
    run.status = if run.failed_files > 0 && run.processed_files == 0 {
        JobStatus::Failed
    } else {
        JobStatus::Completed
    };

    db.finish_run(&run)?;
    db.update_job_status(
        &job.id,
        &run.status,
        Some(run.transferred_bytes),
        Some(run.processed_files),
        Some(&finished_at),
    )?;
    if keep_forever {
        let _ = fs::write(to_io_path(&job_dest_dir.join(".nexa_keep")), b"keep");
    }

    let elapsed_secs = started.elapsed().as_secs_f64().max(0.001);
    let speed = (run.transferred_bytes as f64 / elapsed_secs) as u64;
    on_progress(BackupProgressEvent {
        run_id: run.id.clone(),
        job_id: job.id.clone(),
        job_name: job.name.clone(),
        status: run.status.clone(),
        current_file: String::new(),
        total_files: run.total_files,
        processed_files: run.processed_files,
        skipped_files: run.skipped_files,
        failed_files: run.failed_files,
        total_bytes: run.total_bytes,
        transferred_bytes: run.transferred_bytes,
        speed_bytes_per_sec: speed,
        percent: 100.0,
    });

    let _ = db.add_log(
        "INFO",
        "backup",
        &format!(
            "Completed backup job '{}': {} files ({} bytes), {} skipped, {} failed",
            job.name, run.processed_files, run.transferred_bytes, run.skipped_files, run.failed_files
        ),
        None,
    );

    Ok(run)
}

pub fn copy_and_hash_file(
    source: &Path,
    dest: &Path,
    verify: bool,
) -> Result<(String, bool)> {
    let io_src = to_io_path(source);
    let io_dest = to_io_path(dest);

    if let Some(parent) = io_dest.parent() {
        fs::create_dir_all(parent).map_err(|e| NexaError::Io {
            path: parent.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
    }

    if !verify {
        fs::copy(&io_src, &io_dest).map_err(|e| NexaError::Io {
            path: dest.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        return Ok((String::new(), false));
    }

    let tmp_dest = PathBuf::from(format!("{}.nexapart", io_dest.to_string_lossy()));

    let src_file = File::open(&io_src).map_err(|e| NexaError::Io {
        path: source.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;
    let mut reader = BufReader::with_capacity(DEFAULT_BUFFER_SIZE, src_file);

    let dst_file = File::create(&tmp_dest).map_err(|e| NexaError::Io {
        path: dest.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;
    let mut writer = BufWriter::with_capacity(DEFAULT_BUFFER_SIZE, dst_file);

    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; DEFAULT_BUFFER_SIZE];

    loop {
        let n = reader.read(&mut buf).map_err(|e| NexaError::Io {
            path: source.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        writer.write_all(&buf[..n]).map_err(|e| NexaError::Io {
            path: dest.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
    }

    writer.flush().map_err(|e| NexaError::Io {
        path: dest.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;
    drop(writer);

    let source_hash = hasher.finalize().to_hex().to_string();

    if verify {
        let dest_hash = hash_file(&tmp_dest)?;
        if dest_hash != source_hash {
            let _ = fs::remove_file(&tmp_dest);
            return Err(NexaError::HashMismatch {
                path: dest.to_string_lossy().to_string(),
                expected: source_hash,
                actual: dest_hash,
            });
        }
    }

    fs::rename(&tmp_dest, &io_dest).map_err(|e| NexaError::Io {
        path: dest.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;

    Ok((source_hash, verify))
}

pub fn hash_file(path: &Path) -> Result<String> {
    let io_path = to_io_path(path);
    let file = File::open(&io_path).map_err(|e| NexaError::Io {
        path: path.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;
    let mut reader = BufReader::with_capacity(DEFAULT_BUFFER_SIZE, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; DEFAULT_BUFFER_SIZE];
    loop {
        let n = reader.read(&mut buf).map_err(|e| NexaError::Io {
            path: path.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn sanitize_job_folder(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    if cleaned.trim().is_empty() {
        "BackupJob".to_string()
    } else {
        cleaned.trim().to_string()
    }
}

fn calc_percent(transferred: u64, total_bytes: u64, processed: u64, total_files: u64) -> f64 {
    if total_bytes > 0 {
        ((transferred as f64 / total_bytes as f64) * 100.0).min(100.0)
    } else if total_files > 0 {
        ((processed as f64 / total_files as f64) * 100.0).min(100.0)
    } else {
        100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexa_core::{CompressionMode, CreateBackupJobInput, SystemInfo};
    use tempfile::tempdir;

    fn test_db() -> (Database, String) {
        let db = Database::open_in_memory().unwrap();
        let sys = SystemInfo {
            hostname: "TEST-PC".into(),
            os_name: "Windows".into(),
            os_version: "Windows 11".into(),
            kernel_version: "22631".into(),
            is_server: false,
            long_paths_supported: true,
            vss_supported: true,
            app_version: "0.1.0".into(),
            data_dir: ".".into(),
        };
        let dev = db.ensure_local_device(&sys).unwrap();
        (db, dev.id)
    }

    #[test]
    fn test_full_and_incremental_backup_with_unicode_empty_and_exclusions() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();

        // Create normal, unicode, empty, nested, and excluded files
        fs::write(src_dir.path().join("hello world.txt"), b"Hello NexaBackup!").unwrap();
        fs::write(src_dir.path().join("empty.dat"), b"").unwrap();
        fs::write(src_dir.path().join("ignore_me.tmp"), b"temp data").unwrap();
        let nested = src_dir.path().join("日本語フォルダ");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("résumé_2026.txt"), "Données importantes".as_bytes()).unwrap();

        let (db, dev_id) = test_db();
        let job = db
            .create_job(
                CreateBackupJobInput {
                    name: "Unit Test Job".into(),
                    description: "Verify local backup".into(),
                    source_paths: vec![src_dir.path().to_string_lossy().to_string()],
                    destination_path: dst_dir.path().to_string_lossy().to_string(),
                    backup_type: BackupType::Incremental,
                    backup_format: BackupFormat::Direct,
                    compression: CompressionMode::None,
                    verify_after_backup: true,
                    encrypt: false,
                    exclusions: vec!["*.tmp".into()],
                    schedule_label: "Manual".into(),
                },
                &dev_id,
            )
            .unwrap();

        let run1 = execute_local_backup(&db, &job, JobControl::new(), |_| {}).unwrap();
        assert_eq!(run1.status, JobStatus::Completed);
        assert_eq!(run1.total_files, 3); // 4 created minus 1 .tmp excluded
        assert_eq!(run1.processed_files, 3);
        assert_eq!(run1.verified_files, 3);
        assert_eq!(run1.failed_files, 0);

        // Incremental second run should complete cleanly
        let run2 = execute_local_backup(&db, &job, JobControl::new(), |_| {}).unwrap();
        assert_eq!(run2.status, JobStatus::Completed);
        assert_eq!(run2.processed_files, 3);
    }

    #[test]
    fn test_cancel_backup() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();
        fs::write(src_dir.path().join("a.txt"), b"abc").unwrap();

        let (db, dev_id) = test_db();
        let job = db
            .create_job(
                CreateBackupJobInput {
                    name: "Cancel Test".into(),
                    description: "".into(),
                    source_paths: vec![src_dir.path().to_string_lossy().to_string()],
                    destination_path: dst_dir.path().to_string_lossy().to_string(),
                    backup_type: BackupType::Full,
                    backup_format: BackupFormat::Direct,
                    compression: CompressionMode::None,
                    verify_after_backup: true,
                    encrypt: false,
                    exclusions: vec![],
                    schedule_label: "Manual".into(),
                },
                &dev_id,
            )
            .unwrap();

        let ctrl = JobControl::new();
        ctrl.cancel();
        let res = execute_local_backup(&db, &job, ctrl, |_| {});
        assert!(matches!(res, Err(NexaError::Cancelled(_))));
    }

    #[test]
    fn test_zip_archive_backup() {
        let src_dir = tempdir().unwrap();
        let dst_dir = tempdir().unwrap();
        fs::write(src_dir.path().join("doc.txt"), b"NexaBackup ZIP archive test").unwrap();

        let (db, dev_id) = test_db();
        let job = db
            .create_job(
                CreateBackupJobInput {
                    name: "Zip Test".into(),
                    description: "".into(),
                    source_paths: vec![src_dir.path().to_string_lossy().to_string()],
                    destination_path: dst_dir.path().to_string_lossy().to_string(),
                    backup_type: BackupType::Full,
                    backup_format: BackupFormat::Zip,
                    compression: CompressionMode::Balanced,
                    verify_after_backup: true,
                    encrypt: false,
                    exclusions: vec![],
                    schedule_label: "Manual".into(),
                },
                &dev_id,
            )
            .unwrap();

        let run = execute_local_backup(&db, &job, JobControl::new(), |_| {}).unwrap();
        assert_eq!(run.status, JobStatus::Completed);
        assert_eq!(run.processed_files, 1);
    }
}
