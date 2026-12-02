# ADR 0011: `ke-input` External Dependencies (`windows` and `crossbeam-queue`)

- **Status:** Accepted
- **Date:** 2026-12-01

## Context
`crates/ke-input` implements the Windows `WH_KEYBOARD_LL` hook thread, lock-free event queue, `ToUnicodeEx` key translation, and (in M2/M4) `SendInput` injection and UI Automation context checks. Project rules require written justification for any dependency added to `ke-input`.

## Decision
Allow two dependencies in `crates/ke-input`:
1. **`windows` (`0.58`, `MIT OR Apache-2.0`):** Microsoft's official generated Win32/COM bindings, scoped strictly to required Win32 foundation, security (integrity RID), COM, library-loader, threading, UI Automation/WinEvent accessibility, IME, keyboard/mouse input, shell notification state, and windowing feature flags (`Win32_Foundation`, `Win32_Security`, `Win32_System_Com`, `Win32_System_LibraryLoader`, `Win32_System_Threading`, `Win32_UI_Accessibility`, `Win32_UI_Input_Ime`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`).
2. **`crossbeam-queue` (`0.3`, `MIT OR Apache-2.0`):** Lock-free, bounded `ArrayQueue<RawKeyEvent>` pre-allocated at startup so the `WH_KEYBOARD_LL` callback enqueues raw events with zero heap allocations and zero blocking locks.

## Consequences
- Both crates carry permissive dual `MIT OR Apache-2.0` licenses approved by `deny.toml` and introduce zero networking or I/O surface.
- `crates/ke-core` and `crates/ke-store` remain untouched and free of OS bindings.
