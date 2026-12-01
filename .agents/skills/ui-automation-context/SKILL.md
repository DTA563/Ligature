---
name: ui-automation-context
description: Implement or update off-hot-path foreground context detection on Windows using WinEvent hooks, UI Automation (IsPassword, element type), process/integrity-level checks, IME state, and fullscreen detection.
---

# UI Automation & Context Awareness (`ke-input`)

## Goal
Determine safely and off the hot path whether Ligature should autocorrect, suggest-only, or stay paused for the currently focused control.

## Rules & Policy Matrix
| Context Signal | Detection Mechanism | Default Mode |
|---|---|---|
| Password field | UI Automation `IsPassword` property on focused element | **Always Off** |
| Terminals & consoles | Process name/window class (`WindowsTerminal`, `cmd`, `powershell`, `pwsh`, `conhost`, `wsl`, `mintty`) | **Off** |
| Code editors / IDEs | `code.exe`, `devenv.exe`, JetBrains IDEs, etc. | **Off** (user opt-in later) |
| Games / fullscreen | `SHQueryUserNotificationState` (`QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, presentation) | **Off** |
| Remote desktop / VMs | `mstsc`, VMware, VirtualBox, Parsec | **Off** |
| Password managers | Known password-manager executable deny-list | **Off** |
| Elevated window | Compare process integrity level vs foreground process | **Paused (UIPI)** |
| Active IME composition | Check IME composition state (CJK / multi-step IME) | **Off while composing** |
| Unknown element type | UIA returns ambiguous/unsupported control | **Fail closed → Suggest-only** |

## Procedure
1. **Keep UIA off the hook & engine hot paths:** Run `SetWinEventHook` (`EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_FOCUS`) and UIA COM queries on the dedicated context thread, publishing an immutable snapshot/mode to the engine thread.
2. **Clear word buffer on focus change:** Whenever the foreground HWND or focused element changes, immediately clear and zeroise the engine's word buffer.
3. **Never auto-elevate:** If the foreground process has higher integrity, emit `Status::Paused(ElevatedWindow)` and leave typing untouched.
4. **Update compatibility docs:** Verify new or changed context rules against the native Win32 context harness (`edit`, `password`, `rich-text`, `IME`) and update `docs/COMPATIBILITY.md`.
