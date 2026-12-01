# Ligature — UX Flows

1. **First run (~60 s):** Plain-language consent card explaining what Ligature reads and never stores, followed by an in-app **Test field**, strength preset (`Gentle` / `Standard` / `Eager`), language pack selection (`en-NG` default), and global toggle (`Ctrl+Alt+P` pause hotkey).
2. **Everyday typing:** Corrections apply quietly at word boundaries (`~30 ms`). In suggest-only mode, the Pill shows one candidate (`Tab` accepts only while visible; `Esc` or 2 s idle dismisses).
3. **Instant undo & learning:** Pressing `Backspace` immediately after a fix restores the original word and records a "never correct" entry for that app.
4. **Blocked & unknown contexts:** Tray icon and tooltip state exact pause reasons (password field, terminal, elevated window, fullscreen game); unknown apps default to `suggest-only`.
5. **Per-app rules & dictionary:** Searchable app mode overrides (`Off` / `Suggest` / `Autocorrect`), personal word list, plain-text snippet editor (`{date}`, `{time}`, `{clipboard}`), and optional Yoruba/Igbo diacritic helpers.
6. **Privacy & recovery:** Live `"0 characters stored"` indicator, opt-in RAM-only Ledger toggle, one-click `Forget everything`, and automatic fail-open pause if typing latency spikes.
