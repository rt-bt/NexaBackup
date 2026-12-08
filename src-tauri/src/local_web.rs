use crate::discovery::{self, DiscoveryContext};
use crate::transfer::TransferManager;
use nexa_core::{BackupProgressEvent, CreateBackupJobInput, DeviceType};
use nexa_db::Database;
use nexa_engine::JobControl;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

pub const LOCAL_WEB_PORT: u16 = 17420;

#[derive(Clone)]
pub struct LocalWebContext {
    pub app: AppHandle,
    pub db: Database,
    pub pairing_code: String,
    pub lan_ip: String,
    pub discovery: DiscoveryContext,
    pub transfer_mgr: TransferManager,
    pub active_controls: Arc<Mutex<HashMap<String, Arc<JobControl>>>>,
    pub active_progress: Arc<Mutex<HashMap<String, BackupProgressEvent>>>,
    pub local_device_id: String,
}

#[derive(Debug, Deserialize)]
struct PairRequest {
    device_id: String,
    device_name: String,
    hostname: String,
    os_version: String,
    device_type: Option<DeviceType>,
    pairing_code: String,
}

#[derive(Debug, Serialize)]
struct PairResponse {
    ok: bool,
    message: String,
    devices: Vec<nexa_core::Device>,
}

#[derive(Debug, Deserialize)]
struct ConnectPeerRequest {
    ip: String,
    port: Option<u16>,
    pairing_code: String,
}

#[derive(Debug, Deserialize)]
struct StartTransferRequest {
    target_ip: String,
    target_name: String,
    source_paths: Vec<String>,
    dest_folder: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TransferIdRequest {
    transfer_id: String,
}

#[derive(Debug, Deserialize)]
struct JobIdRequest {
    job_id: String,
}

#[derive(Debug, Deserialize)]
struct ProtectSnapshotRequest {
    path: String,
    protected: bool,
}

#[derive(Debug, Deserialize)]
struct JobScheduleRequest {
    job_id: String,
    schedule_label: String,
}

pub fn detect_lan_ip() -> String {
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
        if socket.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = socket.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

/// Starts a lightweight local + LAN HTTP server serving the bundled NexaBackup UI
/// and LAN device pairing endpoints on port 17420.
pub fn start_local_web_server(ctx: LocalWebContext) -> Option<String> {
    let bind_addr = format!("0.0.0.0:{LOCAL_WEB_PORT}");
    let listener = TcpListener::bind(&bind_addr).ok()?;
    let url = format!("http://127.0.0.1:{LOCAL_WEB_PORT}");

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let c = ctx.clone();
            std::thread::spawn(move || {
                handle_connection(stream, &c);
            });
        }
    });

    Some(url)
}

fn handle_connection(mut stream: std::net::TcpStream, ctx: &LocalWebContext) {
    let peer_ip = stream.peer_addr().ok().map(|a| a.ip().to_string());
    let mut buf = [0u8; 16384];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }

    let req = String::from_utf8_lossy(&buf[..n]);
    let mut lines = req.lines();
    let first_line = lines.next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_path = parts.next().unwrap_or("/");
    let clean_path = raw_path.split('?').next().unwrap_or("/");

    if method == "OPTIONS" {
        write_response(&mut stream, "204 No Content", "text/plain", b"");
        return;
    }

    // API endpoints for Mobile / LAN Device Sync & Auto-Discovery
    if clean_path == "/api/info" && method == "GET" {
        let beacon = ctx.discovery.local_beacon();
        let body = serde_json::to_vec(&beacon).unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/pairing-info" && method == "GET" {
        let is_localhost = peer_ip
            .as_deref()
            .map(|ip| ip == "127.0.0.1" || ip == "::1")
            .unwrap_or(false);
        if !is_localhost {
            write_response(&mut stream, "403 Forbidden", "application/json", b"{\"error\":\"Localhost only\"}");
            return;
        }
        let body = serde_json::to_vec(&serde_json::json!({
            "lan_ip": ctx.lan_ip,
            "port": LOCAL_WEB_PORT,
            "pairing_code": ctx.pairing_code,
        }))
        .unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/connect-peer" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<ConnectPeerRequest>(body_str.trim()) {
            Ok(payload) => {
                let port = payload.port.unwrap_or(LOCAL_WEB_PORT);
                match discovery::connect_to_peer(&ctx.discovery, &payload.ip, port, &payload.pairing_code) {
                    Ok(devices) => {
                        let resp = PairResponse {
                            ok: true,
                            message: "Connected locally!".into(),
                            devices,
                        };
                        let body = serde_json::to_vec(&resp).unwrap_or_default();
                        write_response(&mut stream, "200 OK", "application/json", &body);
                    }
                    Err(e) => {
                        let resp = PairResponse {
                            ok: false,
                            message: e,
                            devices: vec![],
                        };
                        let body = serde_json::to_vec(&resp).unwrap_or_default();
                        write_response(&mut stream, "400 Bad Request", "application/json", &body);
                    }
                }
            }
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "ok": false, "message": format!("Invalid request: {e}") })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/scan" && method == "POST" {
        let _ = discovery::scan_lan_peers(&ctx.discovery);
        let devices = ctx.db.list_devices().unwrap_or_default();
        let body = serde_json::to_vec(&devices).unwrap_or_else(|_| b"[]".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/receive-dir" && method == "GET" {
        let dir = ctx.transfer_mgr.receive_dir.to_string_lossy().to_string();
        let body = serde_json::to_vec(&serde_json::json!({ "receive_dir": dir })).unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/transfers" && method == "GET" {
        let items = ctx.transfer_mgr.list();
        let body = serde_json::to_vec(&items).unwrap_or_else(|_| b"[]".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/transfers/start" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<StartTransferRequest>(body_str.trim()) {
            Ok(p) => match ctx.transfer_mgr.start_transfer(
                ctx.app.clone(),
                p.target_ip,
                p.target_name,
                p.source_paths,
                p.dest_folder,
            ) {
                Ok(item) => {
                    let body = serde_json::to_vec(&item).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &body);
                }
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": format!("Invalid request: {e}") })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/transfers/pause" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<TransferIdRequest>(body_str.trim()) {
            Ok(p) => match ctx.transfer_mgr.pause_transfer(&ctx.app, &p.transfer_id) {
                Ok(item) => {
                    let body = serde_json::to_vec(&item).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &body);
                }
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                    write_response(&mut stream, "404 Not Found", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/transfers/resume" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<TransferIdRequest>(body_str.trim()) {
            Ok(p) => match ctx.transfer_mgr.resume_transfer(ctx.app.clone(), &p.transfer_id) {
                Ok(item) => {
                    let body = serde_json::to_vec(&item).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &body);
                }
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/transfers/delete" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if let Ok(p) = serde_json::from_str::<TransferIdRequest>(body_str.trim()) {
            let _ = ctx.transfer_mgr.delete_transfer(&p.transfer_id);
        }
        write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if clean_path == "/api/jobs" && method == "GET" {
        let jobs = ctx.db.list_jobs().unwrap_or_default();
        let body = serde_json::to_vec(&jobs).unwrap_or_else(|_| b"[]".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/jobs/create" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<CreateBackupJobInput>(body_str.trim()) {
            Ok(input) => match ctx.db.create_job(input, &ctx.local_device_id) {
                Ok(job) => {
                    let body = serde_json::to_vec(&job).unwrap_or_default();
                    write_response(&mut stream, "200 OK", "application/json", &body);
                }
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": format!("Invalid job input: {e}") })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/progress" && method == "GET" {
        let map = ctx
            .active_progress
            .lock()
            .map(|m| m.clone())
            .unwrap_or_default();
        let body = serde_json::to_vec(&map).unwrap_or_else(|_| b"{}".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/jobs/schedule" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<JobScheduleRequest>(body_str.trim()) {
            Ok(p) => match ctx.db.update_job_schedule(&p.job_id, &p.schedule_label) {
                Ok(()) => write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}"),
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/jobs/pause" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if let Ok(p) = serde_json::from_str::<JobIdRequest>(body_str.trim()) {
            if let Ok(map) = ctx.active_controls.lock() {
                if let Some(ctrl) = map.get(&p.job_id) {
                    ctrl.pause();
                }
            }
        }
        write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if clean_path == "/api/jobs/resume" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if let Ok(p) = serde_json::from_str::<JobIdRequest>(body_str.trim()) {
            if let Ok(map) = ctx.active_controls.lock() {
                if let Some(ctrl) = map.get(&p.job_id) {
                    ctrl.resume();
                }
            }
        }
        write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if clean_path == "/api/jobs/cancel" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if let Ok(p) = serde_json::from_str::<JobIdRequest>(body_str.trim()) {
            if let Ok(map) = ctx.active_controls.lock() {
                if let Some(ctrl) = map.get(&p.job_id) {
                    ctrl.cancel();
                }
            }
        }
        write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if clean_path == "/api/jobs/start" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<JobIdRequest>(body_str.trim()) {
            Ok(p) => match crate::trigger_backup_job(
                ctx.app.clone(),
                ctx.db.clone(),
                ctx.active_controls.clone(),
                ctx.active_progress.clone(),
                ctx.transfer_mgr.clone(),
                p.job_id,
            ) {
                Ok(()) => write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}"),
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/jobs/delete" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if let Ok(p) = serde_json::from_str::<JobIdRequest>(body_str.trim()) {
            let _ = ctx.db.delete_job(&p.job_id);
        }
        write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if clean_path == "/api/volumes" && method == "GET" {
        let vols = nexa_core::platform::list_volumes();
        let body = serde_json::to_vec(&vols).unwrap_or_else(|_| b"[]".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/pick-folder" && method == "POST" {
        let is_localhost = peer_ip
            .as_deref()
            .map(|ip| ip == "127.0.0.1" || ip == "::1")
            .unwrap_or(false);
        if !is_localhost {
            write_response(&mut stream, "403 Forbidden", "application/json", b"{\"paths\":[]}");
            return;
        }
        let paths = pick_windows_folder(&ctx.app);
        let body = serde_json::to_vec(&serde_json::json!({ "paths": paths })).unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/pick-files" && method == "POST" {
        let is_localhost = peer_ip
            .as_deref()
            .map(|ip| ip == "127.0.0.1" || ip == "::1")
            .unwrap_or(false);
        if !is_localhost {
            write_response(&mut stream, "403 Forbidden", "application/json", b"{\"paths\":[]}");
            return;
        }
        let paths = pick_windows_files(&ctx.app);
        let body = serde_json::to_vec(&serde_json::json!({ "paths": paths })).unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/update/check" && method == "GET" {
        match crate::updater::check_for_update() {
            Ok(info) => {
                let body = serde_json::to_vec(&info).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &body);
            }
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                write_response(&mut stream, "500 Internal Server Error", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/update/install" && method == "POST" {
        let is_localhost = peer_ip
            .as_deref()
            .map(|ip| ip == "127.0.0.1" || ip == "::1")
            .unwrap_or(false);
        if !is_localhost {
            write_response(&mut stream, "403 Forbidden", "application/json", b"{\"error\":\"Localhost only\"}");
            return;
        }
        match crate::updater::download_and_install_update(ctx.app.clone()) {
            Ok(msg) => {
                let body = serde_json::to_vec(&serde_json::json!({ "ok": true, "message": msg })).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &body);
            }
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "ok": false, "error": e })).unwrap_or_default();
                write_response(&mut stream, "500 Internal Server Error", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/snapshots" && method == "GET" {
        let snaps = crate::retention::list_backup_snapshots(&ctx.db, &ctx.transfer_mgr.receive_dir);
        let body = serde_json::to_vec(&snaps).unwrap_or_else(|_| b"[]".to_vec());
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/snapshots/protect" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<ProtectSnapshotRequest>(body_str.trim()) {
            Ok(p) => match crate::retention::set_snapshot_protected(&p.path, p.protected) {
                Ok(()) => write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}"),
                Err(e) => {
                    let body = serde_json::to_vec(&serde_json::json!({ "error": e })).unwrap_or_default();
                    write_response(&mut stream, "400 Bad Request", "application/json", &body);
                }
            },
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/snapshots/cleanup" && method == "POST" {
        let deleted = crate::retention::cleanup_expired_backups(&ctx.db, &ctx.transfer_mgr.receive_dir);
        let body = serde_json::to_vec(&serde_json::json!({ "deleted": deleted })).unwrap_or_default();
        write_response(&mut stream, "200 OK", "application/json", &body);
        return;
    }

    if clean_path == "/api/devices" && method == "GET" {
        match ctx.db.list_devices() {
            Ok(devices) => {
                let body = serde_json::to_vec(&devices).unwrap_or_else(|_| b"[]".to_vec());
                write_response(&mut stream, "200 OK", "application/json", &body);
            }
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "error": e.to_string() })).unwrap_or_default();
                write_response(&mut stream, "500 Internal Server Error", "application/json", &body);
            }
        }
        return;
    }

    if clean_path == "/api/pair" && method == "POST" {
        let body_str = req.split("\r\n\r\n").nth(1).unwrap_or("");
        match serde_json::from_str::<PairRequest>(body_str.trim()) {
            Ok(payload) => {
                if payload.pairing_code.trim() != ctx.pairing_code {
                    let resp = PairResponse {
                        ok: false,
                        message: "Invalid pairing code. Check the 6-digit code shown on your PC.".into(),
                        devices: vec![],
                    };
                    let body = serde_json::to_vec(&resp).unwrap_or_default();
                    write_response(&mut stream, "403 Forbidden", "application/json", &body);
                    return;
                }

                let dtype = payload.device_type.unwrap_or(DeviceType::Laptop);
                let _ = ctx.db.upsert_remote_device(
                    &payload.device_id,
                    &payload.device_name,
                    &payload.hostname,
                    &payload.os_version,
                    &dtype,
                    peer_ip.as_deref(),
                );
                let _ = ctx.db.add_log(
                    "INFO",
                    "devices",
                    &format!("Paired remote device '{}' ({})", payload.device_name, peer_ip.as_deref().unwrap_or("LAN")),
                    None,
                );
                let _ = ctx.app.emit("devices-updated", ());
                let devices = ctx.db.list_devices().unwrap_or_default();
                let resp = PairResponse {
                    ok: true,
                    message: "Paired successfully".into(),
                    devices,
                };
                let body = serde_json::to_vec(&resp).unwrap_or_default();
                write_response(&mut stream, "200 OK", "application/json", &body);
            }
            Err(e) => {
                let body = serde_json::to_vec(&serde_json::json!({ "ok": false, "message": format!("Invalid request: {e}") })).unwrap_or_default();
                write_response(&mut stream, "400 Bad Request", "application/json", &body);
            }
        }
        return;
    }

    let asset_path = if clean_path == "/" || clean_path.is_empty() {
        "index.html".to_string()
    } else {
        clean_path.trim_start_matches('/').to_string()
    };

    let resolver = ctx.app.asset_resolver();
    let asset = resolver
        .get(asset_path.clone())
        .or_else(|| resolver.get("index.html".to_string()));

    match asset {
        Some(a) => {
            let mime = guess_mime(&asset_path, &a.mime_type);
            write_response(&mut stream, "200 OK", &mime, &a.bytes);
        }
        None => {
            write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found");
        }
    }
}

fn write_response(stream: &mut std::net::TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn guess_mime(path: &str, fallback: &str) -> String {
    if path.ends_with(".html") {
        "text/html; charset=utf-8".to_string()
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8".to_string()
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8".to_string()
    } else if path.ends_with(".png") {
        "image/png".to_string()
    } else if path.ends_with(".webmanifest") {
        "application/manifest+json".to_string()
    } else if !fallback.is_empty() {
        fallback.to_string()
    } else {
        "application/octet-stream".to_string()
    }
}

fn pick_windows_folder(app: &AppHandle) -> Vec<String> {
    if let Some(folder) = app
        .dialog()
        .file()
        .set_title("Select Folder for Gemtech BackUp Machine")
        .blocking_pick_folder()
    {
        if let Ok(p) = folder.into_path() {
            return vec![p.to_string_lossy().to_string()];
        }
    }
    vec![]
}

fn pick_windows_files(app: &AppHandle) -> Vec<String> {
    if let Some(files) = app
        .dialog()
        .file()
        .set_title("Select Files for Gemtech BackUp Machine")
        .blocking_pick_files()
    {
        return files
            .into_iter()
            .filter_map(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().to_string())
            .collect();
    }
    vec![]
}
