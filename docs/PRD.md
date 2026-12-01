# Ligature — Product Requirements Document (PRD)

## Overview
Ligature is an open-source, 100% offline, system-wide typing assistant for Windows 10 (22H2+) and Windows 11. It fixes common typos, capitalises sentences, expands plain-text snippets, and optionally surfaces next-word suggestions in normal text fields without storing or transmitting typed text.

## Target Users
People who type frequently and rapidly—writers, students, support teams, and developers writing prose—including first-class support for Nigerian English, Nigerian Pidgin, and local names/diacritics.

## Non-Goals & Hard Lines
- Never stores typed text or logs keystrokes to disk, crash reports, or telemetry.
- Never sends network requests in v1.
- Never runs in password fields, terminals, password managers, remote desktop sessions, or fullscreen games by default.
- Never blocks or delays physical typing; observes keystrokes and acts only at word boundaries.
- Never requests administrator elevation or `uiAccess`.

## Performance & Safety Budgets
- Hook callback latency: `< 1 ms` typical (`5 ms` hard cap).
- Engine decision latency: `< 5 ms`; edit injected within `~30 ms` of word boundary.
- Idle CPU: `~0%`; resident engine memory target: `< 35 MB` (`< 15 MB` dictionary).
- Fail-open: any stall, timeout, or panic disables intervention immediately and leaves input untouched.

## Scope by Version
- **v1.0:** Autocorrect typos, sentence capitalisation, `"i"` → `"I"`, double-space/period, CapsLock-accident fix, snippets, personal dictionary, per-app rules, tray + Settings + Test field.
- **v1.1:** Suggestion Pill (local frequency data), Nigerian English / Pidgin pack, Yoruba/Igbo diacritics helper.
- **v1.2:** Strictly opt-in local language model (separate memory-capped worker process, downloaded only on explicit user request with checksum verification).
- **Future:** UI Automation `TextPattern` range replacement and macOS/Linux backends via `InputBackend`.
