use globset::{Glob, GlobSet, GlobSetBuilder};
use nexa_core::{NexaError, Result};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub source_path: PathBuf,
    pub relative_path: String,
    pub size: u64,
    pub modified_ns: i64,
}

#[derive(Debug, Clone)]
pub struct ScanIssue {
    pub path: String,
    pub issue_type: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub files: Vec<ScannedFile>,
    pub issues: Vec<ScanIssue>,
    pub total_bytes: u64,
}

pub fn build_exclusion_set(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        let trimmed = pat.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Support both bare filename/extension globs (*.tmp) and path globs (**/node_modules/**)
        let normalized = trimmed.replace('\\', "/");
        if let Ok(g) = Glob::new(&normalized) {
            builder.add(g);
        }
        if !normalized.contains('/') {
            if let Ok(g) = Glob::new(&format!("**/{normalized}")) {
                builder.add(g);
            }
            if let Ok(g) = Glob::new(&format!("**/{normalized}/**")) {
                builder.add(g);
            }
        }
    }
    builder
        .build()
        .map_err(|e| NexaError::InvalidConfig(format!("Invalid exclusion pattern: {e}")))
}

/// Normalizes a Windows path for extended-length (>260 char) I/O when needed.
pub fn to_io_path(path: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let s = path.to_string_lossy();
        if s.starts_with(r"\\?\") || s.starts_with(r"\\.\") {
            return path.to_path_buf();
        }
        if let Some(rest) = s.strip_prefix(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{rest}"));
        }
        if s.len() >= 2 && s.as_bytes()[1] == b':' {
            return PathBuf::from(format!(r"\\?\{s}"));
        }
    }
    path.to_path_buf()
}

pub fn scan_sources(source_paths: &[String], exclusions: &[String]) -> Result<ScanResult> {
    let glob_set = build_exclusion_set(exclusions)?;
    let mut result = ScanResult::default();

    for raw_source in source_paths {
        let src_path = PathBuf::from(raw_source);
        let io_src = to_io_path(&src_path);

        if !io_src.exists() {
            result.issues.push(ScanIssue {
                path: raw_source.clone(),
                issue_type: "source_missing".to_string(),
                reason: "Source path does not exist or is offline".to_string(),
            });
            continue;
        }

        let root_label = src_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| sanitize_drive_label(raw_source));

        if io_src.is_file() {
            match std::fs::metadata(&io_src) {
                Ok(meta) => {
                    let rel = root_label;
                    if !is_excluded(&glob_set, &rel) {
                        let size = meta.len();
                        let modified_ns = modified_to_ns(&meta);
                        result.total_bytes += size;
                        result.files.push(ScannedFile {
                            source_path: src_path,
                            relative_path: rel,
                            size,
                            modified_ns,
                        });
                    }
                }
                Err(e) => {
                    result.issues.push(ScanIssue {
                        path: raw_source.clone(),
                        issue_type: "permission_or_io".to_string(),
                        reason: e.to_string(),
                    });
                }
            }
            continue;
        }

        for entry in WalkDir::new(&io_src).follow_links(false) {
            match entry {
                Ok(dent) => {
                    let p = dent.path();
                    let rel_from_src = match p.strip_prefix(&io_src) {
                        Ok(r) => r,
                        Err(_) => continue,
                    };

                    if rel_from_src.as_os_str().is_empty() {
                        continue;
                    }

                    let rel_str = format!(
                        "{}/{}",
                        root_label,
                        rel_from_src.to_string_lossy().replace('\\', "/")
                    );

                    if is_excluded(&glob_set, &rel_str) {
                        continue;
                    }

                    if dent.file_type().is_file() {
                        match dent.metadata() {
                            Ok(meta) => {
                                let size = meta.len();
                                let modified_ns = modified_to_ns(&meta);
                                result.total_bytes += size;
                                result.files.push(ScannedFile {
                                    source_path: strip_extended_prefix(p),
                                    relative_path: rel_str,
                                    size,
                                    modified_ns,
                                });
                            }
                            Err(e) => {
                                result.issues.push(ScanIssue {
                                    path: strip_extended_prefix(p).to_string_lossy().to_string(),
                                    issue_type: "metadata_error".to_string(),
                                    reason: e.to_string(),
                                });
                            }
                        }
                    }
                }
                Err(err) => {
                    let err_path = err
                        .path()
                        .map(|p| strip_extended_prefix(p).to_string_lossy().to_string())
                        .unwrap_or_else(|| raw_source.clone());
                    result.issues.push(ScanIssue {
                        path: err_path,
                        issue_type: "scan_error".to_string(),
                        reason: err.to_string(),
                    });
                }
            }
        }
    }

    Ok(result)
}

fn is_excluded(glob_set: &GlobSet, rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    if glob_set.is_match(&normalized) {
        return true;
    }
    if let Some(name) = normalized.rsplit('/').next() {
        if glob_set.is_match(name) {
            return true;
        }
    }
    false
}

fn sanitize_drive_label(raw: &str) -> String {
    raw.trim_end_matches(['\\', '/'])
        .replace(':', "")
        .replace(['\\', '/'], "_")
}

fn strip_extended_prefix(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    p.to_path_buf()
}

fn modified_to_ns(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0)
}
