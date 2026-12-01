# Never Store Typed Text

1. **RAM-only ≤ 32-char buffer:** Typed keystrokes may exist only in the current word buffer (maximum 32 characters) in RAM, and must be zeroised on word boundary, buffer clear, or focus change.
2. **No persistence anywhere:** Never write typed text, keystrokes, buffers, or window titles to disk, SQLite, log files, crash reports, diagnostics bundles, or telemetry.
3. **No raw keystrokes in UI/IPC:** The Tauri UI never receives raw keystrokes. Only explicit decisions/summaries may reach the opt-in, RAM-only **Ledger**, which is off by default and cleared on exit.
4. **Logs record counts/flags only:** Log entries may contain events such as `fix_applied: true` or counters, never the words before or after correction.
5. **Keep proof tests green:** Maintain automated privacy tests asserting zero file writes and zero log leaks during typing.
