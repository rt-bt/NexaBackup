use std::io::{Read, Write};
use std::net::TcpListener;
use tauri::AppHandle;

pub const LOCAL_WEB_PORT: u16 = 17420;

/// Starts a lightweight local HTTP server serving the bundled NexaBackup UI
/// so clicking the Desktop icon also opens NexaBackup in the default browser.
pub fn start_local_web_server(app: AppHandle) -> Option<String> {
    let addr = format!("127.0.0.1:{LOCAL_WEB_PORT}");
    let listener = TcpListener::bind(&addr).ok()?;
    let url = format!("http://{addr}");

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let app_ref = app.clone();
            std::thread::spawn(move || {
                handle_connection(stream, &app_ref);
            });
        }
    });

    Some(url)
}

fn handle_connection(mut stream: std::net::TcpStream, app: &AppHandle) {
    let mut buf = [0u8; 4096];
    let Ok(n) = stream.read(&mut buf) else {
        return;
    };
    if n == 0 {
        return;
    }

    let req = String::from_utf8_lossy(&buf[..n]);
    let raw_path = req
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");

    let clean_path = raw_path.split('?').next().unwrap_or("/");
    let asset_path = if clean_path == "/" || clean_path.is_empty() {
        "index.html".to_string()
    } else {
        clean_path.trim_start_matches('/').to_string()
    };

    let resolver = app.asset_resolver();
    let asset = resolver
        .get(asset_path.clone())
        .or_else(|| resolver.get("index.html".to_string()));

    match asset {
        Some(a) => {
            let mime = guess_mime(&asset_path, &a.mime_type);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                a.bytes.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&a.bytes);
        }
        None => {
            let body = b"Not Found";
            let header = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(body);
        }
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
