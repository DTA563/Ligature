---
name: symspell-autocorrect
description: Implement or modify pure-Rust text decision logic in ke-core including the 32-char buffer, SymSpell edit-distance lookup, confidence thresholds, casing rules, snippet expansion, Nigerian English/Pidgin packs, and Yoruba/Igbo diacritics.
---

# SymSpell Autocorrect & Core Brain (`ke-core`)

## Goal
Keep `crates/ke-core` pure, deterministic, OS-free Rust that evaluates words at boundaries in `< 5 ms` with `< 15 MB` dictionary RSS.

## Pipeline & Rules
1. **Word buffer (max 32 chars, RAM-only):**
   - Append translated characters up to 32 chars; if exceeded, mark token as skipped until next boundary.
   - Zeroise and clear buffer on: focus change, `Enter`, `Esc`, arrow keys, `Home`/`End`/`PgUp`/`PgDn`, `Tab`, mouse click, modifier shortcuts (`Ctrl`/`Alt`/`Win`), or 5-second idle timeout.
2. **Boundary evaluation (`space`, `.,;:!?)`, `Enter`):**
   - **Snippets:** Match trigger in user snippet table (size-capped plain text; expand `{date}`, `{time}`, `{clipboard}` only on explicit trigger, never `{clipboard}` in suggestions or password contexts).
   - **Skip heuristics:** Do not autocorrect words in personal/"never correct" lists, URLs, emails (`@`), paths (`/` or `\`), numbers, or code identifiers (`camelCase`, `snake_case`, containing digits).
   - **SymSpell lookup:** Query compressed frequency dictionary (edit distance `<= 2`, frequency-ranked). Accept auto-fix only when confidence exceeds the active strength preset (`Gentle` / `Standard` / `Eager`) and the top candidate is unambiguous.
   - **Casing & micro-fixes:** Sentence-start capitalisation, standalone `"i"` → `"I"`, CapsLock-accident fix (`tODAY` → `Today`), optional double-space → `". "`.
3. **Language packs & diacritics:**
   - Support bundled packs: `en`, `en-NG` (Nigerian English & local names/places), `pcm` (Pidgin: `abeg`, `wahala`, `oga`, `sha`, `sef`, etc.).
   - Support optional Yoruba/Igbo diacritic transforms (e.g., `o.` → `ọ`, `s.` → `ṣ`, `i.` → `ị`).
4. **Undo & learning:**
   - Track only the most recent `last_fix` in memory so an immediate `Backspace` restores the original token and records `(word, app)` in `never_correct`.
   - Never persist raw keystrokes or buffers to disk or logs.

## Verification
- Add deterministic fixtures in `tools/typesim` and property tests (`proptest`) asserting edits never delete more characters than typed and immediate Backspace undo restores the exact original input.
- Measure resident dictionary memory (`< 15 MB` target) and engine decision latency (`< 5 ms`).
