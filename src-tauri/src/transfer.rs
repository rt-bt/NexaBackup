use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub const TRANSFER_TCP_PORT: u16 = 17422;
const CHUNK_SIZE: usize = 4 * 1024 * 1024; // 4 MB buffer for maximum LAN throughput

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferItem {
    pub id: String,
    pub target_ip: String,
    pub target_name: String,
    pub source_paths: Vec<String>,
    pub dest_folder: String,
    pub status: String, // "running" | "paused" | "completed" | "failed"
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub files_total: usize,
    pub files_done: usize,
    pub current_file: String,
    pub speed_mbps: f64,
    pub error: Option<String>,
    pub updated_at: u64,
}

#[derive(Clone)]
pub struct TransferManager {
    pub data_dir: PathBuf,
    pub receive_dir: PathBuf,
    pub transfers: Arc<Mutex<HashMap<String, TransferItem>>>,
    pub pause_flags: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct FileHeader {
    rel_path: String,
    size: u64,
}

impl TransferManager {
    pub fn new(data_dir: PathBuf) -> Self {
        let receive_dir = default_receive_dir(&data_dir);
        let _ = fs::create_dir_all(&receive_dir);

        let transfers = load_transfers(&data_dir);
        Self {
            data_dir,
            receive_dir,
            transfers: Arc::new(Mutex::new(transfers)),
            pause_flags: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn list(&self) -> Vec<TransferItem> {
        let map = self.transfers.lock().unwrap();
        let mut items: Vec<TransferItem> = map.values().cloned().collect();
        items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        items
    }

    pub fn start_transfer(
        &self,
        app: AppHandle,
        target_ip: String,
        target_name: String,
        source_paths: Vec<String>,
        dest_folder: Option<String>,
    ) -> Result<TransferItem, String> {
        if source_paths.is_empty() {
            return Err("Select at least one file or folder to transfer.".into());
        }
        let clean_ip = target_ip.trim().to_string();
        if clean_ip.is_empty() {
            return Err("Target device IP address is required.".into());
        }

        let files = collect_source_files(&source_paths)?;
        if files.is_empty() {
            return Err("No files found in the selected paths.".into());
        }
        let total_bytes: u64 = files.iter().map(|(_, _, sz)| *sz).sum();
        let files_total = files.len();

        let id = format!(
            "tr-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(1)
        );
        let folder = dest_folder
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Transfer_{id}"));

        let item = TransferItem {
            id: id.clone(),
            target_ip: clean_ip,
            target_name,
            source_paths,
            dest_folder: folder,
            status: "running".into(),
            total_bytes,
            transferred_bytes: 0,
            files_total,
            files_done: 0,
            current_file: files.first().map(|(_, r, _)| r.clone()).unwrap_or_default(),
            speed_mbps: 0.0,
            error: None,
            updated_at: now_secs(),
        };

        {
            let mut map = self.transfers.lock().unwrap();
            map.insert(id.clone(), item.clone());
            save_transfers(&self.data_dir, &map);
        }

        let pause_flag = Arc::new(AtomicBool::new(false));
        self.pause_flags
            .lock()
            .unwrap()
            .insert(id.clone(), pause_flag.clone());

        let mgr = self.clone();
        std::thread::spawn(move || {
            run_sender(mgr, app, id, files, pause_flag);
        });

        Ok(item)
    }

    pub fn pause_transfer(&self, app: &AppHandle, transfer_id: &str) -> Result<TransferItem, String> {
        if let Some(flag) = self.pause_flags.lock().unwrap().get(transfer_id) {
            flag.store(true, Ordering::Relaxed);
        }
        let mut map = self.transfers.lock().unwrap();
        let item = map
            .get_mut(transfer_id)
            .ok_or_else(|| "Transfer not found".to_string())?;
        if item.status == "running" {
            item.status = "paused".into();
            item.speed_mbps = 0.0;
            item.updated_at = now_secs();
        }
        let out = item.clone();
        save_transfers(&self.data_dir, &map);
        let _ = app.emit("transfer-updated", &out);
        Ok(out)
    }

    pub fn resume_transfer(&self, app: AppHandle, transfer_id: &str) -> Result<TransferItem, String> {
        let (source_paths, out) = {
            let mut map = self.transfers.lock().unwrap();
            let item = map
                .get_mut(transfer_id)
                .ok_or_else(|| "Transfer not found".to_string())?;
            if item.status == "running" {
                return Ok(item.clone());
            }
            item.status = "running".into();
            item.error = None;
            item.speed_mbps = 0.0;
            item.updated_at = now_secs();
            let cloned = item.clone();
            let paths = item.source_paths.clone();
            save_transfers(&self.data_dir, &map);
            (paths, cloned)
        };

        let files = collect_source_files(&source_paths)?;
        let pause_flag = Arc::new(AtomicBool::new(false));
        self.pause_flags
            .lock()
            .unwrap()
            .insert(transfer_id.to_string(), pause_flag.clone());

        let mgr = self.clone();
        let tid = transfer_id.to_string();
        std::thread::spawn(move || {
            run_sender(mgr, app, tid, files, pause_flag);
        });

        Ok(out)
    }

    pub fn delete_transfer(&self, transfer_id: &str) -> Result<(), String> {
        if let Some(flag) = self.pause_flags.lock().unwrap().get(transfer_id) {
            flag.store(true, Ordering::Relaxed);
        }
        let mut map = self.transfers.lock().unwrap();
        map.remove(transfer_id);
        save_transfers(&self.data_dir, &map);
        Ok(())
    }
}

/// Starts the high-speed raw TCP receiver server on port 17422.
pub fn start_transfer_server(mgr: TransferManager) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(format!("0.0.0.0:{TRANSFER_TCP_PORT}")) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let m = mgr.clone();
            std::thread::spawn(move || {
                handle_incoming_transfer(stream, &m);
            });
        }
    });
}

fn handle_incoming_transfer(stream: TcpStream, mgr: &TransferManager) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let Ok(write_clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::with_capacity(CHUNK_SIZE, stream);
    let mut writer = write_clone;

    // 1. Handshake: HELLO <dest_folder>\n
    let mut hello = String::new();
    if reader.read_line(&mut hello).is_err() {
        return;
    }
    let folder_raw = hello.trim().strip_prefix("HELLO ").unwrap_or("Received");
    let safe_folder = sanitize_rel_path(folder_raw);
    let base_dir = if safe_folder.as_os_str().is_empty() {
        mgr.receive_dir.join("Received")
    } else {
        mgr.receive_dir.join(safe_folder)
    };
    if fs::create_dir_all(&base_dir).is_err() {
        return;
    }
    let _ = writer.write_all(b"READY\n");
    let _ = writer.flush();

    // 2. File loop
    let mut buf = vec![0u8; CHUNK_SIZE];
    loop {
        let mut line = String::new();
        let Ok(n) = reader.read_line(&mut line) else {
            break;
        };
        if n == 0 || line.trim() == "DONE" {
            break;
        }
        let Ok(hdr) = serde_json::from_str::<FileHeader>(line.trim()) else {
            break;
        };

        let rel = sanitize_rel_path(&hdr.rel_path);
        if rel.as_os_str().is_empty() {
            let _ = writer.write_all(format!("OFFSET {}\n", hdr.size).as_bytes());
            let _ = writer.flush();
            continue;
        }

        let final_path = base_dir.join(&rel);
        if let Some(parent) = final_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        // Check if already completely received
        if let Ok(meta) = fs::metadata(&final_path) {
            if meta.len() == hdr.size {
                let _ = writer.write_all(format!("OFFSET {}\n", hdr.size).as_bytes());
                let _ = writer.flush();
                continue;
            }
        }

        let part_path = PathBuf::from(format!("{}.part", final_path.display()));
        let existing_offset = fs::metadata(&part_path)
            .map(|m| m.len().min(hdr.size))
            .unwrap_or(0);

        if writer
            .write_all(format!("OFFSET {existing_offset}\n").as_bytes())
            .is_err()
        {
            break;
        }
        let _ = writer.flush();

        let Ok(file) = OpenOptions::new().create(true).append(true).open(&part_path) else {
            break;
        };
        let mut file_writer = BufWriter::with_capacity(CHUNK_SIZE, file);
        let mut remaining = hdr.size.saturating_sub(existing_offset);

        while remaining > 0 {
            let to_read = remaining.min(buf.len() as u64) as usize;
            match reader.read(&mut buf[..to_read]) {
                Ok(0) | Err(_) => return,
                Ok(read_n) => {
                    if file_writer.write_all(&buf[..read_n]).is_err() {
                        return;
                    }
                    remaining -= read_n as u64;
                }
            }
        }

        if file_writer.flush().is_err() {
            return;
        }
        drop(file_writer);

        if fs::rename(&part_path, &final_path).is_err() {
            // If destination already exists from an earlier partial run, remove and rename
            let _ = fs::remove_file(&final_path);
            if fs::rename(&part_path, &final_path).is_err() {
                return;
            }
        }
        let _ = writer.write_all(b"OK\n");
        let _ = writer.flush();
    }
}

fn run_sender(
    mgr: TransferManager,
    app: AppHandle,
    transfer_id: String,
    files: Vec<(PathBuf, String, u64)>,
    pause_flag: Arc<AtomicBool>,
) {
    let (target_ip, dest_folder) = {
        let map = mgr.transfers.lock().unwrap();
        let Some(item) = map.get(&transfer_id) else {
            return;
        };
        (item.target_ip.clone(), item.dest_folder.clone())
    };

    let res = stream_files_to_peer(
        &mgr,
        &app,
        &transfer_id,
        &target_ip,
        &dest_folder,
        &files,
        &pause_flag,
    );

    let mut map = mgr.transfers.lock().unwrap();
    if let Some(item) = map.get_mut(&transfer_id) {
        match res {
            Ok(paused) => {
                if paused {
                    item.status = "paused".into();
                } else {
                    item.status = "completed".into();
                    item.transferred_bytes = item.total_bytes;
                    item.files_done = item.files_total;
                    item.current_file = "Completed".into();
                }
                item.speed_mbps = 0.0;
                item.error = None;
            }
            Err(e) => {
                if pause_flag.load(Ordering::Relaxed) {
                    item.status = "paused".into();
                    item.error = None;
                } else {
                    item.status = "failed".into();
                    item.error = Some(e);
                }
                item.speed_mbps = 0.0;
            }
        }
        item.updated_at = now_secs();
        let cloned = item.clone();
        save_transfers(&mgr.data_dir, &map);
        let _ = app.emit("transfer-updated", &cloned);
    }
}

fn stream_files_to_peer(
    mgr: &TransferManager,
    app: &AppHandle,
    transfer_id: &str,
    target_ip: &str,
    dest_folder: &str,
    files: &[(PathBuf, String, u64)],
    pause_flag: &AtomicBool,
) -> Result<bool, String> {
    let ip_addr: IpAddr = target_ip
        .parse()
        .map_err(|_| format!("Invalid IP address: {target_ip}"))?;
    let addr = SocketAddr::new(ip_addr, TRANSFER_TCP_PORT);
    let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
        .map_err(|e| format!("Could not connect to {target_ip}:{TRANSFER_TCP_PORT} ({e})"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let read_clone = stream.try_clone().map_err(|e| e.to_string())?;
    let mut writer = BufWriter::with_capacity(CHUNK_SIZE, stream);
    let mut reader = BufReader::new(read_clone);

    // 1. Handshake
    writer
        .write_all(format!("HELLO {dest_folder}\n").as_bytes())
        .map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;

    let mut ready = String::new();
    reader.read_line(&mut ready).map_err(|e| e.to_string())?;
    if !ready.trim().starts_with("READY") {
        return Err("Remote device rejected transfer handshake.".into());
    }

    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut cumulative_bytes: u64 = 0;
    let started = Instant::now();
    let mut session_sent: u64 = 0;
    let mut last_emit = Instant::now();

    for (idx, (abs_path, rel_path, size)) in files.iter().enumerate() {
        if pause_flag.load(Ordering::Relaxed) {
            let _ = writer.write_all(b"DONE\n");
            let _ = writer.flush();
            return Ok(true);
        }

        let hdr = serde_json::to_string(&FileHeader {
            rel_path: rel_path.clone(),
            size: *size,
        })
        .map_err(|e| e.to_string())?;
        writer
            .write_all(format!("{hdr}\n").as_bytes())
            .map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;

        let mut offset_line = String::new();
        reader
            .read_line(&mut offset_line)
            .map_err(|e| format!("Connection lost: {e}"))?;
        let offset: u64 = offset_line
            .trim()
            .strip_prefix("OFFSET ")
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "Invalid offset response from receiver".to_string())?;

        cumulative_bytes += offset;

        if offset >= *size {
            // File already transferred completely in an earlier run
            update_progress(mgr, app, transfer_id, cumulative_bytes, idx + 1, rel_path, 0.0);
            continue;
        }

        let mut file = File::open(abs_path)
            .map_err(|e| format!("Cannot read {}: {e}", abs_path.display()))?;
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;

        let mut remaining = size.saturating_sub(offset);
        while remaining > 0 {
            if pause_flag.load(Ordering::Relaxed) {
                let _ = writer.flush();
                return Ok(true);
            }
            let to_read = remaining.min(buf.len() as u64) as usize;
            let n = file.read(&mut buf[..to_read]).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| format!("Transfer interrupted: {e}"))?;
            remaining -= n as u64;
            cumulative_bytes += n as u64;
            session_sent += n as u64;

            if last_emit.elapsed() >= Duration::from_millis(200) {
                let secs = started.elapsed().as_secs_f64().max(0.05);
                let mbps = (session_sent as f64 / (1024.0 * 1024.0)) / secs;
                update_progress(mgr, app, transfer_id, cumulative_bytes, idx, rel_path, mbps);
                last_emit = Instant::now();
            }
        }
        writer.flush().map_err(|e| e.to_string())?;

        let mut ack = String::new();
        reader
            .read_line(&mut ack)
            .map_err(|e| format!("Connection lost before file commit: {e}"))?;

        let secs = started.elapsed().as_secs_f64().max(0.05);
        let mbps = (session_sent as f64 / (1024.0 * 1024.0)) / secs;
        update_progress(mgr, app, transfer_id, cumulative_bytes, idx + 1, rel_path, mbps);
    }

    let _ = writer.write_all(b"DONE\n");
    let _ = writer.flush();
    Ok(false)
}

fn update_progress(
    mgr: &TransferManager,
    app: &AppHandle,
    transfer_id: &str,
    transferred_bytes: u64,
    files_done: usize,
    current_file: &str,
    speed_mbps: f64,
) {
    let mut map = mgr.transfers.lock().unwrap();
    if let Some(item) = map.get_mut(transfer_id) {
        item.transferred_bytes = transferred_bytes.min(item.total_bytes);
        item.files_done = files_done.min(item.files_total);
        item.current_file = current_file.to_string();
        item.speed_mbps = (speed_mbps * 10.0).round() / 10.0;
        item.updated_at = now_secs();
        let _ = app.emit("transfer-updated", item.clone());
    }
}

fn collect_source_files(source_paths: &[String]) -> Result<Vec<(PathBuf, String, u64)>, String> {
    let mut out = Vec::new();
    for raw in source_paths {
        let path = PathBuf::from(raw);
        if !path.exists() {
            return Err(format!("Path does not exist: {raw}"));
        }
        let base_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Root".to_string());
        if path.is_file() {
            let sz = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            out.push((path, base_name, sz));
        } else if path.is_dir() {
            walk_dir(&path, &PathBuf::from(&base_name), &mut out);
        }
    }
    Ok(out)
}

fn walk_dir(dir: &Path, rel_prefix: &Path, out: &mut Vec<(PathBuf, String, u64)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let rel = rel_prefix.join(name);
        if path.is_file() {
            let sz = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            out.push((path, rel_str, sz));
        } else if path.is_dir() {
            walk_dir(&path, &rel, out);
        }
    }
}

fn sanitize_rel_path(raw: &str) -> PathBuf {
    let mut clean = PathBuf::new();
    for comp in Path::new(&raw.replace('\\', "/")).components() {
        if let Component::Normal(part) = comp {
            clean.push(part);
        }
    }
    clean
}

fn default_receive_dir(data_dir: &Path) -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads").join("NexaBackup_Received");
    }
    data_dir.join("received")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_transfers(data_dir: &Path) -> HashMap<String, TransferItem> {
    let file = data_dir.join("transfers.json");
    let Ok(text) = fs::read_to_string(file) else {
        return HashMap::new();
    };
    let mut map: HashMap<String, TransferItem> = serde_json::from_str(&text).unwrap_or_default();
    for item in map.values_mut() {
        if item.status == "running" {
            // Any transfer that was running when the app closed is resumable!
            item.status = "paused".into();
            item.speed_mbps = 0.0;
        }
    }
    map
}

fn save_transfers(data_dir: &Path, map: &HashMap<String, TransferItem>) {
    let file = data_dir.join("transfers.json");
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let _ = fs::write(file, json);
    }
}
