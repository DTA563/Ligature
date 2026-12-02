# ADR 0009: Dual MIT / Apache-2.0 Open-Source License

- **Status:** Accepted
- **Date:** 2026-12-02

## Context
Ligature relies on users and security reviewers being able to inspect, audit, build, and redistribute the codebase freely. In the Rust ecosystem, permissive dual-licensing (`MIT OR Apache-2.0`) is the standard convention used by `rustc`, `cargo`, `windows-rs`, `crossbeam-queue`, `serde`, and Tauri crates. Choosing a single copyleft or non-standard license would complicate dependency compatibility checks (`deny.toml`) and create friction for contributors and downstream tooling.

## Decision
Dual-license Ligature under `MIT OR Apache-2.0` (`LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`, and `license = "MIT OR Apache-2.0"` in `Cargo.toml`), with copyright held by David Abe (2026) and contributors. Enforce permissive OSI-approved dependency licenses via `deny.toml` (`cargo-deny`).

## Consequences
- Gives users and adopters the simplicity of the MIT license alongside the explicit patent grant and contributor protection of Apache-2.0.
- Aligns cleanly with all workspace dependencies and qualifies Ligature for open-source code signing programs such as SignPath Foundation.
- Contributions submitted without explicit alternative terms are accepted under the same `MIT OR Apache-2.0` dual license (see [`CONTRIBUTING.md`](../../CONTRIBUTING.md)).
