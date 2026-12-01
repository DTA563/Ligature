# ADR 0011: `ke-input` External Dependencies (`windows` and `crossbeam-queue`)

- **Status:** Accepted
- **Date:** 2026-12-01

## Context
`crates/ke-input` implements the Windows `WH_KEYBOARD_LL` hook thread, lock-free event queue, `ToUnicodeEx` key translation, and (in M2/M4) `SendInput` injection and UI Automation context checks. Project rules require written justification for any dependency added to `ke-input`.

## Decision
Allow two dependencies in `crates/ke-input`:
1. **`windows` (`0.58`, `MIT OR Apache-2.0`):** Microsoft's official generated Win32/COM bindings, scoped strictly to required Win32 input, threading, library-loader, and windowing feature flags.
2. **`crossbeam-queue` (`0.3`, `MIT OR Apache-2.0`):** Lock-free, bounded `ArrayQueue<RawKeyEvent>` pre-allocated at startup so the `WH_KEYBOARD_LL` callback enqueues raw events with zero heap allocations and zero blocking locks.

## Consequences
- Both crates carry permissive dual `MIT OR Apache-2.0` licenses approved by `deny.toml` and introduce zero networking or I/O surface.
- `crates/ke-core` and `crates/ke-store` remain untouched and free of OS bindings.
