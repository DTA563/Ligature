# ADR 0007: Standard User (`asInvoker`) — Never Elevate or Use `uiAccess`

- **Status:** Accepted
- **Date:** 2026-12-02

## Context
Windows User Interface Privilege Isolation (UIPI) blocks a standard-integrity process from sending synthetic `SendInput` events to an elevated (administrator) window. Some system-wide input utilities work around UIPI by requesting `requireAdministrator` or `uiAccess="true"` in their application manifest. However, elevating a global keyboard hook increases the blast radius of any bug, triggers constant UAC prompts or requires installing under secure system directories with specialized signing certificates, and undermines user trust.

## Decision
Run Ligature strictly as a standard user (`requestedExecutionLevel level="asInvoker" uiAccess="false"` in `crates/ke-app/app.manifest` and `runFullTrust` / standard user installation in `packaging/msix/AppxManifest.xml` and NSIS `currentUser` mode). Never request administrator privileges, never install Windows services or kernel drivers, and never attempt to bypass UIPI.

When the foreground process runs at a higher integrity level than Ligature (detected in `crates/ke-input/src/windows/context.rs` via `OpenProcessToken` / `TokenIntegrityLevel` or `E_ACCESSDENIED`), `ke-input::policy` enforces a non-overridable `AppMode::Off` with `PauseReason::ElevatedWindow`, surfaced honestly in the UI and tray as `"Paused — this window runs as admin"`.

## Consequences
- Installation, updates, and daily operation require zero admin elevation or UAC prompts.
- Ligature intentionally does not autocorrect or show suggestions inside elevated administrator windows; this boundary is documented in [`KNOWN_ISSUES.md`](../../KNOWN_ISSUES.md) and [`docs/THREAT_MODEL.md`](../THREAT_MODEL.md).
- Eliminates privilege-escalation risk from the input hook and satisfies Microsoft Store / SignPath least-privilege expectations.
