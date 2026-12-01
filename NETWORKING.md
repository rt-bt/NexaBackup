# NexaBackup Networking Architecture

## 1. Connectivity Modes
- **Direct LAN (Preferred)**: Automatic LAN discovery (UDP multicast / mDNS) over IPv4/IPv6. Traffic stays strictly on the local subnet.
- **WAN / Direct Internet**: Direct TLS/QUIC connection to configured public endpoints or VPN interfaces with configurable bandwidth caps and backup windows.
- **Encrypted Relay Fallback**: For devices behind symmetric NATs without open inbound ports, both peers establish outbound TLS connections to an optional stateless relay service.

## 2. Connection Resilience
- Automatic retry with exponential backoff.
- Network interface change detection (e.g., Wi-Fi to Ethernet handoff).
- Per-profile bandwidth limits (LAN, WAN, Internet).
- No automatic disabling of Windows Firewall; clear firewall rule guidance is surfaced in the UI when inbound connections are blocked.
