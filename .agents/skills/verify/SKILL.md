---
name: verify
description: Run the full Ligature verification pipeline across Rust formatting, Clippy, workspace tests, cargo-deny, banned network crate checks, typesim fixtures, and UI typecheck/lint/Vitest/Playwright tests.
---

# Verify Pipeline (`/verify`)

## Goal
Run the complete local CI-equivalent quality, security, and UI verification suite before committing.

## Steps
1. **Rust formatting & lints:**
   - `cargo fmt --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
2. **Rust tests & TypeSim:**
   - `cargo test --workspace`
   - Run `typesim` fixture replay suite (if separate binary/target, `cargo run -p typesim`).
3. **Supply-chain & offline invariant:**
   - `cargo deny check`
   - Check `cargo tree -e normal` for banned networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`); fail immediately if any appear.
4. **UI checks (inside `ui/` when present):**
   - Typecheck (`npm run typecheck` or `tsc --noEmit`)
   - Lint (`npm run lint`)
   - Unit tests (`npm test` / Vitest)
   - Playwright visual & accessibility tests against Vite with `VITE_MOCK_IPC=1`.

## Reporting
Summarize exact pass/fail results for each gate; never mark verification complete if any gate was skipped or failed.
