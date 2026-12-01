---
name: win32-keyboard-hooks
description: Implement or modify the WH_KEYBOARD_LL hook, Win32 message loop, LLKHF_INJECTED filtering, ToUnicodeEx key translation, SendInput atomic batches, UIPI handling, and watchdog for Windows in ke-input.
---

# Win32 Keyboard Hooks (`ke-input`)

## Goal
Observe physical keystrokes with `< 1 ms` callback latency (hard cap `5 ms`), never block input, never unwind panics across FFI, and inject edits atomically.

## Procedure
1. **Dedicated hook thread with message loop:**
   - Install `WH_KEYBOARD_LL` on a dedicated thread running a standard Win32 `GetMessageW` / `TranslateMessage` / `DispatchMessageW` loop.
   - Wrap hook lifecycle in an RAII `Drop` guard calling `UnhookWindowsHookEx`.
2. **Ultra-minimal callback (`LowLevelKeyboardProc`):**
   - Wrap the entire body in `std::panic::catch_unwind`; on panic, trip the fail-open atomic flag and call `CallNextHookEx`.
   - Ignore events with `LLKHF_INJECTED` (and verify magic `dwExtraInfo` on our own batches).
   - Copy the `KBDLLHOOKSTRUCT` (key code, scan code, flags, timestamp, sequence) into a pre-allocated lock-free ring/queue.
   - Zero heap allocations, zero blocking mutexes, zero file/console I/O inside the callback.
   - Always call `CallNextHookEx`.
3. **Engine-thread translation & injection:**
   - Translate virtual keys to Unicode on the engine thread via `ToUnicodeEx` using the foreground window's keyboard layout (preserving dead keys, Shift, and AltGr).
   - Clear the word buffer on modifier chords (`Ctrl`/`Alt`/`Win`), navigation keys, focus changes, or `GetAsyncKeyState(VK_LBUTTON)` mouse clicks at word boundaries.
   - Check sequence numbers before injecting so edits are aborted if the user typed another key after the boundary.
   - Inject edits via a **single** `SendInput` call containing `Backspace × (word_len + 1)` + `KEYEVENTF_UNICODE` replacement chars + boundary char, tagged with our magic `dwExtraInfo`.
   - If `SendInput` returns fewer events than requested, mark the current app as unreliable and fall back to `suggest-only`.
4. **Watchdog & fail-open:**
   - Detect hook unhooking or stalls (`GetLastInputInfo` vs received events / queue latency) and fail open (disable engine, amber tray icon).
   - Register the global pause hotkey (`Ctrl+Alt+P` default) via `RegisterHotKey` independently of the hook.
   - Respect UIPI: never attempt to inject into elevated windows.

## Verification
- Run `typesim` fixtures and a 10,000-event/sec hook stress test asserting `p99` callback duration `< 1 ms`.
- Confirm `[profile.release]` does **not** set `panic = "abort"`.
- Document every `unsafe` block and any crate dependency in `ke-input`.
