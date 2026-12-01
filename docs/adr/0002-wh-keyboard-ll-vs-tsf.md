# ADR 0002: `WH_KEYBOARD_LL` + `SendInput` vs TSF Text Service for v1

- **Status:** Accepted
- **Date:** 2026-12-01

## Context
Windows provides two primary mechanisms for system-wide text intervention: a Text Services Framework (TSF) TIP DLL loaded into target processes, or an out-of-process `WH_KEYBOARD_LL` hook paired with atomic `SendInput` replacement batches.

## Decision
Use `WH_KEYBOARD_LL` + `SendInput` (combined with off-hot-path UI Automation context checks) for v1, while keeping the `InputBackend` trait boundary clean.

## Consequences
- Avoids injecting a DLL into every process on Windows and keeps complexity manageable for v1.
- Requires strict `< 1 ms` hook discipline, `catch_unwind` fail-open handling, UIPI respect (pausing on elevated windows), and an explicit compatibility matrix for rich editors and IMEs.
- Revisit TSF or UI Automation `TextPattern` range replacement in a later milestone once v1 behaviour is proven.
