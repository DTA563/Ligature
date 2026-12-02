# Ligature — Accessibility & Contrast Specification

## 1. WCAG 2.1 AA Contrast Verification (`>= 4.5:1`)
All readable copy in Ligature uses `--ink` or `--ink-2` (never `--ink-3` for body or UI text). Floating glass surfaces (`--glass`, 86% alpha) are verified by alpha-compositing over both pure white (`#FFFFFF`) and pure black (`#000000`) backdrops, enforced automatically in `ui/src/styles/contrast.test.ts`.

### Light Theme (`:root`)
- `--paper`: `#f5f0e6`, `--paper-2`: `#ede6d8`
- `--ink`: `#1b1a17`, `--ink-2`: `#4a463e`
- `--glass`: `rgba(255, 252, 246, 0.86)`

| Foreground | Surface / Backdrop | Contrast Ratio | WCAG AA (`>= 4.5:1`) |
|---|---|---|---|
| `--ink` (`#1b1a17`) | Solid `--paper` (`#f5f0e6`) | **15.32:1** | Pass |
| `--ink` (`#1b1a17`) | Solid `--paper-2` (`#ede6d8`) | **14.01:1** | Pass |
| `--ink-2` (`#4a463e`) | Solid `--paper` (`#f5f0e6`) | **8.27:1** | Pass |
| `--ink-2` (`#4a463e`) | Solid `--paper-2` (`#ede6d8`) | **7.56:1** | Pass |
| `--ink` (`#1b1a17`) | Light Pill over `#FFFFFF` | **17.05:1** | Pass |
| `--ink` (`#1b1a17`) | Light Pill over `#000000` | **12.32:1** | Pass |
| `--ink-2` (`#4a463e`) | Light Pill over `#FFFFFF` | **9.20:1** | Pass |
| `--ink-2` (`#4a463e`) | Light Pill over `#000000` | **6.65:1** | Pass |
| `--vermilion-text` (`#9e321e`) | Solid `--paper` | **6.31:1** | Pass |
| `--indigo-text` (`#2f3a8f`) | Solid `--paper` | **8.71:1** | Pass |
| `--ok-text` (`#1f5e43`) | Solid `--paper` | **6.75:1** | Pass |
| `--warn-text` (`#784d0c`) | Solid `--paper` | **6.45:1** | Pass |

### Dark Theme (`:root[data-theme="dark"]` & `prefers-color-scheme: dark`)
- `--paper`: `#14120f`, `--paper-2`: `#1c1915`
- `--ink`: `#f1ebdd`, `--ink-2`: `#c9c1af`
- `--glass`: `rgba(28, 25, 21, 0.86)`

| Foreground | Surface / Backdrop | Contrast Ratio | WCAG AA (`>= 4.5:1`) |
|---|---|---|---|
| `--ink` (`#f1ebdd`) | Solid `--paper` (`#14120f`) | **15.73:1** | Pass |
| `--ink` (`#f1ebdd`) | Solid `--paper-2` (`#1c1915`) | **14.73:1** | Pass |
| `--ink-2` (`#c9c1af`) | Solid `--paper` (`#14120f`) | **10.44:1** | Pass |
| `--ink-2` (`#c9c1af`) | Solid `--paper-2` (`#1c1915`) | **9.78:1** | Pass |
| `--ink` (`#f1ebdd`) | Dark Pill over `#FFFFFF` | **9.64:1** | Pass |
| `--ink` (`#f1ebdd`) | Dark Pill over `#000000` | **15.25:1** | Pass |
| `--ink-2` (`#c9c1af`) | Dark Pill over `#FFFFFF` | **6.40:1** | Pass |
| `--ink-2` (`#c9c1af`) | Dark Pill over `#000000` | **10.12:1** | Pass |
| `--vermilion-text` (`#f29b88`) | Solid `--paper` | **8.74:1** | Pass |
| `--indigo-text` (`#aab5ff`) | Solid `--paper` | **9.58:1** | Pass |
| `--ok-text` (`#7cd4aa`) | Solid `--paper` | **10.55:1** | Pass |
| `--warn-text` (`#e6ba6b`) | Solid `--paper` | **10.33:1** | Pass |

## 2. Pill Typography & Non-Stealing Overlay Behavior
- All Pill text classes (`.pill`, `.pill-word`, `.pill-key`, `.pill-action`) enforce `font-size: 13px` (`>= 13px`) and `font-weight: 500` or `600` (`>= 500`).
- In Tauri (`crates/ke-app/tauri.conf.json` and `capabilities/default.json`), the `"pill"` window is configured with `"focus": false`, `"alwaysOnTop": true`, `"skipTaskbar": true`, `"transparent": true`, and `"core:window:allow-set-ignore-cursor-events"` so it never steals keyboard focus from the active editor.

## 3. Keyboard Navigation Paths
- **Global pause hotkey:** `Ctrl+Alt+P` toggles assistance everywhere (both in native Win32 tray and inside the Settings window).
- **Settings sidebar:** Standard `Tab` focus traversal plus `ArrowUp` / `ArrowDown` key switching across the 6 sections (`Home & Ledger`, `Apps`, `Dictionary`, `Behaviour`, `Privacy`, `About`) with `aria-current="page"`.
- **Interactive controls:** Focus rings use `:focus-visible` (`2px solid var(--indigo)` in light mode, `var(--indigo-text)` in dark mode, `2px` offset). Toggle switches expose `role="switch"` and `aria-checked`, segmented controls expose `aria-pressed`, and destructive confirmation (`Forget everything`) opens an accessible `role="dialog"` (`aria-modal="true"`) modal.
- **Test field & Pill:** `Tab` accepts a visible suggestion, `Esc` dismisses it, and `Backspace` immediately after a fix restores the original word and records a `never_correct` suppression entry.

## 4. Pill Live-Region Policy
- `Pill` (`ui/src/components/Pill.tsx`) uses `role="status"` and `aria-live="polite"` **only** when `announcePolite` is `true` (when suggest-mode is explicitly opted into).
- When `announcePolite` is `false`, `Pill` renders `role="region"` and `aria-live="off"` so screen readers are never interrupted during quiet background autocorrect.

## 5. Reduced Motion (`prefers-reduced-motion: reduce`)
- Default Pill motion is strictly finite: `pill-enter` (`120ms ease-out`, `4px` vertical rise, `1` iteration) and `pill-underline` (`180ms ease-out`, `1` iteration). Zero looping animations exist anywhere in `tokens.css`.
- Under `@media (prefers-reduced-motion: reduce)`, `.pill` disables `animation` (`animation: none`) and uses an instant `1ms` opacity transition, while `.pill.is-accepting .pill-word::after` sets `animation: none` and `transform: scaleX(1)`.

## 6. Dyslexia-Friendly Typography Mode
- Toggling `Dyslexia-friendly typography` in **Behaviour** applies `.dyslexia-mode` to `:root`:
  - Uses local `--font-dyslexia` (`"OpenDyslexic", "Segoe UI", system-ui, sans-serif`) across UI copy and headings (`0` external network font requests).
  - Applies `letter-spacing: 0.03em`, `word-spacing: 0.12em`, and `line-height: 1.65`.

## 7. Windows High Contrast Fallback (`forced-colors: active`)
- Under `@media (forced-colors: active)` in `ui/src/styles/tokens.css`:
  - Floating glass surfaces (`.pill`, `.tray-flyout`, `.modal-glass`) and solid cards (`.card`, `.card-subtle`, `.item-row`, `.word-chip`, `.notice-banner`) fall back to `background: Canvas`, `color: CanvasText`, `border: 1px solid CanvasText`, with `backdrop-filter: none` and `box-shadow: none`.
  - Buttons, toggles, segmented controls, and sidebar navigation map to `ButtonFace` / `ButtonText` and `Highlight` / `HighlightText` for active/selected states.
