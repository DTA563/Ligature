# Learn Mode & Code Discipline

1. **Explain Rust & Win32 choices briefly:** When writing or modifying Rust code, concisely explain ownership, thread boundaries, lifetimes, and why any `unsafe` block is sound.
2. **No silent band-aids:** Never silence compiler or borrow-checker issues with `.clone()` or `.unwrap()` band-aids. Propagate or handle errors explicitly, and document invariants on any `.expect(...)`.
3. **Minimize `unsafe` & `ke-input` deps:** Every `unsafe` block and every new crate dependency in `crates/ke-input` requires explicit written justification (and ADR/review note).
