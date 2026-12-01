---
name: glass-ui
description: Build or modify Ligature's Settings window and floating Pill overlay in Tauri/React using the Paper & Ink design system, caret positioning, DPI/multi-monitor clamping, motion rules, and accessibility standards.
---

# Glass UI & Paper-Ink Frontend (`ui/` & `ke-app`)

## Goal
Implement Ligature's *"Paper & ink, behind glass"* UI cleanly across the Settings window, tray flyout, and floating suggestion Pill without stealing focus or sacrificing legibility.

## Design & Token Rules
1. **Tokens (`Planning/02-ui-design-system.md`):**
   - Light defaults: `--paper: #F5F0E6`, `--paper-2: #EDE6D8`, `--ink: #1B1A17`, `--ink-2: #4A463E`, `--ink-3: #6E685C`, `--vermilion: #C8452C`, `--indigo: #2F3A8F`, `--glass: rgba(255,252,246,.86)`.
   - Dark variants: `--paper: #14120F`, `--paper-2: #1C1915`, `--ink: #F1EBDD`, `--ink-2: #C9C1AF`, `--ink-3: #9A927F`, `--glass: rgba(28,25,21,.86)`.
   - Bundle fonts locally (OFL): **Fraunces** (headings), **Hanken Grotesk** (UI), **Geist Mono** / JetBrains Mono (snippets/dictionary), plus **OpenDyslexic** toggle.
   - Keep Settings panels solid paper (Win 11 Mica base on window; avoid Acrylic due to drag/resize lag). Reserve glass for the Pill, tray flyout (320 px wide), and dialogs.
2. **The Pill overlay window:**
   - Frameless, transparent, `always_on_top`, `skip_taskbar`, **non-focusable**, click-through (`set_ignore_cursor_events`). Create once and show/hide; never steal focus from the user's app.
   - Position from caret via UIA `TextPattern` / Win32 `GetGUIThreadInfo`, falling back to focused control bottom-left; clamp inside the target monitor's work area across 100–200% DPI scaling.
   - Minimum text size `13px`, weight `>= 500`, high-opacity frosted scrim (`~86%`).
   - Accept suggestion on `Tab` only while Pill is visible; dismiss on `Esc` or 2 s idle.
3. **Motion & Accessibility:**
   - Pill enter: `120ms ease-out` + `4px` rise; accept: `180ms` ink underline sweep; instant fade under `prefers-reduced-motion`. Zero looping animations.
   - Contrast `>= 4.5:1`; full keyboard navigation; Windows High Contrast solid fallback; polite live-region announcement only when suggest-mode is opted into.
   - Escape/render all snippet previews and Ledger diffs (`~~teh~~ → the`) as plain text, never raw HTML.

## Verification
- Run UI typecheck, lint, Vitest unit tests, Playwright visual/a11y tests (`VITE_MOCK_IPC=1`), and the `contrast` skill over white, black, and noisy backdrops.
