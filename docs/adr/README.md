# Architecture Decision Records (ADRs)

| ID | Decision | Status |
|---|---|---|
| [0001](0001-rust-and-tauri.md) | Rust workspace + Tauri 2 desktop shell | Accepted |
| [0002](0002-wh-keyboard-ll-vs-tsf.md) | `WH_KEYBOARD_LL` + `SendInput` for v1 vs TSF text service | Accepted |
| 0003 | Observe-then-correct at word boundaries (never delay keystrokes) | Planned |
| 0004 | SymSpell lookup over trie | Planned |
| 0005 | Fail-open watchdog with `panic = "unwind"` | Planned |
| [0006](0006-no-network-in-v1.md) | Zero network activity in v1 | Accepted |
| 0007 | Standard user (`asInvoker`) — never elevate or use `uiAccess` | Planned |
| [0008](0008-fail-closed-unknown-context.md) | Fail-closed (`suggest-only`) on unknown UI contexts | Accepted |
| 0009 | Dual MIT / Apache-2.0 open-source license | Planned |
| 0010 | GitHub Releases + Microsoft Store MSIX distribution | Planned |
| [0011](0011-ke-input-dependencies.md) | `ke-input` allow-listed dependencies (`windows`, `crossbeam-queue`) | Accepted |
