# NexaBackup Security Architecture

## 1. Core Security Guarantees
- **No Plaintext Secrets**: Passwords and encryption keys are never stored in plaintext or written to logs.
- **Authenticated Encryption**: Backup payloads at rest use `AES-256-GCM` or `ChaCha20-Poly1305` with keys derived via `Argon2id`.
- **Transport Security**: Device-to-device transfers use mutual TLS 1.3 / QUIC with pinned device public keys established during pairing.
- **Zero-Knowledge Relay**: When internet relay fallback is used, payloads are end-to-end encrypted before leaving the source device; the relay sees only encrypted frames.
- **Secure Device Pairing**: Time-limited pairing codes with rate limiting and explicit user confirmation on both endpoints. Devices can be revoked at any time.
- **IPC Hardening**: The Windows Service validates all named-pipe IPC requests from the UI and rejects unauthenticated or arbitrary privileged commands.

## 2. Ransomware-Resistant Controls
- **Anomaly Detection**: Flags unusual bulk file modifications, mass renames, or high-entropy encryption-like spikes before overwriting retention history.
- **Protected History**: Suspicious runs trigger a security alert and preserve existing restore points rather than pruning them.
- **Limitations**: No backup software can prevent ransomware from encrypting live source files on an infected host; NexaBackup protects backup history and alerts operators to recover cleanly.
