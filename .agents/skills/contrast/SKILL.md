---
name: contrast
description: Verify WCAG contrast ratios (>= 4.5:1) and visual legibility of the Paper & Ink Pill and floating glass surfaces composited over pure white, pure black, and noisy backdrops.
---

# Contrast & Pill Legibility Check (`/contrast`)

## Goal
Ensure the floating Pill (`rgba(255,252,246,.86)` light / `rgba(28,25,21,.86)` dark) and Paper & Ink UI meet `>= 4.5:1` WCAG AA contrast regardless of what window sits behind them.

## Steps
1. **Composite Pill scrim over extreme backdrops:**
   - Light Pill (`rgba(255, 252, 246, 0.86)`) composited over `#FFFFFF` (white) and `#000000` (black).
   - Dark Pill (`rgba(28, 25, 21, 0.86)`) composited over `#FFFFFF` (white) and `#000000` (black).
2. **Check text-to-composited-surface contrast ratios:**
   - Verify `--ink` (`#1B1A17` light / `#F1EBDD` dark) and `--ink-2` (`#4A463E` light / `#C9C1AF` dark) against **every** composited Pill result.
   - Verify Settings solid `--paper` / `--paper-2` pairs and verify Pill font size `>= 13px` and weight `>= 500`.
   - Assert every text/background pair is `>= 4.5:1` (or `>= 3:1` for large UI chrome only).
3. **Visual backdrop check (via Playwright MCP when `ui/` exists):**
   - Render the Pill over white, black, and high-frequency noisy backdrops in both light and dark modes, plus Windows High Contrast fallback, and inspect screenshots.
