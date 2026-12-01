# ADR 0006: Zero Network Activity in v1

- **Status:** Accepted
- **Date:** 2026-12-01

## Context
Any desktop utility installing a global keyboard hook carries high user and AV scrutiny. Network access alongside keyboard hooks is the primary indicator of keylogger behaviour.

## Decision
Prohibit all network dependencies and outbound connections in Ligature v1. Enforce this in CI via `deny.toml` (`cargo-deny`) and a `cargo tree` banned-crates check, disable Tauri `http`/`shell` network plugins, and set `connect-src 'none'` in CSP.

## Consequences
- Users can verify offline operation directly using Windows Resource Monitor or a firewall deny rule.
- Update checks remain manual links to GitHub Releases; any future local LLM download (v1.2+) will require a separate opt-in worker flow with explicit user confirmation and checksum verification.
