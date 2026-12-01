# Ligature — UI Design System ("Paper & ink, behind glass")

## Visual Direction
Warm paper surfaces, dark ink typography, and high-opacity frosted glass reserved strictly for floating overlays (the suggestion Pill, tray flyout, and dialogs). Settings windows use solid paper surfaces over a Windows 11 Mica base.

## Tokens
- **Light:** `--paper: #F5F0E6`, `--paper-2: #EDE6D8`, `--ink: #1B1A17`, `--ink-2: #4A463E`, `--ink-3: #6E685C`, `--glass: rgba(255, 252, 246, 0.86)`.
- **Dark:** `--paper: #14120F`, `--paper-2: #1C1915`, `--ink: #F1EBDD`, `--ink-2: #C9C1AF`, `--ink-3: #9A927F`, `--glass: rgba(28, 25, 21, 0.86)`.
- **Accents:** `--vermilion: #C8452C`, `--indigo: #2F3A8F`, `--ok: #2E7D5B`, `--warn: #B7791F`.

## Typography (Bundled Locally, OFL)
- Headings: **Fraunces**
- UI copy: **Hanken Grotesk**
- Dictionary / snippet tokens: **Geist Mono** / JetBrains Mono
- Optional accessibility mode: **OpenDyslexic**

## Floating Pill Overlay Rules
- Frameless, transparent, `always_on_top`, `skip_taskbar`, non-focusable, click-through (`set_ignore_cursor_events`).
- Anchored to caret via UIA `TextPattern` / `GetGUIThreadInfo`, clamped to the active monitor work area across 100–200% DPI scaling.
- Minimum text size `13px`, weight `>= 500`, WCAG AA contrast `>= 4.5:1` verified against both pure white and pure black backdrops.
- Motion: `120ms ease-out` settle + `4px` rise; instant fade when `prefers-reduced-motion` is enabled. No looping animations.
