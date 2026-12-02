# ADR 0010: Distribution, Code Signing, and Reproducible Release Pipeline

- **Status:** Accepted
- **Date:** 2026-12-02

## Context
Because Ligature installs a user-mode `WH_KEYBOARD_LL` hook on Windows, unverified or packed binaries trigger legitimate suspicion from Windows Defender SmartScreen, Windows 11 Smart App Control (SAC), and third-party antivirus heuristics. At the same time, Ligature must stay transparent, reproducible, and free of obfuscation or third-party download mirrors.

## Decision
Adopt a transparent, multi-channel Windows release pipeline documented in [`docs/RELEASING.md`](../RELEASING.md):
1. **Canonical CI releases:** Tag-triggered, SHA-pinned `.github/workflows/release.yml` builds plain `cargo build --release` binaries (`lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"` — never UPX or binary packers), embeds `asInvoker` manifest and Win32 version metadata, generates `SHA256SUMS.txt` and a CycloneDX 1.5 SBOM (`ligature-sbom.cdx.json`), attaches GitHub build provenance attestation, and creates a **draft** GitHub Release.
2. **Code signing & Store trust:** Sign public releases via **SignPath Foundation** (for open-source projects) and distribute an MSIX package (`packaging/msix/AppxManifest.xml`) through the **Microsoft Store**, where Store re-signing satisfies SmartScreen and Windows 11 Smart App Control without requiring users to weaken Defender settings.
3. **Package managers:** Publish `winget` manifest updates (`packaging/winget/`) pointing strictly to canonical signed GitHub Release assets, never third-party mirrors.
4. **Human release gate:** Signing, VirusTotal pre-flight review, clean Win 10 22H2 / Win 11 VM install/uninstall QA, and final release publication require explicit human approval; signing/Store credentials are never exposed to automated agents.

## Consequences
- Users can verify every binary before running it via `SHA256SUMS.txt`, `signtool verify /pa`, SBOM, and GitHub build provenance.
- Early GitHub-only builds prior to SignPath/Store onboarding will display SmartScreen prompts; [`KNOWN_ISSUES.md`](../../KNOWN_ISSUES.md) documents hash-verified execution and explicitly forbids advising users to disable antivirus or Defender.
- Maintaining MSIX alongside NSIS keeps standard-user `currentUser` installs clean across both direct GitHub/winget users and Microsoft Store users.
