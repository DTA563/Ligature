# No Network in v1

1. **Zero network dependencies in v1:** Do not add networking crates (`reqwest`, `hyper`, `ureq`, `tokio-tungstenite`, `surf`, `isahc`, etc.) to `Cargo.toml` or `Cargo.lock`.
2. **No Tauri network plugins:** Keep Tauri `http` and `shell` open-URL/network plugins absent; manual update checks only open the canonical GitHub Releases URL when explicitly triggered by the user if permitted, with zero background polling or phoning home.
3. **Strict CSP:** Forbid all remote origins in Tauri's Content Security Policy; bundle all fonts, styles, scripts, and dictionary packs locally.
4. **Future v1.2 exception:** The only permitted future network code path is the opt-in local language model download in v1.2+, gated behind an explicit user prompt and SHA-256 checksum verification.
