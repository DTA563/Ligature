---
name: release-candidate
description: Execute the end-to-end Ligature release-candidate readiness checklist, stopping before signing and publishing for explicit human approval.
---

# Release Candidate Readiness (`/release-candidate`)

## Goal
Validate every technical, privacy, documentation, and packaging requirement in `Planning/06-windows-trust-and-distribution.md` §5 before a tagged release is signed or published.

## Checklist
1. **Run `/verify` and `/privacy-audit`:**
   - All Rust/UI/Playwright/typesim checks green.
   - Zero network crates in `cargo tree -e normal` and zero file-write/log leaks during typing.
2. **Version & metadata check:**
   - Bump version, update `CHANGELOG.md`, verify Win32 version resources (`asInvoker`, honest product description, copyright, URL) and confirm no UPX/packers are used.
3. **Artifact & docs check:**
   - Confirm SBOM generation is configured, `README.md`, `PRIVACY.md`, `SECURITY.md`, `KNOWN_ISSUES.md`, and `docs/COMPATIBILITY.md` match the current build.
4. **Compatibility & clean-VM verification:**
   - Confirm `/compat` matrix is current and document clean Win 10 22H2 / Win 11 VM install & uninstall test status (hook removed, Run key removed, data-dir prompt).
5. **Human Approval Gate (STOP HERE):**
   - Present the complete readiness report, build hashes, and any open items to the user.
   - **Stop before** running `signtool`, submitting to SignPath/Microsoft Store, creating a public release tag, or opening a `winget` PR.
