# Fail Open Always

1. **Never block or delay physical typing:** Key observation must never intercept, delay, or drop the user's physical keystrokes.
2. **Automatic fail-open on error:** Any panic, queue overflow, decision stall, or `SendInput` anomaly must immediately disable the active engine, let all input pass through untouched, and switch the tray indicator to an amber paused/warning state.
3. **Watchdog monitoring:** Monitor hook liveness (e.g., `GetLastInputInfo` vs received events) and engine latency; trip fail-open if the engine stalls.
4. **Fail closed on unknown context:** While typing itself always passes through (fail-open), *context detection* fails closed—when UI Automation cannot classify the focused element, default to `suggest-only` or `off`, never aggressive autocorrect.
