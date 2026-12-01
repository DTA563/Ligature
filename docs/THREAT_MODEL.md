# Ligature — Threat Model & Privacy Posture

## Security Posture
Ligature sits on the Windows keyboard input path, so trust depends on being verifiable and conservative: 100% offline in v1, open source, unelevated (`asInvoker`), and transparent when active or paused.

## Enforced Privacy Invariants
1. **RAM-only `<= 32`-char buffer:** Cleared and zeroised on word boundary, modifier chords, focus change, navigation keys, and drop.
2. **Zero typed-text persistence:** Raw keystrokes, buffers, and window titles are never written to disk, SQLite, logs, crash reports, or diagnostics.
3. **Zero network in v1:** CI bans networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, etc.) via `cargo-deny` and `cargo tree`; Tauri `http`/`shell` network plugins stay absent; CSP sets `connect-src 'none'`.
4. **In-RAM Ledger:** Off by default, stores word-level diff summaries only in RAM when enabled, and clears on exit.

## Threats & Mitigations
| Threat | Mitigation |
|---|---|
| Keystroke leak to disk/logs | Zero persistence paths in `ke-core`/`ke-input`/`ke-store`; privacy tests verify zero file writes while typing |
| Privilege escalation / UIPI bypass | Runs as `asInvoker`; never uses `requireAdministrator` or `uiAccess`; pauses cleanly on elevated windows |
| Stuck or delayed physical input | Zero-alloc hook callback, `catch_unwind` with `panic = "unwind"`, watchdog fail-open, independent `RegisterHotKey` pause (`Ctrl+Alt+P`) |
| Malicious dictionary/snippet pack | Plain data only (no executable code/plugins); size-capped; `{clipboard}` expanded only on explicit trigger and blocked in passwords |
| Supply-chain compromise | `cargo-deny`, lockfiles, minimal dependencies in `ke-input`, SHA-pinned release workflows, SBOM |
| Binary spoofing / tampering | Signed releases (SignPath / Microsoft Store MSIX), published SHA-256 hashes, no UPX packers |
