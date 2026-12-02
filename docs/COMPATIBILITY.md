# Ligature Windows Compatibility Matrix

Updated: 2026-12-02

Status legend (`Planning/08-testing-ci-and-technical-docs.md` §2):
- **`Works`**: Autocorrect (`SendInput` batch) and context detection verified cleanly.
- **`Suggest-only`**: Engine stays non-destructive (fails closed on unknown controls or falls back on partial `SendInput`).
- **`Disabled`**: Intentionally `AppMode::Off` by built-in safety rules or deny-lists (`PasswordField`, `ElevatedWindow`, `ActiveIme`, `FullscreenApp`, `DeniedApp`).
- **`Broken`**: Known compatibility defect requiring investigation.

---

## 1. Native Win32 Compatibility Harness (`tools/compat-harness --self-test`)

Verified automatically on **2026-12-02** via `cargo run -p compat-harness -- --self-test` using real off-hot-path UI Automation (`IUIAutomation`) and Win32 probes:

| Control / Context Probe | Detection Signal | Resolved Mode | Status | Observed Behavior (2026-12-02) |
|---|---|---|---|---|
| Standard `Edit` | `ElementKind::Editable`, `!is_password` | `Autocorrect` | **`Works`** | `"teh "` resolves to `EditPlan { delete_n: 4, insert_text: "the " }`. |
| Password `Edit` (`ES_PASSWORD` / UIA `IsPassword`) | `is_password == true` | `Off` (`PasswordField`) | **`Disabled`** | Zero replacements even if an explicit `Autocorrect` app rule exists. |
| RichEdit (`RICHEDIT50W`) | `ElementKind::Document`, `!is_password` | `Autocorrect` | **`Works`** | Multi-line `RICHEDIT50W` exposes UIA `Document` and resolves `"teh "` cleanly. |
| Unknown Custom Control (`LigatureUnknownControl`) | `ElementKind::Unknown` | `SuggestOnly` | **`Suggest-only`** | Fails closed to `EngineDecision::Suggest("the")`; zero synthetic input. |
| Active IME Composition | `is_ime_composing == true` | `Off` (`ActiveIme`) | **`Disabled`** | Suppressed while IME composition/native mode is active. |
| Elevated Window (higher integrity / UIPI) | `is_elevated == true` | `Off` (`ElevatedWindow`) | **`Disabled`** | Reported as `Paused (Elevated window)`; never auto-elevates. |
| Exclusive Fullscreen / Presentation Mode | `SHQueryUserNotificationState` (`QUNS_BUSY` / D3D fullscreen) | `Off` (`FullscreenApp`) | **`Disabled`** | Automatically suppressed during fullscreen apps/games. |
| Terminals / IDEs / Password Managers / RDP | Built-in executable & class deny-lists | `Off` (`DeniedApp`) | **`Disabled`** | `windowsterminal.exe`, `code.exe`, `1password.exe`, `mstsc.exe` off by default. |

---

## 2. Target Application & Environment Matrix

> **Note:** Entries marked *Pending M5/M6 desktop QA* reflect M4 policy enforcement verified via `ke-input::policy` and `compat-harness`; full manual desktop sign-off across external third-party apps is scheduled once the M5 UI overlay/Settings shell is integrated.

| Application / Scenario | Expected / Default Mode | Current Status | Notes |
|---|---|---|---|
| **Notepad (Win 10 / Win 11)** | `Autocorrect` (on editable control) | **`Works`** *(M2 live + M4 policy)* | Standard `Edit` / `RichEditD2DPT` mapped to `ElementKind::Editable`. |
| **Elevated Notepad (Admin)** | `Off` (`ElevatedWindow`) | **`Disabled`** *(policy verified; desktop QA pending)* | Integrity-level check pauses Ligature (`UIPI`). |
| **Microsoft Word** | `Autocorrect` / `Document` | Pending M5/M6 desktop QA | UIA `Document` maps to `ElementKind::Document`. |
| **Chrome / Edge (standard input & `contenteditable`)** | `Autocorrect` / `SuggestOnly` | Pending M5/M6 desktop QA | `ToUnicodeEx` + `SendInput` verified in M2; UIA element coverage varies by site. |
| **Chrome / Edge (password `<input type="password">`)** | `Off` (`PasswordField`) | **`Disabled`** *(policy & UIA check; browser QA pending)* | UIA `IsPassword` enforces non-overridable `Off`. |
| **Slack / Discord / Teams** | Fail-closed `SuggestOnly` unless UIA Edit/Doc | Pending M5/M6 desktop QA | Chromium/Electron controls fail closed when UIA type is ambiguous. |
| **WhatsApp Desktop** | Fail-closed / `Edit` | Pending M5/M6 desktop QA | Subject to UIA element classification & M5 pill testing. |
| **VS Code (`code.exe`)** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Disabled by `DENIED_IDES`; user opt-in possible via per-app rules. |
| **Windows Terminal / `cmd` / `powershell` / `pwsh`** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by both exe deny-list and console window classes. |
| **1Password / Bitwarden / KeePassXC / LastPass** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by `DENIED_PASSWORD_MANAGERS`. |
| **Remote Desktop (`mstsc.exe`) / VMware / VirtualBox / Parsec** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by `DENIED_REMOTE_AND_VM`. |
| **Fullscreen Game / Presentation** | `Off` (`FullscreenApp`) | **`Disabled`** *(policy verified; game QA pending)* | Detected via `SHQueryUserNotificationState`. |
| **Active CJK / Multi-step IME** | `Off` (`ActiveIme`) | **`Disabled`** *(policy verified; IME QA pending)* | Detected via `ImmGetContext` / `ImmGetDefaultIMEWnd`. |
| **Layouts (UK / US / Nigerian AltGr habits)** | `Autocorrect` (with AltGr pass-through) | Pending M5/M6 desktop QA | `ToUnicodeEx` M1 translator passes `wFlags = 0x04` and preserves `AltGr` state. |
| **DPI (100% / 150% / 200%) & Multi-monitor** | N/A (UI overlay & caret positioning) | Pending M5 | Scheduled with Tauri Settings & Pill overlay in Milestone M5. |
| **High Contrast & Narrator** | Accessible Settings & status | Pending M5 | Scheduled with Paper & Ink accessibility pass in Milestone M5. |
