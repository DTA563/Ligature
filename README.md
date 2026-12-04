# Ligature

**Ligature** is an open-source, **100% offline**, standard-user typing assistant for **Windows 10 (22H2+) and Windows 11**. It fixes everyday typos, capitalises sentences, expands plain-text snippets, preserves Nigerian English (`en-NG`) and Nigerian Pidgin (`pcm`) vocabulary, and optionally assists with Yoruba/Igbo diacritics and next-word suggestions—without ever saving or transmitting what you type.

---

## Why Ligature Uses `WH_KEYBOARD_LL` (and Not a TSF DLL)

To work across browsers, Notepad, email clients, and desktop editors in v1 without injecting a DLL into every process on Windows, Ligature uses an out-of-process Win32 `WH_KEYBOARD_LL` keyboard observer paired with atomic `SendInput` replacements ([ADR 0002](docs/adr/0002-wh-keyboard-ll-vs-tsf.md)):

- **Zero keystroke lag & fail-open safety:** The hook callback does zero heap allocations, zero disk/COM/UIA I/O, wraps its body in `std::panic::catch_unwind`, and forwards every event immediately via `CallNextHookEx`. A dedicated watchdog trips fail-open on any stall.
- **No admin privileges (`asInvoker`):** Ligature never asks for administrator elevation or `uiAccess` ([ADR 0007](docs/adr/0007-never-elevate-no-uiaccess.md)) and transparently pauses when an elevated window is focused.
- **Automatic hard stops:** Password fields (`UIA_IsPassword` / `ES_PASSWORD`), elevated windows, active CJK/multi-step IMEs, fullscreen games/presentations, terminals, IDEs, password managers, and remote desktop apps are paused automatically, while unknown UI controls fail closed to `SuggestOnly` ([ADR 0008](docs/adr/0008-fail-closed-unknown-context.md)).

---

## Offline & Zero-Persistence Proof

You can verify Ligature's privacy guarantees directly in the code and on your machine:

1. **RAM-only `<= 32`-char buffer:** Typed characters live only in [`WordBuffer`](crates/ke-core/src/lib.rs) (`MAX_BUFFER_CHARS = 32`), which zeroises its slots (`'\0'` + `compiler_fence`) on word boundaries, shortcuts, navigation keys, focus changes, and drop.
2. **Zero typed-text persistence or window titles:** Ligature never calls `GetWindowTextW` and never writes keystrokes, buffers, or sentences to disk, SQLite, logs, or crash reports. SQLite (`%LOCALAPPDATA%\Ligature\data.db`) stores only explicit settings, per-app rules, personal words, snippets, and "never correct" overrides.
3. **Opt-in RAM-only Ledger:** Disabled by default (`enabled = false`), capped at 50 word-level entries (`MAX_LEDGER_ENTRIES = 50`), and immediately zeroised on disable or exit ([`crates/ke-app/src/ledger.rs`](crates/ke-app/src/ledger.rs)).
4. **Zero network activity in v1:** Turn off Wi-Fi/Ethernet and watch `ke-app.exe` in Windows **Resource Monitor → Network** (`0` connections). Inspect [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json) (`connect-src 'none'`) and run:
   ```powershell
   cargo tree -e normal
   cargo deny check
   cargo test -p ke-app --test privacy_audit
   ```
5. **Small, auditable input boundary:** All OS keyboard hook, injection, queue, policy, caret clamping, and UI Automation code lives in [`crates/ke-input/src`](crates/ke-input/src) — **3,453 lines across 12 Rust files** (including unit tests and comments), with the Win32 `WH_KEYBOARD_LL` callback file [`crates/ke-input/src/windows/hook.rs`](crates/ke-input/src/windows/hook.rs) at **203 lines**.

---

## Downloads

Official Windows installers and binaries are distributed exclusively through [**GitHub Releases**](https://github.com/DTA563/Ligature/releases) (and planned Microsoft Store / `winget` channels once certified), accompanied by `SHA256SUMS.txt`, a CycloneDX 1.5 SBOM (`ligature-sbom.cdx.json`), and GitHub build provenance attestations. Ligature binaries are compiled without UPX or binary packers; see [`PRIVACY.md`](PRIVACY.md) and [`docs/RELEASING.md`](docs/RELEASING.md) for verification steps.

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

---

## Documentation & Trust Links

- **Privacy & Verification:** [`PRIVACY.md`](PRIVACY.md)
- **Security & Disclosure Policy:** [`SECURITY.md`](SECURITY.md) · [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md)
- **SmartScreen & Known Windows Behaviour:** [`KNOWN_ISSUES.md`](KNOWN_ISSUES.md)
- **Windows Compatibility Matrix:** [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md)
- **Accessibility & WCAG Contrast Spec:** [`docs/ACCESSIBILITY.md`](docs/ACCESSIBILITY.md)
- **Dictionaries & Nigerian English / Pidgin Packs:** [`docs/DICTIONARIES.md`](docs/DICTIONARIES.md)
- **Architecture & ADRs:** [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) · [`docs/adr/README.md`](docs/adr/README.md)
- **Release Runbook:** [`docs/RELEASING.md`](docs/RELEASING.md)
- **Changelog & Contributing:** [`CHANGELOG.md`](CHANGELOG.md) · [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)
- **License:** Dual-licensed under `MIT OR Apache-2.0` ([`LICENSE`](LICENSE))

---

## Build & Verify From Source

Prerequisites: Rust stable toolchain (`rustfmt`, `clippy`), Node.js 22+, `pnpm` 10+, and Windows 10 (22H2+) / Windows 11 with Microsoft Edge WebView2 Evergreen Runtime.

```powershell
# 1. Build Paper & Ink frontend
pnpm --dir ui install --ignore-scripts
pnpm --dir ui run typecheck
pnpm --dir ui test
pnpm --dir ui run build

# 2. Run Rust checks, precision gates, and privacy audit
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p ke-app --test privacy_audit
cargo run -p typesim
cargo run -p compat-harness -- --self-test
cargo run -p ke-app -- --smoke

# 3. Verify offline supply-chain invariants
cargo deny check
cargo tree -e normal

# 4. Build release binary (never packed with UPX)
cargo build --release -p ke-app
```
