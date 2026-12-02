# Ligature Dictionaries & Language Packs

Ligature embeds offline, plain-data frequency dictionaries in `ke-core` so spelling correction and local vocabulary preservation require zero network access.

## File Format
Plain UTF-8 text files under `data/`:
- Lines starting with `#` or blank lines are ignored.
- Each entry is `<lowercase_word> <frequency>` (whitespace-separated).
- Duplicate words merge by keeping the highest frequency.

## Bundled Packs (M3)
| Pack | File | Purpose |
|---|---|---|
| `en` | [data/en.txt](../data/en.txt) | Curated English high-frequency baseline vocabulary |
| `en-NG` | [data/en-NG.txt](../data/en-NG.txt) | Nigerian English words, foods, places, and local names (`Adebayo`, `Chinedu`, `Lagos`, `jollof`, `danfo`, `japa`) |
| `pcm` | [data/pcm.txt](../data/pcm.txt) | Nigerian Pidgin vocabulary (`abeg`, `wahala`, `oga`, `sha`, `sef`, `wetin`, `wey`, `dey`) |

## Memory & Precision Rules
- **Resident budget:** `< 15 MB` in memory (`ke-core`).
- **Data only:** Dictionary packs never contain executable scripts or code.
- **Zero false-positive protection:** Exact hits in any enabled pack, personal dictionary words, URLs/emails/paths, digits, `snake_case`/`camelCase`, and proper nouns are never auto-corrected.
- **License hygiene:** Any third-party word list merged in future releases must record its upstream URL and license here before bundling.
