# Known Issues & Windows Behaviour

This document explains expected Windows platform boundaries, current limitations in `0.1.x`, and safe verification steps.

---

## 1. Windows Defender SmartScreen ("Windows protected your PC")

Early GitHub Releases of Ligature may show a **Microsoft Defender SmartScreen** prompt until code-signing reputation and Microsoft Store MSIX distribution are established.

> [!CAUTION]
> **NEVER disable Microsoft Defender, SmartScreen permanently, or any antivirus product to run Ligature.** Real security tools are there to protect you, and disabling them is never an acceptable workaround.

### How to Verify Safely Before Running
1. Download Ligature **only** from the canonical GitHub Releases page (`https://github.com/DTA563/Ligature/releases`) or Microsoft Store (once published). Never use third-party download mirrors.
2. Download `SHA256SUMS.txt` from the same GitHub Release and verify the exact SHA-256 hash of the file on your machine:
   ```powershell
   Get-FileHash .\Ligature-0.1.0-x64-setup.exe -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```
3. **Only if the SHA-256 hash matches byte-for-byte** (and `signtool verify /pa` passes when signed): click **More info** → **Run anyway** in the SmartScreen dialog.
4. If the hash does **not** match, delete the file immediately and do not run it.

---

## 2. Windows 11 Smart App Control (SAC) & Signing Roadmap

If your Windows 11 PC has **Smart App Control** turned **On** (Evaluation/Enforcement mode), Windows blocks unsigned or low-reputation executables with no "Run anyway" button.

- **Roadmap ([ADR 0010](docs/adr/0010-distribution-and-signing.md)):** Ligature is adopting **SignPath Foundation** open-source code signing for GitHub/winget installers and **Microsoft Store (MSIX)** distribution (`packaging/msix/AppxManifest.xml`), where Microsoft Store re-signing satisfies both SmartScreen and Smart App Control cleanly.
- Until signed/Store builds are live, you can also build directly from source (see [`README.md`](README.md)).

---

## 3. Elevated / Administrator Windows (UIPI Pause)

Ligature intentionally runs as a standard user (`asInvoker`, `uiAccess="false"`, see [ADR 0007](docs/adr/0007-never-elevate-no-uiaccess.md)). Windows User Interface Privilege Isolation (UIPI) blocks standard-user processes from injecting `SendInput` edits into elevated (Run as administrator) apps.

- **Observed behaviour:** Ligature automatically pauses and reports `"Paused — this window runs as admin"` (`PauseReason::ElevatedWindow`).
- **This is by design:** Ligature will never ask for admin elevation or `uiAccess` to bypass UIPI.

---

## 4. Unknown or Custom Controls Fail Closed (`SuggestOnly`)

Electron/Chromium canvases, custom-drawn editors, and third-party controls that do not expose a standard UI Automation `Edit` or `Document` control type (or a recognized native edit window class) fail closed to **`SuggestOnly`** ([ADR 0008](docs/adr/0008-fail-closed-unknown-context.md)).

- **Observed behaviour:** Ligature will not inject synthetic backspaces automatically; if you intentionally trust a specific application, you can add a per-app rule for its executable in **Settings → Apps** (hard password/elevation/IME/fullscreen blocks remain enforced).

---

## 5. Active CJK / Multi-Step IME Auto-Pause

When a Windows Input Method Editor (such as Chinese, Japanese, or Korean IME composition) is active (`ImmGetCompositionStringW` / `IMC_GETOPENSTATUS` + `IME_CMODE_NATIVE`), Ligature automatically pauses (`PauseReason::ActiveIme`) so synthetic backspaces never interfere with candidate selection.

---

## 6. WebView2 Evergreen Runtime on Windows 10 (22H2+)

- **Windows 11:** Microsoft Edge WebView2 Evergreen Runtime is pre-installed.
- **Windows 10 (22H2+):** Because Ligature's offline installer skips network downloads (`webviewInstallMode: "skip"` in [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json)), the Settings and Pill windows require the **Microsoft Edge WebView2 Evergreen Runtime** to be present on the system.
- If WebView2 is missing on Windows 10, install Microsoft's official WebView2 Evergreen Runtime or launch Ligature in headless tray mode (`ke-app.exe --tray-only`).

---

## 7. Built-In Safety Deny-Lists

By default (`AppMode::Off`), Ligature disables itself in:
- Terminals & shells (`windowsterminal.exe`, `cmd.exe`, `powershell.exe`, `pwsh.exe`, `wsl.exe`, etc.)
- Code editors & IDEs (`code.exe`, `devenv.exe`, `notepad++.exe`, JetBrains IDEs, etc.)
- Password managers (`1password.exe`, `bitwarden.exe`, `keepassxc.exe`, `lastpass.exe`, etc.)
- Remote desktop & VM viewers (`mstsc.exe`, `vmware.exe`, `virtualbox.exe`, `parsec.exe`, etc.)
- Exclusive fullscreen / presentation apps (`SHQueryUserNotificationState`)

See [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) for the full compatibility matrix and verified checks.
