# ADR 0001: Rust Workspace and Tauri 2 Desktop Shell

- **Status:** Accepted
- **Date:** 2026-12-01

## Context
Ligature requires predictable sub-millisecond keyboard hook processing, low resident memory (`< 35 MB` for the background engine), strict memory safety for input handling, and a modern Windows UI for Settings and onboarding.

## Decision
Use a Cargo workspace (`ke-core`, `ke-input`, `ke-store`, `ke-app`, `tools/typesim`) paired with Tauri 2 and a React + TypeScript frontend (`ui/`). Isolate pure typing decision logic in `ke-core` with zero OS dependencies so it can be tested deterministically via `typesim`.

## Consequences
- Background hook/engine threads stay small in native Rust without keeping WebView2 loaded when Settings is closed.
- Strict separation lets us swap or add `InputBackend` implementations in `ke-input` later without modifying `ke-core`.
