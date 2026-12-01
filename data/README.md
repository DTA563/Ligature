# Ligature Dictionary & Language Packs (`data/`)

This directory holds offline, compressed frequency word lists and diacritic tables embedded into `ke-core` during M3.

## Planned Packs
- `en`: Standard English frequency word list.
- `en-NG`: Nigerian English vocabulary, local names, and places.
- `pcm`: Nigerian Pidgin (`abeg`, `wahala`, `oga`, `sha`, `sef`, etc.).
- `diacritics`: Optional Yoruba/Igbo dot-below diacritic maps (e.g., `o.` → `ọ`, `s.` → `ṣ`, `i.` → `ị`).

## Requirements
- **Memory budget:** Combined resident dictionary memory in `ke-core` must stay `< 15 MB`.
- **Offline & data-only:** Packs contain plain data only—never executable scripts or code.
- **License hygiene:** Record upstream word list sources and licenses in `docs/DICTIONARIES.md` before bundling.
