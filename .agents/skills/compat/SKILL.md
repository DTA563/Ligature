---
name: compat
description: Run the native Win32 context compatibility harness (edit, password, rich-text, IME controls) and update docs/COMPATIBILITY.md across the target Windows application matrix.
---

# Compatibility Harness & Matrix (`/compat`)

## Goal
Verify context detection and `SendInput` injection across Windows controls and keep `docs/COMPATIBILITY.md` honest and up to date.

## Steps
1. **Run the native context test harness:**
   - Launch/execute the Win32 test harness containing standard Edit, RichEdit, password (`ES_PASSWORD` / UIA `IsPassword`), and IME-active controls.
   - Confirm:
     - Password controls → engine reports `Paused` and performs zero replacements.
     - Active IME composition → autocorrect/injection disabled while composing.
     - Standard Edit/RichEdit controls → atomic `SendInput` replacement lands cleanly without dropped or interleaved characters.
     - Unknown control types → fail closed to `suggest-only`.
2. **Audit real-app matrix (`Planning/08-testing-ci-and-technical-docs.md` §2):**
   - Cover Notepad, Word, Chrome/Edge (normal, password, `contenteditable`), Slack/Discord/Teams, WhatsApp Desktop, VS Code (prose/code), Windows Terminal/cmd/PowerShell, fullscreen game, RDP, elevated Notepad (`Paused`), multiple layouts (UK/US/Nigerian AltGr), 100/150/200% DPI, multi-monitor, High Contrast, and Narrator.
3. **Update `docs/COMPATIBILITY.md`:**
   - Record each verified app strictly as `Works`, `Suggest-only`, `Disabled`, or `Broken` with observed notes and test date.
