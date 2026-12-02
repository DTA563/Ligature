# Architecture Decision Records (ADRs)

| ID | Decision | Status |
|---|---|---|
| [0001](0001-rust-and-tauri.md) | Rust workspace + Tauri 2 desktop shell | Accepted |
| [0002](0002-wh-keyboard-ll-vs-tsf.md) | `WH_KEYBOARD_LL` + `SendInput` for v1 vs TSF text service | Accepted |
| 0003 | Observe-then-correct at word boundaries (never delay keystrokes) | Planned |
| 0004 | SymSpell lookup over trie | Planned |
| 0005 | Fail-open watchdog with `panic = "unwind"` | Planned |
| [0006](0006-no-network-in-v1.md) | Zero network activity in v1 | Accepted |
| [0007](0007-never-elevate-no-uiaccess.md) | Standard user (`asInvoker`) — never elevate or use `uiAccess` | Accepted |
| [0008](0008-fail-closed-unknown-context.md) | Fail-closed (`suggest-only`) on unknown UI contexts | Accepted |
| [0009](0009-license-choice.md) | Dual MIT / Apache-2.0 open-source license | Accepted |
| [0010](0010-distribution-and-signing.md) | Distribution, code signing, and reproducible release pipeline | Accepted |
| [0011](0011-ke-input-dependencies.md) | `ke-input` allow-listed dependencies (`windows`, `crossbeam-queue`) | Accepted |
