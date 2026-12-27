# Ligature Dictionaries & Language Packs

Ligature embeds offline, plain-data frequency dictionaries and bigrams in `ke-core` so spelling correction, context disambiguation, prefix completion, next-word prediction, and local vocabulary preservation require zero network access.

## File Format
Plain UTF-8 text files under `data/`:
- Lines starting with `#` or blank lines are ignored.
- Word packs: `<lowercase_word> <frequency>` (whitespace-separated).
- Bigram pack: `<word1> <word2> <frequency>` (whitespace-separated).
- Duplicate words merge by keeping the highest frequency.

## Bundled Packs
| Pack | File | Entries | Purpose |
|---|---|---|---|
| `en` | [data/en.txt](../data/en.txt) | 65,000 | Standard English frequency dictionary (full inflections) |
| `en-GB` | [data/en-GB.txt](../data/en-GB.txt) | 246 (4,567 B) | Curated British/Commonwealth English spellings (`colour`, `behaviour`, `organise`, `centre`, `programme`, `favour`) |
| `en-NG` | [data/en-NG.txt](../data/en-NG.txt) | 186 | Nigerian English words, foods, places, institutions, and local names (`Adebayo`, `Chinedu`, `Lagos`, `jollof`, `danfo`, `japa`, `Paystack`, `NYSC`) |
| `pcm` | [data/pcm.txt](../data/pcm.txt) | 91 | Nigerian Pidgin vocabulary (`abeg`, `wahala`, `oga`, `sha`, `sef`, `wetin`, `wey`, `dey`) |
| `bigrams` | [data/bigrams.txt](../data/bigrams.txt) | 20,000 | Context-aware autocorrect disambiguation & next-word predictions |

## Upstream Attribution & Licenses
- **`data/en.txt`** and **`data/bigrams.txt`** are derived from Wolf Garbe's **SymSpell** frequency dictionaries (Google Books Ngram intersection with SCOWL):
  - `frequency_dictionary_en_82_765.txt` — https://github.com/wolfgarbe/SymSpell (MIT License)
  - `frequency_bigramdictionary_en_243_342.txt` — https://github.com/wolfgarbe/SymSpell (MIT License)
- Known common typos, non-word collisions (e.g., `ine`), and missing-apostrophe contractions handled explicitly in `crates/ke-core/src/rules.rs` are excluded from `data/en.txt`.

## Memory & Precision Rules
- **Resident budget:** `< 15 MB` total in memory (`SymSpell` CSR tiered index + `BigramIndex` in `ke-core`).
  - Edit-distance-1 deletes are indexed for all 65,000+ words.
  - Edit-distance-2 deletes are indexed for the top 15,000 highest-frequency words.
- **Data only:** Dictionary packs never contain executable scripts or code.
- **Zero false-positive protection:** Exact hits in any enabled pack, productive English inflections (`-s`, `-es`, `-ed`, `-ing`, `-ly`, `-er`, `-est`, `-ness`, `-ment`, `-ful`, `-less`, `-able`, `-ible`, `-ize`/`-ise`), apostrophe contractions/possessives, hyphenated compounds, personal dictionary words, URLs/emails/paths, digits, `snake_case`/`camelCase`, and proper nouns are never auto-corrected.
