# Privacy Policy & Offline Proof

Ligature is built on one simple rule: **your typing stays on your keyboard and in your RAM—never on disk and never on a network.**

---

## 1. What Ligature Can See (and For How Long)

To fix typos or expand a snippet at a word boundary, Ligature translates physical key-down events via `ToUnicodeEx` into a fixed-capacity, RAM-only [`WordBuffer`](crates/ke-core/src/lib.rs) capped at **32 Unicode characters** (`MAX_BUFFER_CHARS = 32`).

That active word buffer is **cleared and explicitly zeroised** (overwritten with `'\0'` + `compiler_fence(Ordering::SeqCst)`) as soon as any of the following happens:
- You press a word boundary (`Space`, `Enter`, `Tab`) and the word is evaluated
- You press a shortcut modifier (`Ctrl`, `Alt`, or `Win`), `Escape`, or a navigation key (arrows, `Home`, `End`, `PgUp`, `PgDn`)
- Focus moves to a different window or control (`KeyCode::FocusLost`)
- The token exceeds 32 characters
- The engine drops on exit

---

## 2. What Ligature Does With It

At a word boundary in an allowed text field:
1. `ke-core` checks the buffered word in RAM against embedded offline frequency dictionaries ([`data/en.txt`](data/en.txt), [`data/en-NG.txt`](data/en-NG.txt), [`data/pcm.txt`](data/pcm.txt)) and your local personal words/snippets.
2. If autocorrect applies, `ke-input` sends one atomic `SendInput` batch (`Backspace × N` + `KEYEVENTF_UNICODE` replacement + boundary character), tagged so Ligature ignores its own synthetic keystrokes.
3. If the window is in `SuggestOnly` mode (including any unknown control), Ligature never alters your text—it can only display an optional non-focus-stealing Pill suggestion.

---

## 3. What Ligature Never Does

- **Zero typed-text persistence:** Raw keystrokes, active word buffers, and typed sentences are **never** written to disk, SQLite, log files, crash dumps, or diagnostics bundles. Logs record only aggregate counters, executable basenames, and pause reasons.
- **Zero window-title capture:** Ligature never calls `GetWindowTextW` / `GetWindowTextA` and never reads or stores window titles or document names.
- **Zero network activity in v1:** Ligature v1 has **zero** networking crates in `Cargo.toml`/`Cargo.lock`, **zero** Tauri `http`/`shell`/`updater` plugins, and enforces `connect-src 'none'` in [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json). There is no telemetry, analytics, crash reporting, or background update polling.
- **Automatic `Off` in sensitive & specialized contexts (`crates/ke-input/src/policy.rs` & `windows/context.rs`):**
  - **Password fields** (`UIA_IsPassword`, Win32 `ES_PASSWORD`, `EM_GETPASSWORDCHAR != 0`) — **non-overridable `Off`**
  - **Elevated / Administrator windows** (higher integrity level / UIPI) — **non-overridable `Off`** (`Paused — this window runs as admin`)
  - **Active IME compositions** (CJK / multi-step IME) — **non-overridable `Off`**
  - **Fullscreen apps / games / presentation mode** (`SHQueryUserNotificationState`) — **non-overridable `Off`**
  - **Built-in deny-lists (`Off` by default):** terminals (`windowsterminal.exe`, `cmd.exe`, `powershell.exe`, `pwsh.exe`, etc.), IDEs/code editors (`code.exe`, `devenv.exe`, etc.), password managers (`1password.exe`, `bitwarden.exe`, `keepassxc.exe`, etc.), and remote-desktop/VM clients (`mstsc.exe`, `vmware.exe`, etc.).
- **Fail-closed on unknown controls:** Any control that is not confirmed editable defaults to `SuggestOnly` with zero synthetic `SendInput` edits (see [ADR 0008](docs/adr/0008-fail-closed-unknown-context.md)).
- **`{clipboard}` snippet safety:** The `{clipboard}` snippet variable is expanded **only** when you explicitly type its configured trigger, is never shown in passive suggestions, and is blocked in password contexts ([`crates/ke-core/src/rules.rs`](crates/ke-core/src/rules.rs)).

---

## 4. What Is Stored Locally (and Why)

When local persistence is enabled, [`crates/ke-store/src/sqlite.rs`](crates/ke-store/src/sqlite.rs) stores **only** explicit configuration in `%LOCALAPPDATA%\Ligature\data.db`:

| SQLite Table | Stored Data | Never Stored |
|---|---|---|
| `setting` | Strength preset, toggles, theme, hotkey | Typed text or keystroke history |
| `app_rule` | Executable basename (`notepad.exe`) + mode | Window titles or URLs |
| `user_word` | Words you explicitly added to your dictionary | Anything typed outside explicit adds |
| `snippet` | Snippet trigger, body, `allow_vars` flag | Expanded clipboard contents |
| `never_correct` | Words you told Ligature to leave alone | Surrounding sentences |

Clicking **Forget everything** (`wipe_everything`) deletes all rows from all five tables immediately.

---

## 5. Opt-In RAM-Only Ledger

The **Ledger** ([`crates/ke-app/src/ledger.rs`](crates/ke-app/src/ledger.rs)) shows recent word-level decisions (`Fixed` or `Kept`) so you can inspect or undo a correction:
- **Off by default** (`enabled = false`); while off, `Ledger::record` discards and overwrites inputs immediately.
- **Bounded in RAM:** holds at most **50 entries** (`MAX_LEDGER_ENTRIES = 50`).
- **Zeroised on disable or exit:** disabling the Ledger or exiting Ligature (`Drop`) overwrites every string in memory with `'\0'` and clears the queue. Nothing in the Ledger is ever written to SQLite, files, or logs.

---

## 6. How to Verify Every Claim Independently

You do not have to take our word for it—verify Ligature yourself:

1. **Unplug / disable Wi-Fi:** Turn off Wi-Fi and Ethernet. Ligature's autocorrect, snippets, Settings UI, and Pill continue working identically because all dictionaries and fonts are embedded locally.
2. **Watch Windows Resource Monitor:** Open `resmon.exe` → **Network**, filter by `ke-app.exe` while typing and using Settings. Confirm **0 network activity** and **0 TCP/UDP connections**.
3. **Audit dependencies for zero networking crates:**
   ```powershell
   cargo tree -e normal
   cargo deny check
   ```
   [`deny.toml`](deny.toml) explicitly bans `reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`, and `curl`.
4. **Read the entire input layer:** All OS keyboard hook, injection, queue, policy, caret, and UI Automation code lives in [`crates/ke-input/src`](crates/ke-input/src) — **12 Rust files totaling 3,453 lines** (including unit tests and comments), with the Win32 `WH_KEYBOARD_LL` callback file [`crates/ke-input/src/windows/hook.rs`](crates/ke-input/src/windows/hook.rs) at **203 lines**. Inspect [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json) (`connect-src 'none'`) and [`crates/ke-app/capabilities/default.json`](crates/ke-app/capabilities/default.json) as well.
5. **Run the automated privacy & compatibility tests:**
   ```powershell
   cargo test -p ke-app --test privacy_audit
   cargo test --workspace
   cargo run -p compat-harness -- --self-test
   ```
6. **Verify downloaded release binaries:** Compare the SHA-256 hash of any downloaded installer or executable against `SHA256SUMS.txt` published on the GitHub Release:
   ```powershell
   Get-FileHash .\Ligature-0.1.0-x64-setup.exe -Algorithm SHA256
   ```
