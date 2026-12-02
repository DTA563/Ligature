# ADR 0011: `ke-input` External Dependencies (`windows` and `crossbeam-queue`)

- **Status:** Accepted
- **Date:** 2026-12-02 (updated for M5 caret/DPI positioning)

## Context
`crates/ke-input` implements the Windows `WH_KEYBOARD_LL` hook thread, lock-free event queue, `ToUnicodeEx` key translation, `SendInput` injection, UI Automation context checks, and (in M5) caret anchor resolution (`GetGUIThreadInfo`, `MonitorFromPoint`, `GetMonitorInfoW`, `GetDpiForWindow`). Project rules require written justification for any dependency added to `ke-input`.

## Decision
Allow two dependencies in `crates/ke-input`:
1. **`windows` (`0.58`, `MIT OR Apache-2.0`):** Microsoft's official generated Win32/COM bindings, scoped strictly to required Win32 foundation, GDI monitor/client-rect helpers, security (integrity RID), COM, library-loader, threading, UI Automation/WinEvent accessibility, DPI scaling, IME, keyboard/mouse input, shell notification state, and windowing feature flags (`Win32_Foundation`, `Win32_Graphics_Gdi`, `Win32_Security`, `Win32_System_Com`, `Win32_System_LibraryLoader`, `Win32_System_Threading`, `Win32_UI_Accessibility`, `Win32_UI_HiDpi`, `Win32_UI_Input_Ime`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`). M5 added `Win32_Graphics_Gdi` and `Win32_UI_HiDpi` specifically for `MonitorFromPoint`, `GetMonitorInfoW`, `ClientToScreen`, and `GetDpiForWindow`.
2. **`crossbeam-queue` (`0.3`, `MIT OR Apache-2.0`):** Lock-free, bounded `ArrayQueue<RawKeyEvent>` pre-allocated at startup so the `WH_KEYBOARD_LL` callback enqueues raw events with zero heap allocations and zero blocking locks.

In `crates/ke-app`, M5 also introduces `serde` (`1`, `derive` feature) and `serde_json` (`1`) (`MIT OR Apache-2.0`) for typed IPC DTO serialization (`AppController`); neither adds any networking or HTTP client crates.

## Consequences
- All allow-listed crates carry permissive dual `MIT OR Apache-2.0` licenses approved by `deny.toml` and introduce zero networking or external I/O surface (`cargo tree -e normal` contains zero HTTP/WebSocket crates).
- `crates/ke-core` and `crates/ke-store` remain free of OS bindings.
