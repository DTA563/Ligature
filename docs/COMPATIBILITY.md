# Ligature Windows Compatibility Matrix

Updated: 2026-12-02

Status legend:
- **`Works`**: Autocorrect (`SendInput` batch), UI behaviour, or context detection verified cleanly.
- **`Suggest-only`**: Engine stays non-destructive (fails closed on unknown controls or falls back on partial `SendInput`).
- **`Disabled`**: Intentionally `AppMode::Off` by built-in safety rules or deny-lists (`PasswordField`, `ElevatedWindow`, `ActiveIme`, `FullscreenApp`, `DeniedApp`).
- **`Broken`**: Known compatibility defect requiring investigation.

---

## 1. Native Win32 Compatibility Harness (`tools/compat-harness --self-test`)

Verified automatically on **2026-12-02** via `cargo run -p compat-harness -- --self-test` (**8/8 checks passing**) using real off-hot-path UI Automation (`IUIAutomation`) and Win32 probes:

| Control / Context Probe | Detection Signal | Resolved Mode | Status | Observed Behavior (2026-12-02) |
|---|---|---|---|---|
| Standard `Edit` | `ElementKind::Editable`, `!is_password` | `Autocorrect` | **`Works`** | `"teh "` resolves to `EditPlan { delete_n: 4, insert_text: "the " }`. |
| Password `Edit` (`ES_PASSWORD` / UIA `IsPassword`) | `is_password == true` | `Off` (`PasswordField`) | **`Disabled`** | Zero replacements even if an explicit `Autocorrect` app rule exists. |
| RichEdit (`RICHEDIT50W`) | `ElementKind::Document`, `!is_password` | `Autocorrect` | **`Works`** | Multi-line `RICHEDIT50W` exposes UIA `Document` and resolves `"teh "` cleanly. |
| Unknown Custom Control (`LigatureUnknownControl`) | `ElementKind::Unknown` | `SuggestOnly` | **`Suggest-only`** | Fails closed to `EngineDecision::Suggest("the")`; zero synthetic input. |
| Active IME Composition | `is_ime_composing == true` | `Off` (`ActiveIme`) | **`Disabled`** | Suppressed while IME composition/native mode is active. |
| Elevated Window (higher integrity / UIPI) | `is_elevated == true` | `Off` (`ElevatedWindow`) | **`Disabled`** | Reported as `Paused — this window runs as admin`; never auto-elevates. |
| Exclusive Fullscreen / Presentation Mode | `SHQueryUserNotificationState` (`QUNS_BUSY` / D3D fullscreen) | `Off` (`FullscreenApp`) | **`Disabled`** | Automatically suppressed during fullscreen apps/games. |
| Terminals / IDEs / Password Managers / RDP | Built-in executable & class deny-lists | `Off` (`DeniedApp`) | **`Disabled`** | `windowsterminal.exe`, `code.exe`, `1password.exe`, `mstsc.exe` off by default. |

---

## 2. DPI, Multi-Monitor, Accessibility & Contrast Verification (M5 / M6)

| Capability | Verification Method | Status | Notes |
|---|---|---|---|
| **DPI Scaling (100% / 150% / 200%) & Multi-Monitor Clamping** | `ke-input::caret::clamp_pill_to_work_area` unit tests + `ke-input::windows::caret::resolve_pill_placement` + `PerMonitorV2` manifest | **`Works`** *(unit-verified; multi-monitor desktop QA is a human release-gate check)* | Handles 100/150/200% DPI scaling, negative secondary-monitor coordinates, bottom-edge flip-above placement, and `GetGUIThreadInfo` → `GetWindowRect` fallback. |
| **WCAG 2.1 AA Contrast (`>= 4.5:1`)** | `ui/src/styles/contrast.test.ts` + Playwright visual matrix (`?view=contrast`) | **`Works`** | Light/dark solid surfaces and 86% glass Pill over `#FFFFFF`, `#000000`, and noisy backdrops all pass `>= 4.5:1` (`--ink` / `--ink-2` only; zero `--ink-3`). See [`docs/ACCESSIBILITY.md`](ACCESSIBILITY.md). |
| **Windows High Contrast (`forced-colors: active`)** | Playwright `forced-colors` verification + `ui/src/styles/tokens.css` | **`Works`** *(UI/Playwright verified; Narrator live desktop QA is a human release-gate check)* | Glass surfaces fall back to solid `Canvas` / `CanvasText` / `ButtonFace` / `Highlight` with `backdrop-filter: none`. |
| **Reduced Motion & Screen-Reader Live Region** | Playwright `prefers-reduced-motion: reduce` + Pill ARIA tests | **`Works`** | `animation: none` under reduced motion; `Pill` uses `aria-live="polite"` only in suggest mode (`aria-live="off"` otherwise). |

---

## 3. Target Application & Environment Matrix

> [!NOTE]
> Automated policy (`ke-input::policy`), `compat-harness --self-test` (8/8), and UI/Playwright (`VITE_MOCK_IPC=1`) checks are verified in CI. Full manual desktop QA across external third-party applications and clean Win 10 (22H2+) / Win 11 VM install/uninstall verification remain **mandatory human release-gate checks** before signing or publishing (see [`docs/RELEASING.md`](RELEASING.md)).

| Application / Scenario | Expected / Default Mode | Current Status | Notes |
|---|---|---|---|
| **Notepad (Win 10 / Win 11)** | `Autocorrect` (on editable control) | **`Works`** *(M2 live + M4 policy; clean-VM release gate)* | Standard `Edit` / `RichEditD2DPT` mapped to `ElementKind::Editable`. |
| **Elevated Notepad (Admin)** | `Off` (`ElevatedWindow`) | **`Disabled`** *(policy verified; human release-gate QA)* | Integrity-level check pauses Ligature (`UIPI`). |
| **Microsoft Word** | `Autocorrect` / `Document` | Human release-gate QA pending | UIA `Document` maps to `ElementKind::Document`. |
| **Chrome / Edge (standard input & `contenteditable`)** | `Autocorrect` / `SuggestOnly` | Human release-gate QA pending | `ToUnicodeEx` + `SendInput` verified in M2; UIA element coverage varies by site. |
| **Chrome / Edge (password `<input type="password">`)** | `Off` (`PasswordField`) | **`Disabled`** *(policy & UIA check; human release-gate QA)* | UIA `IsPassword` enforces non-overridable `Off`. |
| **Slack / Discord / Teams** | Fail-closed `SuggestOnly` unless UIA Edit/Doc | Human release-gate QA pending | Chromium/Electron controls fail closed when UIA type is ambiguous. |
| **WhatsApp Desktop** | Fail-closed / `Edit` | Human release-gate QA pending | Subject to UIA element classification & live Pill testing. |
| **VS Code (`code.exe`)** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Disabled by `DENIED_IDES`; user opt-in possible via per-app rules. |
| **Windows Terminal / `cmd` / `powershell` / `pwsh`** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by both exe deny-list and console window classes. |
| **1Password / Bitwarden / KeePassXC / LastPass** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by `DENIED_PASSWORD_MANAGERS`. |
| **Remote Desktop (`mstsc.exe`) / VMware / VirtualBox / Parsec** | `Off` (`DeniedApp`) | **`Disabled`** *(policy verified)* | Blocked by `DENIED_REMOTE_AND_VM`. |
| **Fullscreen Game / Presentation** | `Off` (`FullscreenApp`) | **`Disabled`** *(policy verified; human release-gate QA)* | Detected via `SHQueryUserNotificationState`. |
| **Active CJK / Multi-Step IME** | `Off` (`ActiveIme`) | **`Disabled`** *(policy verified; human release-gate QA)* | Detected via `ImmGetContext` / `ImmGetDefaultIMEWnd`. |
| **Layouts (UK / US / Nigerian AltGr habits)** | `Autocorrect` (with AltGr pass-through) | Human release-gate QA pending | `ToUnicodeEx` translator passes `wFlags = 0x04` and preserves `AltGr` state. |
| **Clean VM Install / Uninstall (Win 10 22H2+ & Win 11)** | `asInvoker` `currentUser` install; WebView2 Evergreen | Human release-gate QA pending | Verified without admin elevation per [`docs/RELEASING.md`](RELEASING.md) §6. |
