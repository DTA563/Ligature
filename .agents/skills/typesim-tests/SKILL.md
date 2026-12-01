---
name: typesim-tests
description: Create, update, and run deterministic key-sequence replay fixtures in tools/typesim and proptest invariants whenever changing ke-core typing or decision logic.
---

# TypeSim Replay & Property Tests (`tools/typesim`)

## Goal
Prove `ke-core` produces exact, conservative edits across realistic typing sequences, edge cases, and Nigerian English/Pidgin inputs without needing live Win32 hooks.

## When to Use
- Every time you modify tokenization, SymSpell thresholds, casing rules, snippet expansion, buffer clearing, or undo logic in `ke-core`.

## Instructions
1. **Replay fixtures (`tools/typesim`):**
   - Define input key sequences (including boundaries, Backspace, modifier interrupts, focus clears, and active app context).
   - Assert exact `EditPlan { delete_n, insert_text }` outputs and final simulated text:
     - Typos fixed: `"teh "` → `"the "`, `"dont "` → `"don't "`, `"i am"` → `"I am"`, `"tODAY "` → `"Today "`.
     - Local vocabulary preserved: `"abeg "`, `"wahala "`, `"Adebayo "` left untouched.
     - Code/URL tokens preserved: `"camelCase "`, `"snake_case "`, `"https://example.com "` left untouched.
     - Immediate Backspace undo restores the original word and blocks re-correcting it for that app.
2. **Property-based tests (`proptest`):**
   - `delete_n` never exceeds `current_word.chars().count() + 1` (boundary).
   - Buffer length never exceeds 32 characters and clears/zeroises on focus change or interrupt keys.
   - Applying `fix` followed by `Backspace` undo yields the exact pre-fix string.
3. **Privacy check in tests:**
   - Verify no test fixture or engine path writes typed characters to disk or log output.

## Commands
- Run workspace tests and `typesim`:
  - `cargo test --workspace`
  - `cargo run -p typesim` (or the workspace `typesim` runner binary/test target)
