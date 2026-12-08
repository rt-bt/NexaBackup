use nexa_core::{Device, DeviceType, SystemInfo};
use nexa_db::Database;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const DISCOVERY_UDP_PORT: u16 = 17421;
const BEACON_MAGIC: &str = "NEXABACKUP_LAN_V1";
const BEACON_INTERVAL_SECS: u64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanBeacon {
    pub magic: String,
    pub device_id: String,
    pub name: String,
    pub hostname: String,
    pub os_version: String,
    pub device_type: DeviceType,
    pub ip_address: String,
    pub port: u16,
}

#[derive(Clone)]
pub struct DiscoveryContext {
    pub app: AppHandle,
    pub db: Database,
    pub local_device_id: String,
    pub system_info: SystemInfo,
    pub lan_ip: String,
    pub web_port: u16,
}

impl DiscoveryContext {
    pub fn local_beacon(&self) -> LanBeacon {
        let device_type = if self.system_info.is_server {
            DeviceType::WindowsServer
        } else {
            DeviceType::DesktopPc
        };
        LanBeacon {
            magic: BEACON_MAGIC.to_string(),
            device_id: self.local_device_id.clone(),
            name: self.system_info.hostname.clone(),
            hostname: self.system_info.hostname.clone(),
            os_version: self.system_info.os_version.clone(),
            device_type,
            ip_address: self.lan_ip.clone(),
            port: self.web_port,
        }
    }
}

/// Starts background UDP LAN beacon broadcaster, UDP listener, and an initial ARP/HTTP scan.
pub fn start_lan_discovery(ctx: DiscoveryContext) {
    // 1. Initial ARP + HTTP /api/info scan so peers already online appear right away
    let scan_ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = scan_lan_peers(&scan_ctx);
    });

    // 2. UDP listener for beacons from other NexaBackup instances on the LAN
    let listen_ctx = ctx.clone();
    std::thread::spawn(move || {
        run_udp_listener(listen_ctx);
    });

    // 3. UDP broadcaster announcing this Windows PC/Server every 5 seconds
    std::thread::spawn(move || {
        run_udp_broadcaster(ctx);
    });
}

fn run_udp_broadcaster(ctx: DiscoveryContext) {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return;
    };
    let _ = socket.set_broadcast(true);

    let mut targets = vec![format!("255.255.255.255:{DISCOVERY_UDP_PORT}")];
    if let Some(subnet_bcast) = subnet_broadcast_addr(&ctx.lan_ip) {
        let addr = format!("{subnet_bcast}:{DISCOVERY_UDP_PORT}");
        if !targets.contains(&addr) {
            targets.push(addr);
        }
    }

    loop {
        if let Ok(payload) = serde_json::to_vec(&ctx.local_beacon()) {
            for target in &targets {
                let _ = socket.send_to(&payload, target);
            }
        }
        std::thread::sleep(Duration::from_secs(BEACON_INTERVAL_SECS));
    }
}

fn run_udp_listener(ctx: DiscoveryContext) {
    let Ok(socket) = UdpSocket::bind(format!("0.0.0.0:{DISCOVERY_UDP_PORT}")) else {
        return;
    };
    let _ = socket.set_broadcast(true);

    let mut buf = [0u8; 4096];
    loop {
        let Ok((n, src)) = socket.recv_from(&mut buf) else {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        };
        let Ok(beacon) = serde_json::from_slice::<LanBeacon>(&buf[..n]) else {
            continue;
        };
        if beacon.magic != BEACON_MAGIC || beacon.device_id == ctx.local_device_id {
            continue;
        }
        let ip = if beacon.ip_address.is_empty() || beacon.ip_address == "127.0.0.1" {
            src.ip().to_string()
        } else {
            beacon.ip_address.clone()
        };
        upsert_discovered_peer(&ctx, &beacon, &ip);
    }
}

/// Scans active LAN neighbors from the OS ARP table.
/// 1. Probes port 17420 (`/api/info`) for peers running NexaBackup.
/// 2. Falls back to SMB port 445 + `nbtstat -A` to discover reachable Windows PCs/Servers on the LAN.
pub fn scan_lan_peers(ctx: &DiscoveryContext) -> Vec<Device> {
    let candidates = collect_arp_ipv4_candidates(&ctx.lan_ip);
    let mut handles = Vec::new();

    for ip in candidates {
        let port = ctx.web_port;
        let local_id = ctx.local_device_id.clone();
        handles.push(std::thread::spawn(move || {
            if let Some(beacon) = probe_peer_http(&ip, port, &local_id) {
                return Some((ip, beacon));
            }
            probe_windows_smb_host(&ip).map(|beacon| (ip, beacon))
        }));
    }

    let mut discovered = Vec::new();
    for handle in handles {
        if let Ok(Some((ip, beacon))) = handle.join() {
            if let Some(dev) = upsert_discovered_peer(ctx, &beacon, &ip) {
                discovered.push(dev);
            }
        }
    }
    discovered
}

fn upsert_discovered_peer(ctx: &DiscoveryContext, beacon: &LanBeacon, ip: &str) -> Option<Device> {
    let already_known = ctx
        .db
        .list_devices()
        .map(|devs| devs.iter().any(|d| d.id == beacon.device_id))
        .unwrap_or(false);

    let dev = ctx
        .db
        .upsert_remote_device(
            &beacon.device_id,
            &beacon.name,
            &beacon.hostname,
            &beacon.os_version,
            &beacon.device_type,
            Some(ip),
        )
        .ok()?;

    if !already_known {
        let _ = ctx.db.add_log(
            "INFO",
            "devices",
            &format!("Auto-discovered LAN device '{}' ({ip})", beacon.name),
            None,
        );
    }
    let _ = ctx.app.emit("devices-updated", ());
    Some(dev)
}

fn probe_peer_http(ip: &str, port: u16, local_device_id: &str) -> Option<LanBeacon> {
    let ip_addr: IpAddr = ip.parse().ok()?;
    let addr = SocketAddr::new(ip_addr, port);
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));

    let req = format!("GET /api/info HTTP/1.1\r\nHost: {ip}:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).ok()?;

    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    let text = String::from_utf8_lossy(&resp);
    let body = text.split("\r\n\r\n").nth(1)?;
    let beacon: LanBeacon = serde_json::from_str(body.trim()).ok()?;
    if beacon.magic != BEACON_MAGIC || beacon.device_id == local_device_id {
        return None;
    }
    Some(beacon)
}

fn probe_windows_smb_host(ip: &str) -> Option<LanBeacon> {
    let ip_addr: IpAddr = ip.parse().ok()?;
    let addr = SocketAddr::new(ip_addr, 445);
    let _stream = TcpStream::connect_timeout(&addr, Duration::from_millis(200)).ok()?;

    let hostname = resolve_netbios_name(ip).unwrap_or_else(|| ip.to_string());
    let device_type = if hostname.to_ascii_uppercase().contains("SRV")
        || hostname.to_ascii_uppercase().contains("SERVER")
    {
        DeviceType::WindowsServer
    } else {
        DeviceType::DesktopPc
    };

    Some(LanBeacon {
        magic: BEACON_MAGIC.to_string(),
        device_id: format!("lan-{}", ip.replace('.', "-")),
        name: hostname.clone(),
        hostname,
        os_version: "Windows (LAN / SMB)".to_string(),
        device_type,
        ip_address: ip.to_string(),
        port: 445,
    })
}

fn resolve_netbios_name(ip: &str) -> Option<String> {
    let out = Command::new("nbtstat").args(["-A", ip]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("<00>") && line.contains("UNIQUE") {
            if let Some(name) = line.split_whitespace().next() {
                let clean = name.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

#[derive(Debug, Deserialize)]
struct RemotePairResponse {
    ok: bool,
    message: String,
    #[serde(default)]
    devices: Vec<Device>,
}

/// Connects this local NexaBackup instance to another NexaBackup instance on the LAN
/// using its IP, port, and 6-digit pairing code (e.g. decoded from a QR code).
/// Both systems register each other so they appear in both Devices lists.
pub fn connect_to_peer(
    ctx: &DiscoveryContext,
    ip: &str,
    port: u16,
    pairing_code: &str,
) -> Result<Vec<Device>, String> {
    let clean_ip = ip.trim();
    let ip_addr: IpAddr = clean_ip
        .parse()
        .map_err(|_| format!("Invalid IP address in QR code: {clean_ip}"))?;
    let addr = SocketAddr::new(ip_addr, port);
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("Could not reach {clean_ip}:{port} ({e})"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

    let beacon = ctx.local_beacon();
    let payload = serde_json::json!({
        "device_id": beacon.device_id,
        "device_name": beacon.name,
        "hostname": beacon.hostname,
        "os_version": beacon.os_version,
        "device_type": beacon.device_type,
        "pairing_code": pairing_code.trim(),
    })
    .to_string();

    let req = format!(
        "POST /api/pair HTTP/1.1\r\n\
         Host: {clean_ip}:{port}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {payload}",
        payload.len()
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Failed to send pair request: {e}"))?;

    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    let text = String::from_utf8_lossy(&resp);
    let body = text
        .split("\r\n\r\n")
        .nth(1)
        .ok_or_else(|| "Invalid response from remote system".to_string())?;
    let parsed: RemotePairResponse = serde_json::from_str(body.trim())
        .map_err(|e| format!("Failed to parse peer response: {e}"))?;

    if !parsed.ok {
        return Err(parsed.message);
    }

    for remote in &parsed.devices {
        if remote.id == ctx.local_device_id {
            continue;
        }
        let remote_ip = if remote.is_local {
            Some(clean_ip)
        } else {
            remote.ip_address.as_deref()
        };
        let _ = ctx.db.upsert_remote_device(
            &remote.id,
            &remote.name,
            &remote.hostname,
            &remote.os_version,
            &remote.device_type,
            remote_ip,
        );
    }

    let _ = ctx.db.add_log(
        "INFO",
        "devices",
        &format!("Connected locally via QR to {clean_ip}:{port}"),
        None,
    );
    let _ = ctx.app.emit("devices-updated", ());
    ctx.db.list_devices().map_err(|e| e.to_string())
}

fn subnet_broadcast_addr(lan_ip: &str) -> Option<String> {
    let ip: Ipv4Addr = lan_ip.parse().ok()?;
    let o = ip.octets();
    if o[0] == 127 {
        return None;
    }
    Some(format!("{}.{}.{}.255", o[0], o[1], o[2]))
}

fn collect_arp_ipv4_candidates(own_lan_ip: &str) -> Vec<String> {
    let mut ips = HashSet::new();
    let output = Command::new("arp").arg("-a").output();
    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for token in stdout.split_whitespace() {
            let clean = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
            if let Ok(ip) = clean.parse::<Ipv4Addr>() {
                let o = ip.octets();
                let is_unicast_lan = !ip.is_loopback()
                    && !ip.is_multicast()
                    && !ip.is_unspecified()
                    && o[3] != 0
                    && o[3] != 255
                    && !(o[0] == 169 && o[1] == 254);
                if is_unicast_lan && clean != own_lan_ip {
                    ips.insert(clean.to_string());
                }
            }
        }
    }
    ips.into_iter().collect()
}
