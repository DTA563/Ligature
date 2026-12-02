# Contributing to Ligature

Thank you for helping make Ligature faster, safer, and more accurate. Before opening a pull request, please read the non-negotiable engineering and privacy rules below.

---

## 1. Non-Negotiable Invariants

1. **Zero typed-text persistence:** Never write raw keystrokes, active word buffers (`WordBuffer`), typed text, or window titles (`GetWindowTextW`) to disk, SQLite, logs, crash dumps, or diagnostics. Logs may contain only counts, flags, executable basenames, and pause reasons.
2. **Zero network activity in v1:** Never add networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`, `curl`) to `Cargo.toml` or `Cargo.lock`, never enable Tauri `http`/`shell`/`updater` plugins, and preserve `connect-src 'none'` in [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json).
3. **ADR required for `ke-input` dependencies:** Adding or changing any crate dependency or Win32 API feature in [`crates/ke-input/Cargo.toml`](crates/ke-input/Cargo.toml) requires updating [ADR 0011](docs/adr/0011-ke-input-dependencies.md) (or adding a new ADR) with written justification and ensuring `deny.toml` license compliance.
4. **Wait-free hook & fail-open discipline:**
   - Keep `WH_KEYBOARD_LL` callbacks zero-allocation, non-blocking, and wrapped in `std::panic::catch_unwind`.
   - Never use `.unwrap()` in non-test Rust (`unwrap_used = "deny"` in [`Cargo.toml`](Cargo.toml)).
   - Never request administrator elevation or `uiAccess` ([ADR 0007](docs/adr/0007-never-elevate-no-uiaccess.md)).
   - Fail closed (`SuggestOnly`) on unknown UI contexts ([ADR 0008](docs/adr/0008-fail-closed-unknown-context.md)) and never weaken password/elevation/IME/fullscreen blocks.
5. **No packers or obfuscation:** Never introduce UPX or binary packers.
6. **UI offline & accessibility discipline:** Keep zero external URLs/fonts in `ui/`, maintain `>= 4.5:1` WCAG 2.1 AA contrast (verified by `ui/src/styles/contrast.test.ts`), and render dynamic text safely in JSX (never `dangerouslySetInnerHTML`).

---

## 2. Local Verification (`/verify`)

Run the full verification suite locally before submitting a pull request:

```powershell
# 1. Build UI assets (required before Rust checks that embed ui/dist)
pnpm --dir ui install --ignore-scripts
pnpm --dir ui run typecheck
pnpm --dir ui test
pnpm --dir ui run build

# 2. Rust formatting, lints, tests & precision gates
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p ke-app --test privacy_audit
cargo run -p typesim
cargo run -p compat-harness -- --self-test
cargo run -p ke-app -- --smoke

# 3. Supply-chain & zero-network invariant
cargo deny check
cargo tree -e normal
```

Confirm `cargo tree -e normal` contains zero networking crates.

---

## 3. Pull Request Guidelines

- Keep PRs focused and well-scoped; explain **why** a change is safe for the input path and privacy model.
- Update relevant ADRs (`docs/adr/`), `docs/COMPATIBILITY.md`, or `CHANGELOG.md` (`[Unreleased]`) when behaviour changes.
- Security/privacy vulnerabilities must be reported privately via [`SECURITY.md`](SECURITY.md), never in public issues or PRs.

---

## 4. License & Code of Conduct

- All contributors are expected to follow our [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
- By submitting a contribution, you agree that your work is dual-licensed under `MIT OR Apache-2.0` (see [`LICENSE`](LICENSE)).
