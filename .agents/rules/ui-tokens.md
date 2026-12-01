# Paper & Ink UI Design Tokens

1. **Strict palette & tokens:** Use only the Paper & Ink design system defined in `Planning/02-ui-design-system.md` (`--paper`, `--paper-2`, `--ink`, `--ink-2`, `--ink-3`, `--vermilion`, `--indigo`, `--ok`, `--warn`, `--glass`, `--glass-line`, `--blur`, `--r-1`, `--r-pill`, `--shadow`).
2. **Typography (bundled locally, OFL):** Display/headings in **Fraunces**, UI copy in **Hanken Grotesk**, dictionary/code tokens in **Geist Mono** (or JetBrains Mono), plus optional **OpenDyslexic** toggle.
3. **Surface discipline:** Reserve glass (`rgba(..., .86)` + blur) for floating surfaces (the Pill, tray flyout, dialogs); keep Settings panels solid paper (with Win 11 Mica base on the window).
4. **Pill legibility:** Pill text must be `>= 13px` with font-weight `>= 500`. Always verify contrast (`>= 4.5:1`) against **both** pure white (`#FFFFFF`) and pure black (`#000000`) backdrops using the `contrast` skill.
5. **Anti-slop:** No generic purple/blue AI gradients, no stock keyboard illustrations, no emoji icons, no repetitive stat card grids, no looping animations. Respect `prefers-reduced-motion`.
