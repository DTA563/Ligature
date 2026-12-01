# Ligature — Architecture

## Workspace Layout
- `crates/ke-core`: Pure-Rust decision engine (`WordBuffer`, tokenization, SymSpell lookup, casing, snippets). Zero OS calls.
- `crates/ke-input`: Platform `InputBackend` trait and Windows implementation (`WH_KEYBOARD_LL`, `ToUnicodeEx`, `SendInput`, WinEvent + UI Automation context).
- `crates/ke-store`: Local settings, personal words, snippets, per-app rules, and "never correct" overrides (in-memory in M0; SQLite `%LOCALAPPDATA%\Ligature\data.db` in M3).
- `crates/ke-app`: Tauri 2 desktop host (tray, Settings window, non-focusable Pill overlay, typed IPC).
- `ui/`: React + TypeScript + Vite frontend using Paper & Ink design tokens.
- `data/`: Embedded offline frequency dictionaries and language packs (`en`, `en-NG`, `pcm`, Yoruba/Igbo diacritic maps).
- `tools/typesim`: Deterministic key-sequence replay runner for `ke-core`.

## Threading Model
1. **Hook thread (Win32 message loop):** `WH_KEYBOARD_LL` callback skips `LLKHF_INJECTED`, wraps its body in `std::panic::catch_unwind`, copies `KBDLLHOOKSTRUCT` into a pre-allocated lock-free queue, and immediately calls `CallNextHookEx`. Zero heap allocations, blocking locks, or I/O.
2. **Engine thread:** Translates keys via `ToUnicodeEx`, maintains the `<= 32`-char zeroised `WordBuffer`, evaluates word boundaries, checks sequence numbers to prevent stale edits, and dispatches one atomic `SendInput` batch (`Backspace*N` + `KEYEVENTF_UNICODE` + boundary char).
3. **Context thread:** Off-hot-path `SetWinEventHook` + UI Automation queries (`IsPassword`, process/integrity level, IME composition, `SHQueryUserNotificationState`).
4. **Tauri main thread:** Tray icon, Settings WebView2 (only loaded while open), and lightweight Pill overlay.
5. **Watchdog:** Monitors hook/engine liveness (`GetLastInputInfo`) and trips fail-open on any stall.

## Context Policy
- Password fields (`IsPassword`): always off.
- Terminals, password managers, IDEs, remote desktop, fullscreen games: off by default.
- Elevated windows (UIPI): paused transparently (`Paused — this window runs as admin`).
- Unknown UI elements: fail closed to `suggest-only`.
