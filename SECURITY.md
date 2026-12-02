# Security Policy

## Supported Versions

| Version | Supported | Notes |
|---|---|---|
| `0.1.x` | Yes | Active v1.0 release line |
| `< 0.1.0` | No | Pre-release development milestones |

---

## Reporting a Vulnerability

Please report security and privacy vulnerabilities privately through **GitHub Security Advisories** (**Security → Advisories → "Report a vulnerability"**):

- https://github.com/DTA563/Ligature/security/advisories/new

**Do not open a public GitHub issue** for an unpatched security or privacy vulnerability.

### Response Timeline
- **Acknowledgement:** Within **72 hours** of your report.
- **Triage & Fix Plan:** Once reproduced, we will share severity assessment, remediation progress, and a coordinated disclosure timeline before publishing an advisory and patched release.

---

## Critical Privacy & Security Rules

Because Ligature sits on the Windows keyboard input path (`WH_KEYBOARD_LL` + `SendInput`), the following failures are **always treated as critical vulnerabilities**:

1. **Any persistence or transmission of typed text:** Writing raw keystrokes, active word buffers (`WordBuffer`), typed sentences, or window titles (`GetWindowTextW`) to disk, SQLite, logs, crash dumps, or diagnostics—or transmitting them over any network socket.
2. **Any unauthorized network dependency or origin:** Introducing a networking crate in `v1` (`deny.toml`), enabling Tauri network plugins, or weakening `connect-src 'none'` in [`crates/ke-app/tauri.conf.json`](crates/ke-app/tauri.conf.json).
3. **Bypassing hard safety gates:** Injecting or buffering inside `UIA_IsPassword` / `ES_PASSWORD` controls, elevated (UIPI) windows, active IME compositions, or fullscreen/presentation sessions, or expanding `{clipboard}` passively or inside password fields.
4. **Privilege escalation or unsafe injection:** Requesting `requireAdministrator` / `uiAccess`, executing untrusted code from dictionary/snippet data packs, or breaking stale-sequence / focus-change injection aborts.

---

## What to Include in Your Report

- Ligature version or commit hash and Windows version (`winver`)
- Affected crate/module (for example `ke-core`, `ke-input`, `ke-store`, `ke-app`, or `ui`)
- Clear step-by-step reproduction instructions or proof-of-concept
- Potential impact (data exposure, input corruption, hang, or privilege boundary)

For architecture-level threats and mitigations, see [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) and [`PRIVACY.md`](PRIVACY.md).
