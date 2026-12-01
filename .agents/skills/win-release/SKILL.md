---
name: win-release
description: Prepare, package, sign, scan, verify, and document a Windows release of Ligature (MSIX, NSIS, SignPath, GitHub Releases, winget, VirusTotal, and AV false-positive handling).
---

# Windows Release & Distribution

## Goal
Ship transparent, reproducible, signed Windows releases that build SmartScreen/AV reputation honestly without packers, elevation, or dark patterns.

## Pre-Release Build Standards
1. **Binary & manifest hygiene:**
   - `asInvoker` manifest (never `requireAdministrator` or `uiAccess`).
   - Plain `cargo build --release` (`lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`). **Never** run UPX or packers.
   - Embed accurate Win32 version resources: publisher, product (`Ligature`), description (`"Offline typing assistant (keyboard hook)"`), copyright, repo URL.
2. **Supply chain & artifacts:**
   - Generate SHA-256 checksums, SBOM, build provenance attestation via SHA-pinned GitHub Actions.
   - Update `CHANGELOG.md`, `KNOWN_ISSUES.md` (with SmartScreen verification steps and hash comparison—never advise disabling AV), and `docs/COMPATIBILITY.md`.

## Signing & Distribution Sequence
1. **Canonical release:** Tagged GitHub Actions build → draft GitHub Release with installers, checksums, and SBOM.
2. **Code signing:** Sign via **SignPath Foundation** (OSS) or **Microsoft Store (MSIX)** (re-signed by Store, eliminating SmartScreen warnings). Verify signatures locally with `signtool verify /pa <binary>`.
3. **Malware / AV check:** Run VirusTotal scan before publishing and record the link/result in release notes. Submit any false positives to Microsoft Security Intelligence (developer category) and affected vendors with repo link, CI build URL, SHA-256, and `PRIVACY.md`.
4. **Clean-VM install/uninstall test (Win 10 22H2 & Win 11):**
   - Confirm install works without admin rights.
   - Confirm uninstall removes the hook, removes any opt-in per-user `Run` key, and prompts cleanly for user data removal.
5. **Channel rollout:** GitHub Releases → Microsoft Store (include clear certification justification for `WH_KEYBOARD_LL` + `PRIVACY.md`) → `winget` / Scoop PRs. No third-party mirrors.

## Guardrails
- Always stop before signing or publishing a release for explicit human approval.
- Never share signing or Store publishing credentials with any MCP server or agent tool.
