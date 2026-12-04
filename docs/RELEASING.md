# Windows Release & Distribution Runbook

This runbook documents the end-to-end process for building, verifying, signing, scanning, and publishing a Windows release of **Ligature**.

> [!IMPORTANT]
> **Mandatory Human Approval Gate:** Automated agents and CI jobs prepare draft builds, checksums, SBOMs, and provenance attestations, and **must stop before signing or publishing**. Code signing, VirusTotal review, clean-VM sign-off, Microsoft Store submission, and final GitHub Release / `winget` publication require explicit human approval. Never share signing or Store publishing credentials with any MCP server or agent tool.

---

## 1. Pre-Release Quality & Privacy Verification

Before tagging a release:
1. Update [`CHANGELOG.md`](../CHANGELOG.md), [`KNOWN_ISSUES.md`](../KNOWN_ISSUES.md), and [`docs/COMPATIBILITY.md`](COMPATIBILITY.md) (including version numbers and release date).
2. Run the full `/verify` suite on a clean checkout:
   ```powershell
   pnpm --dir ui install --ignore-scripts
   pnpm --dir ui run typecheck
   pnpm --dir ui test
   pnpm --dir ui run build

   cargo fmt --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo test -p ke-app --test privacy_audit
   cargo run -p typesim
   cargo run -p compat-harness -- --self-test
   cargo run -p ke-app -- --smoke
   cargo deny check
   cargo tree -e normal
   ```
3. Confirm `cargo tree -e normal` contains zero networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `tungstenite`, `surf`, `isahc`, `curl`) and [`crates/ke-app/tauri.conf.json`](../crates/ke-app/tauri.conf.json) preserves `connect-src 'none'` and zero `http`/`shell`/`updater` plugins.

---

## 2. Binary & Manifest Hygiene

Every release binary must meet these non-negotiable standards:
- **Standard user manifest (`asInvoker`):** [`crates/ke-app/app.manifest`](../crates/ke-app/app.manifest) specifies `<requestedExecutionLevel level="asInvoker" uiAccess="false" />` and `PerMonitorV2` DPI awareness. Never use `requireAdministrator` or `uiAccess="true"`.
- **Plain release compilation (no packers):** Build with plain `cargo build --release -p ke-app` using the workspace release profile in [`Cargo.toml`](../Cargo.toml) (`lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`). **Never** run UPX or binary packers/obfuscators, which trigger legitimate malware heuristics.
- **Accurate Win32 & installer version metadata:** Verify `(Get-Item target\release\ke-app.exe).VersionInfo` reports:
  - Product Name: `Ligature`
  - Publisher / Company: `David Abe`
  - File Description: `Ligature` (emitted by `tauri-build` from `tauri.conf.json` `productName`; installer bundles, `crates/ke-app/Cargo.toml` `description`, `crates/ke-app/tauri.conf.json` `bundle.shortDescription`, and `packaging/msix/AppxManifest.xml` `Description` all carry `"Offline typing assistant (keyboard hook)"`)
  - Copyright: `Copyright (c) 2026 David Abe. Dual-licensed under MIT OR Apache-2.0.`
  - Version matching [`Cargo.toml`](../Cargo.toml) and [`crates/ke-app/tauri.conf.json`](../crates/ke-app/tauri.conf.json)

---

## 3. Canonical Tag Build, Checksums, SBOM & Attestation

Canonical release artifacts are produced exclusively by the SHA-pinned GitHub Actions workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) when a semantic version tag (`v*.*.*`) is pushed:
1. Workflow runs full UI + Rust + `privacy_audit` + `typesim` + `compat-harness --self-test` + `cargo-deny` + banned-network checks.
2. Builds plain `ke-app.exe` and the NSIS installer (`Ligature_<version>_x64-setup.exe`) via `cargo tauri build --bundles nsis` (without packers).
3. Runs [`packaging/scripts/generate-checksums-and-sbom.ps1`](../packaging/scripts/generate-checksums-and-sbom.ps1) to generate:
   - `SHA256SUMS.txt` (SHA-256 hashes of all release binaries/installers)
   - `ligature-sbom.cdx.json` (CycloneDX 1.5 JSON SBOM derived from `cargo metadata --format-version 1`)
4. Generates GitHub build provenance attestation via `actions/attest-build-provenance`.
5. Creates a **draft** GitHub Release (`draft: true`) containing the build artifacts, `SHA256SUMS.txt`, and `ligature-sbom.cdx.json`.

---

## 4. Code Signing & Microsoft Store MSIX Certification *(Human Gate)*

1. **SignPath Foundation (OSS):**
   - Submit the draft release binary/installer from the canonical GitHub Actions artifact to **SignPath Foundation** for Authenticode signing.
   - Download the signed artifact and verify every signed file locally:
     ```powershell
     signtool verify /pa .\ke-app.exe
     signtool verify /pa .\Ligature_0.1.0_x64-setup.exe
     ```
   - Regenerate `SHA256SUMS.txt` against the final signed artifacts and attach them to the draft GitHub Release.
2. **Microsoft Store (MSIX):**
   - Package using [`packaging/msix/AppxManifest.xml`](../packaging/msix/AppxManifest.xml) (`runFullTrust`, `asInvoker`, zero network capabilities, `Offline typing assistant (keyboard hook)`).
   - Microsoft Store re-signs the submitted MSIX package, eliminating SmartScreen and Windows 11 Smart App Control warnings for Store users.
   - **Required Store Certification Justification Notes:** In Partner Center submission notes, explicitly state:
     - Ligature is a 100% offline, open-source typing assistant (`https://github.com/DTA563/Ligature`).
     - It uses `WH_KEYBOARD_LL` + `SendInput` strictly in user-mode (`asInvoker`, no elevation, no kernel driver) to correct typos at word boundaries in normal text fields.
     - It never persists typed text (`<= 32`-char zeroised RAM buffer), never calls `GetWindowTextW`, disables itself automatically in passwords/elevated windows/terminals/IDEs/IMEs/fullscreen apps, and performs zero network I/O in v1 (see [`PRIVACY.md`](../PRIVACY.md)).

---

## 5. VirusTotal & Antivirus False-Positive Playbook *(Human Gate)*

1. Upload the final signed binary and installer to **VirusTotal** before publishing the release; record the scan URL and summary in the GitHub Release notes.
2. If Windows Defender or a third-party AV flags a false positive (expected risk for newly published `WH_KEYBOARD_LL` binaries):
   - **Never** tell users to disable Defender or add exclusions.
   - Submit the signed artifact to **Microsoft Security Intelligence** (<https://www.microsoft.com/en-us/wdsi/filesubmission>, choose **Software developer** → **Incorrectly detected as malware**) and to any affected vendor portals.
   - Include in every submission:
     - Canonical GitHub repository URL (`https://github.com/DTA563/Ligature`)
     - GitHub Actions release build URL & build provenance link
     - Exact SHA-256 hash (`SHA256SUMS.txt`)
     - Link to [`PRIVACY.md`](../PRIVACY.md) and [`crates/ke-input/src/windows/hook.rs`](../crates/ke-input/src/windows/hook.rs)

---

## 6. Clean-VM Install / Uninstall Verification Checklist *(Human Gate)*

Before publishing, test the final signed installer / MSIX on **clean Windows 10 (22H2+)** and **clean Windows 11** VMs (without Rust/Node/dev tools installed):

- [ ] **Standard-user install:** Installs cleanly under a non-admin account (`installMode: "currentUser"`), with zero UAC elevation prompts.
- [ ] **WebView2 check:** Settings and Pill windows open cleanly on Win 11 and on Win 10 22H2+ with WebView2 Evergreen installed (and `--tray-only` works if WebView2 is absent).
- [ ] **Core workflow:** Onboarding completes; Notepad autocorrects `"teh "` → `"the "`; `Ctrl+Alt+P` pauses/resumes; Pill appears near caret without stealing focus; `Backspace` undoes fix and records `never_correct`.
- [ ] **Hard privacy gates:** Password field, elevated (Admin) Notepad (`Paused — this window runs as admin`), Windows Terminal, VS Code, and active IME stay silent.
- [ ] **Offline proof:** Windows Resource Monitor shows `0` bytes/connections for `ke-app.exe`.
- [ ] **Clean uninstall:** Uninstaller exits the running instance (releasing `WH_KEYBOARD_LL`), removes the app binary and any opt-in per-user `HKCU\...\Run` startup key, and cleanly removes or prompts before deleting `%LOCALAPPDATA%\Ligature\data.db`.

---

## 7. Publishing & `winget` Channel Rollout *(Human Gate)*

1. Publish the approved GitHub Release from draft (canonical download channel; never use third-party mirrors).
2. Publish the approved Microsoft Store MSIX submission.
3. Update the manifest templates in [`packaging/winget/`](../packaging/winget/):
   - `DTA563.Ligature.yaml`
   - `DTA563.Ligature.installer.yaml` (replace `<PLACEHOLDER_SHA256_FROM_RELEASE>` with the final published installer SHA-256 and exact release URL)
   - `DTA563.Ligature.locale.en-US.yaml`
4. Validate locally with `winget validate --manifest packaging\winget` and submit a PR to `microsoft/winget-pkgs` (plus optional Scoop manifest PR).
