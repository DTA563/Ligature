# Win32 Keyboard Hook Safety

In any Win32 `WH_KEYBOARD_LL` hook callback:
1. **No heap allocation** inside the callback.
2. **No blocking locks or I/O** inside the callback; copy `KBDLLHOOKSTRUCT` into a pre-allocated lock-free queue and return.
3. **Skip injected events** (`LLKHF_INJECTED`) so our own `SendInput` batches and other tools' synthetic input are never re-processed.
4. **Wrap the callback body in `std::panic::catch_unwind`**; never let a panic unwind across an FFI boundary. On panic, trip the fail-open flag.
5. **Always call `CallNextHookEx`** and keep callback execution `< 1 ms` typical (hard cap `5 ms`).
6. **Keep `panic = "unwind"`** in `[profile.release]` (never set `panic = "abort"`) so `catch_unwind` works in release builds.
7. **Always unhook** via an RAII `Drop` guard (`UnhookWindowsHookEx`) on engine disable or exit.

If you cannot guarantee all of these invariants for a change touching the hook callback, stop and ask before proceeding.
