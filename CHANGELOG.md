# Changelog

All notable changes to Ligature are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.2] — 2026-12-27 (Pre-release)

### Added
- **Full Offline Dictionaries & Bigrams:** Replaced the 1,671-word baseline with a 65,000-word English frequency dictionary (`data/en.txt`, derived from Wolf Garbe's MIT SymSpell Google Books Ngram + SCOWL list read with `utf-8-sig`), expanded `data/en-NG.txt` (`186` words) and `data/pcm.txt` (`91` words), and embedded `data/bigrams.txt` (`20,000` pairs).
- **Compact Tiered SymSpell, Inflection Guard & Context Scoring:** Added `BigramIndex` (`crates/ke-core/src/bigrams.rs`), tiered CSR SymSpell index (dist-1 all words, dist-2 top 15,000; `< 15 MB` RAM, `< 5 ms` lookup), productive English inflection protection (`honestly`, `complaints`, `areas`, `improved` preserved while catching `occured` / `makeing` / `thier`), QWERTY proximity + repeat/double + suffix-amputation scoring, and bigram-aware prefix completion (`suggest_prefix_n`).
- **Capitalisation, Punctuation & Semicolon Contractions:** Expanded unambiguous contractions (40+ forms + `i'm`/`i've`/`i'll`/`i'd`), semicolon-for-apostrophe contraction repair (`don;t` → `don't`, `it;s` → `it's`, `i;m` → `I'm`, `let;s` → `let's`), context-aware `lets`, canonical proper-noun capitalisation (days, unambiguous months, languages, Nigerian/major locations), newline capitalisation after `Enter`, and fixed `diacritics_helper` (single-character non-`i` only) and `pending_sentence_end` after autocorrected words.
- **Accidental Double-Word Collapse & Typographic Symbols:** Collapses common repeated function words (`the the ` → `the `) with full Backspace undo and converts exact prose tokens (`--` → `—`, `->` → `→`, `<-` → `←`, `<->` → `↔`, `=>` → `⇒`, never touching flags like `--help`).
- **Multi-Candidate Floating Pill & Safe Keyboard Picking:** Upgraded the Pill (`480×84`) to show up to 3 suggestions with `Fix` / `Complete` / `Next` badges and `Tab` / `Ctrl+2` / `Ctrl+3` / `Esc` acceptance/dismissal via lock-free single-shot swallowing in `ke-input`.
- **Settings Backup Import, Starter Snippets, Recent Apps & Impact Counters:** Added capped JSON import (`import_settings_json`), 1-click starter snippets (`/date`, `/isodate`, `/time`, `/day`, `/year`, `/naira`, `/gbp`, `/eur`, `/omw`, `/ty`, `/lmk`), an opt-in 70-entry shorthand pack with batch install/remove & live search filter, RAM-only Recent Apps quick-picker, 1-click Ledger `Keep forever` promotion to Personal Dictionary, and privacy-safe live counters (`Fixes applied`, `Keystrokes saved`, `Offline words`, `0 B written to disk`).
- **British/Commonwealth English (`en-GB`), Split Words, Contextual Fixes, Ellipsis & Smart Punctuation:** Added opt-in `data/en-GB.txt` (`246` curated spellings, default on), unambiguous run-on split-word fixes (`alot`, `atleast`, `incase`, `thankyou`, etc.), space-guarded contextual real-word slip fixes (`better then`, `should of`, `away form`), `...` → `…` under Typographic symbols, opt-in smart punctuation spacing (`hello ,` → `hello,`, default off), richer snippet placeholders (`{isodate}`, `{day}`, `{year}`) backed by real local clock (`GetLocalTime` on Windows), and case-preserving lowercase snippet triggers.
- **Open Graph Social Card & GitHub Community Templates:** Added `1200×630` `site/og-card.png` (`summary_large_image`) and `.github/ISSUE_TEMPLATE/` (`bug_report.yml`, `word_pack_request.yml`, `config.yml`).
- **Living Paper & Flowing Ink Motion:** Added self-drawing `InkRibbon` SVG, staggered card rises, screen transitions, `useCountUp` rolling counters, animated Ledger strike-through, status-dot fix ripple, Pill morphs, and automatic `visibilitychange` animation pause (respecting `prefers-reduced-motion` and `forced-colors`).
- **SEO / GEO / AEO & Static Landing Site (`site/`):** Added zero-cookie GitHub Pages landing site (interactive browser preview, auto-playing cinema, JSON-LD `SoftwareApplication` + `FAQPage`, category comparison matrix, FAQ, `robots.txt`, `sitemap.xml`), `.github/workflows/pages.yml`, and root/site `llms.txt` & `llms-full.txt`.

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
