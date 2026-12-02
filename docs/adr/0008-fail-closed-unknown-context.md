# ADR 0008: Fail-Closed (`SuggestOnly`) on Unknown Contexts & Hard Safety Gates

- **Status:** Accepted
- **Date:** 2026-12-02

## Context
Ligature uses a system-wide `WH_KEYBOARD_LL` observer and `SendInput` batch replacement across Windows applications. Many Chromium/Electron apps, custom canvases, and game overlays expose partial or ambiguous UI Automation (`IUIAutomation`) metadata, while password fields, elevated windows, active IME compositions, fullscreen games, terminals, and IDEs can either expose sensitive input or misbehave when synthetic backspaces are injected.

## Decision
Implement an off-hot-path context pipeline (`crates/ke-input/src/windows/context.rs` + `crates/ke-input/src/policy.rs`) that resolves foreground context strictly off the hook thread using the following precedence:

1. **Non-overridable hard blocks (`AppMode::Off`):**
   - Password controls (`UIA_IsPassword`, Win32 `ES_PASSWORD`, or `EM_GETPASSWORDCHAR != 0`)
   - Elevated foreground processes (higher integrity SID or `E_ACCESSDENIED` when querying process token)
   - Active IME composition (`ImmGetCompositionStringW` / `IMC_GETOPENSTATUS` + `IME_CMODE_NATIVE`)
   - Fullscreen / presentation sessions (`SHQueryUserNotificationState`)
   Per-app user overrides cannot bypass Priority 1 blocks.
2. **Explicit persisted `app_rule` overrides (`ke-store`):** Users can turn off, keep suggest-only, or opt an app into autocorrect by executable basename (`notepad.exe`, never window titles).
3. **Built-in deny-lists (`AppMode::Off` by default):** Terminals/consoles, IDEs/code editors, password managers, and remote-desktop/VM clients.
4. **Fail-closed unknown fallback (`AppMode::SuggestOnly`):** Controls whose UIA `CurrentControlType` is neither `Edit` nor `Document` (and not a recognized native edit class) default to `SuggestOnly` with zero `SendInput` mutations until explicitly promoted.
5. **Focus-change zeroisation:** Top-level foreground (`EVENT_SYSTEM_FOREGROUND`) or child focus (`EVENT_OBJECT_FOCUS`) changes emit `KeyCode::FocusLost` to clear and zeroise `ke-core`'s 32-character RAM buffer immediately.

## Consequences
- Custom UI frameworks never receive unexpected synthetic backspaces unless the user opts that executable in.
- The native Win32 compatibility harness (`tools/compat-harness --self-test`) continuously verifies `Edit`, `ES_PASSWORD`, `RICHEDIT50W`, custom unknown controls, IME, elevation, fullscreen, and deny-lists in CI.
