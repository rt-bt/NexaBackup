use nexa_core::DeviceType;
use nexa_db::Database;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, UdpSocket};
use tauri::{AppHandle, Emitter};

pub const LOCAL_WEB_PORT: u16 = 17420;

#[derive(Clone)]
pub struct LocalWebContext {
    pub app: AppHandle,
    pub db: Database,
    pub pairing_code: String,
    pub lan_ip: String,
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

    // API endpoints for Mobile / LAN Device Sync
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
