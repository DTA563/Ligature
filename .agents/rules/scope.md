# Scope & Privilege Boundaries

1. **Standard user only (`asInvoker`):** Never request administrator elevation or `uiAccess` manifest flags. Respect UIPI; when an elevated window is focused, report `"Paused — this window runs as admin"` and do not attempt to bypass it.
2. **No privileged system hooks or drivers:** Never install Windows services, kernel drivers, global mouse hooks (`WH_MOUSE_LL`), or screen-capture APIs.
3. **Data packs only—no code plugins:** Never build a runnable third-party plugin/scripting API. Extensibility is limited to plain, size-capped dictionary and snippet data packs.
4. **No obfuscation or packers:** Never use UPX or binary packers/obfuscators; build cleanly with `cargo build --release` and accurate version-resource metadata.
