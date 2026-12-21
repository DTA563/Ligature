# Changelog

All notable changes to Ligature are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1] — 2026-12-21 (Pre-release)

### Added
- **Silent Windows Auto-Startup:**
  - MSIX `windows.startupTask` extension (`TaskId="LigatureStartupTask"`, `Enabled="true"`, `DisplayName="Ligature"`) in `packaging/msix/AppxManifest.xml` (`Version="1.0.1.0"`).
  - Unpackaged per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` registration (`"<exe>" --startup`) and WinRT `StartupTask` activation detection (`AppInstance::GetActivatedEventArgs`) in `crates/ke-app/src/startup.rs`.
  - Per-user `SingleInstanceGuard` mutex that wakes and focuses the existing Settings window (`WM_WAKE_SETTINGS`) when launched again.
  - `"Start Ligature with Windows"` toggle in `Behaviour` and `Onboarding` (`get_launch_at_startup` / `set_launch_at_startup` IPC commands).
- **Custom Tray Icon & Window UX:**
  - Embedded multi-resolution Concept A `.ico` in the Windows hidden-icons tray (`CreateIconFromResourceEx` sized to `SM_CXSMICON`/`SM_CYSMICON`, with executable/stock icon fallbacks and `DestroyIcon` cleanup).
  - Single left-click (`WM_LBUTTONUP`) and double-click (`WM_LBUTTONDBLCLK`) open the full Settings window while right-click preserves the context menu and closing (`X`) hides back to the tray.
  - `TaskbarCreated` message handling to automatically restore the tray icon after Explorer restarts.

### Changed
- Normal manual launches (`!silent_startup`) now open the Settings window immediately; sign-in startup (`--startup`, `--minimized`, or MSIX `StartupTask` activation) stays silently in the tray.

## [0.1.0] — 2026-12-10 (Pre-release)

### Added
- **M0 — Foundation & Contracts:**
  - Cargo workspace (`ke-core`, `ke-input`, `ke-store`, `ke-app`, `tools/typesim`) with `unwrap_used = "deny"` and `unsafe_op_in_unsafe_fn = "warn"`.
  - Pure-Rust `WordBuffer` capped at `MAX_BUFFER_CHARS = 32` with explicit zeroisation on clear and drop (`crates/ke-core/src/lib.rs`).
  - OS-agnostic `InputBackend` (`MockInputBackend`) and `SettingsStore` (`MemoryStore`) traits.
  - `deny.toml` banning networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`, `curl`) and enforcing OSI-approved licenses.
  - Initial Architecture Decision Records (`0001`, `0002`, `0006`).
- **M1 — Win32 Keyboard Observer & Tray:**
  - Dedicated `WH_KEYBOARD_LL` hook thread (`crates/ke-input/src/windows/hook.rs`) using wait-free, zero-allocation queueing via pre-allocated `crossbeam-queue` `ArrayQueue` and `std::panic::catch_unwind` fail-open protection.
  - Key translation via `ToUnicodeEx` (`wFlags = 0x04`) preserving dead keys and `AltGr` state (`crates/ke-input/src/windows/translate.rs`).
  - Watchdog thread (`crates/ke-input/src/windows/watchdog.rs`) using `GetLastInputInfo` to trip fail-open on stalls.
  - Native Win32 system tray icon and `Ctrl+Alt+P` global pause hotkey (`crates/ke-app/src/tray.rs`).
- **M2 — Atomic `SendInput` Replacement:**
  - Atomic `SendInput` batch injector (`Backspace × N` + `KEYEVENTF_UNICODE` replacement) with `LLKHF_INJECTED` / `LIGATURE_EXTRA_INFO` loop filtering, stale-sequence aborts, focus-change aborts, and console window guard (`crates/ke-input/src/windows/inject.rs`).
- **M3 — Offline Dictionaries, SymSpell & SQLite Store:**
  - Embedded plain-data frequency packs: English (`data/en.txt`), Nigerian English (`data/en-NG.txt`), and Nigerian Pidgin (`data/pcm.txt`) documented in `docs/DICTIONARIES.md`.
  - SymSpell edit-distance correction with `Gentle`, `Standard`, and `Eager` confidence thresholds, sentence capitalisation, CapsLock-accident fix, double-space period, Yoruba/Igbo dot-below diacritics helper, plain-text snippets (`{date}`, `{time}`, explicit `{clipboard}` blocked in passwords), and Backspace undo learning (`never_correct`).
  - Bundled SQLite `SettingsStore` (`%LOCALAPPDATA%\Ligature\data.db`, `crates/ke-store/src/sqlite.rs`) storing only explicit settings, rules, personal words, snippets, and overrides—never keystrokes or window titles.
  - 31-fixture `tools/typesim` deterministic replay suite (`100%` typo recall, `0` false positives) and `proptest` invariants.
- **M4 — Off-Hot-Path Context Policy & Compatibility Harness:**
  - Dedicated `"ligature-context"` WinEvent + UI Automation (`IUIAutomation`) thread (`crates/ke-input/src/windows/context.rs`) and policy resolver (`crates/ke-input/src/policy.rs`, ADR `0008`).
  - Non-overridable `AppMode::Off` hard blocks for password fields (`UIA_IsPassword`, `ES_PASSWORD`, `EM_GETPASSWORDCHAR`), elevated windows (UIPI integrity check), active IME composition, and fullscreen/presentation mode (`SHQueryUserNotificationState`).
  - Built-in deny-lists for terminals, IDEs, password managers, and remote desktop/VM tools, plus fail-closed `SuggestOnly` on unknown UI controls.
  - Native Win32 compatibility harness (`tools/compat-harness --self-test`, 8/8 checks passing) and `docs/COMPATIBILITY.md`.
- **M5 — Paper & Ink UI, Caret Clamping, RAM Ledger & Typed IPC:**
  - `SettingsStore` item removal helpers and `SettingsSnapshot` export (`crates/ke-store/src/lib.rs`).
  - DPI-aware Pill geometry clamping (`crates/ke-input/src/caret.rs`) and Win32 caret/window-rect anchor resolver (`crates/ke-input/src/windows/caret.rs`) for 100/150/200% DPI, negative secondary-monitor coordinates, and bottom-edge flip-above placement.
  - Opt-in, strictly RAM-only `Ledger` (`crates/ke-app/src/ledger.rs`, max 50 items, off by default, zeroised on disable/exit) and typed camelCase `AppController` IPC (`crates/ke-app/src/ipc.rs`).
  - Paper & Ink React/TypeScript frontend (`ui/`): 60-second onboarding, 6 Settings screens, interactive Test field, floating Pill (`?view=pill`), 320 px Tray flyout (`?view=tray`), `forced-colors` High Contrast fallback, `prefers-reduced-motion` support, dyslexia-friendly typography toggle, and automated WCAG 2.1 AA contrast suite (`ui/src/styles/contrast.test.ts`, `docs/ACCESSIBILITY.md`).
- **M6 — Trust Docs, Tauri Packaging & Release Pipeline:**
  - Tauri 2 desktop shell integration (`DEV-003`), `asInvoker` + `PerMonitorV2` Win32 manifest (`crates/ke-app/app.manifest`), Paper & Ink app icons, and strict CSP (`connect-src 'none'`).
  - MSIX (`packaging/msix/AppxManifest.xml`), `winget` (`packaging/winget/`), and SHA-256 checksum + CycloneDX 1.5 SBOM generator (`packaging/scripts/generate-checksums-and-sbom.ps1`).
  - SHA-pinned CI and draft Release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`) with build provenance attestation and automated `privacy_audit` integration tests.
  - Dual `MIT OR Apache-2.0` licensing (`LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`), `PRIVACY.md`, `SECURITY.md`, `KNOWN_ISSUES.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `docs/RELEASING.md`, and accepted ADRs `0007`, `0009`, `0010`.

### Security & Privacy
- Enforced zero network dependencies in `v1` (`cargo-deny` + `cargo tree` CI gate) and zero keystroke/window-title persistence across all crates and IPC boundaries.
- Verified `WH_KEYBOARD_LL` hook runs strictly as standard user (`asInvoker`, `uiAccess="false"`).
