---
name: privacy-audit
description: Audit input-handling code, dependencies, Tauri capabilities, logging, and disk I/O before releases or changes to ke-core, ke-input, or ke-app to guarantee zero keystroke persistence and zero network activity in v1.
---

# Privacy & Offline Audit

## Goal
Verify by code inspection and automated checks—not assumptions—that Ligature never stores typed text and never touches the network in v1.

## Audit Checklist
1. **Zero network dependencies (`v1`):**
   - Run `cargo tree -e normal` and fail if any networking crate appears (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`, `curl`).
   - Check `tauri.conf.json` and capabilities: confirm no Tauri `http` or `shell` network plugins are enabled and CSP forbids all remote origins (`default-src 'self'`).
2. **Zero typed-text persistence (`ke-core`, `ke-input`, `ke-store`, `ke-app`):**
   - Inspect/grep input paths (`ke-input`, `ke-core`, IPC handlers, logging macros `tracing::*` / `log::*`) to ensure raw keystrokes, word buffers, and window titles are never logged, serialized to SQLite, written to disk, or included in crash/diagnostics bundles.
   - Verify the RAM buffer is capped at `<= 32` chars and zeroised on clear/focus change.
   - Verify the Ledger lives in RAM only, is off by default, and clears on exit.
   - Verify `{clipboard}` snippet expansion is triggered only explicitly, never in suggestions, and blocked in password contexts.
3. **Run privacy & persistence tests:**
   - Execute `cargo test --workspace` including no-file-write-while-typing tests and buffer-zeroisation tests.
4. **Verify trust docs match implementation:**
   - Confirm `PRIVACY.md`, `SECURITY.md`, and `README.md` offline-verification instructions accurately reflect current code paths and line counts/crate layout.

## Failure Policy
If any input path writes typed text to logs/disk or any v1 build pulls a networking crate or remote origin, fail the audit immediately and report the exact file, line, or dependency tree entry.
