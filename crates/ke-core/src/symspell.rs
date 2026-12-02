//! Pure-Rust SymSpell frequency-ranked typo lookup.
//!
//! Embeds offline plain-data word frequency packs (`en`, `en-NG`, `pcm`) and
//! resolves edit-distance <= 2 candidates using Optimal String Alignment
//! (Damerau-Levenshtein) with strength-dependent ambiguity thresholds.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

const EN_PACK: &str = include_str!("../../../data/en.txt");
const EN_NG_PACK: &str = include_str!("../../../data/en-NG.txt");
const PCM_PACK: &str = include_str!("../../../data/pcm.txt");

static DEFAULT_FULL_DICT: OnceLock<Arc<SymSpell>> = OnceLock::new();

/// Autocorrect aggressiveness preset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Strength {
    Gentle,
    #[default]
    Standard,
    Eager,
}

/// Compact offline SymSpell index.
#[derive(Debug, Clone)]
pub struct SymSpell {
    entries: Vec<(String, u64)>,
    exact: HashMap<String, usize>,
    deletes: HashMap<String, Vec<u32>>,
    prefix_len: usize,
    max_edit_distance: usize,
}

impl Default for SymSpell {
    fn default() -> Self {
        Self::new()
    }
}

impl SymSpell {
    /// Creates an empty [`SymSpell`] index.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            exact: HashMap::new(),
            deletes: HashMap::new(),
            prefix_len: 7,
            max_edit_distance: 2,
        }
    }

    /// Number of unique words indexed.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the lowercase word is an exact dictionary entry.
    #[must_use]
    pub fn contains(&self, lowercase_word: &str) -> bool {
        self.exact.contains_key(lowercase_word)
    }

    /// Loads `<word> <frequency>` lines into the index.
    pub fn load_frequency_list(&mut self, text: &str) {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(word) = parts.next() else {
                continue;
            };
            let freq = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(1)
                .max(1);
            self.insert_word(word, freq);
        }
    }

    /// Inserts or boosts a word in the dictionary and indexes its prefix deletes.
    pub fn insert_word(&mut self, word: &str, freq: u64) {
        let lower = word.trim().to_lowercase();
        if lower.is_empty() {
            return;
        }

        if let Some(&idx) = self.exact.get(&lower) {
            if self.entries[idx].1 < freq {
                self.entries[idx].1 = freq;
            }
            return;
        }

        let Ok(entry_id) = u32::try_from(self.entries.len()) else {
            return;
        };
        let idx = self.entries.len();
        self.entries.push((lower.clone(), freq));
        self.exact.insert(lower.clone(), idx);

        let prefix = char_prefix(&lower, self.prefix_len);
        let mut seen_deletes = HashSet::new();
        seen_deletes.insert(prefix.clone());
        collect_deletes(&prefix, self.max_edit_distance, &mut seen_deletes);

        for del in seen_deletes {
            self.deletes.entry(del).or_default().push(entry_id);
        }
    }

    /// Looks up a likely typo correction for `word` at the configured [`Strength`].
    ///
    /// Returns `None` if `word` is already in the dictionary, shorter than 3
    /// characters, or ambiguous under the active confidence thresholds.
    #[must_use]
    pub fn lookup(&self, word: &str, strength: Strength) -> Option<String> {
        let lower = word.to_lowercase();
        if self.exact.contains_key(&lower) {
            return None;
        }

        let query_chars: Vec<char> = lower.chars().collect();
        if query_chars.len() < 3 {
            return None;
        }

        let max_dist = match strength {
            Strength::Gentle => 1,
            Strength::Standard => {
                if query_chars.len() >= 5 {
                    2
                } else {
                    1
                }
            }
            Strength::Eager => {
                if query_chars.len() >= 4 {
                    2
                } else {
                    1
                }
            }
        };

        let query_prefix = char_prefix(&lower, self.prefix_len);
        let mut query_deletes = HashSet::new();
        query_deletes.insert(query_prefix.clone());
        collect_deletes(&query_prefix, max_dist, &mut query_deletes);

        let mut candidate_ids = HashSet::new();
        for del in &query_deletes {
            if let Some(ids) = self.deletes.get(del) {
                for &id in ids {
                    candidate_ids.insert(id);
                }
            }
        }

        let mut best_dist = usize::MAX;
        let mut matches_at_best: Vec<(&str, u64)> = Vec::new();

        for id in candidate_ids {
            let Some((dict_word, freq)) = self.entries.get(id as usize) else {
                continue;
            };
            let dict_chars: Vec<char> = dict_word.chars().collect();
            if query_chars.len().abs_diff(dict_chars.len()) > max_dist {
                continue;
            }

            let dist = osa_distance(&query_chars, &dict_chars, max_dist);
            if dist > max_dist {
                continue;
            }

            if dist < best_dist {
                best_dist = dist;
                matches_at_best.clear();
                matches_at_best.push((dict_word.as_str(), *freq));
            } else if dist == best_dist {
                matches_at_best.push((dict_word.as_str(), *freq));
            }
        }

        if matches_at_best.is_empty() {
            return None;
        }

        matches_at_best.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        let (top_word, top_freq) = matches_at_best[0];

        if matches_at_best.len() == 1 {
            return Some(top_word.to_string());
        }

        let second_freq = matches_at_best[1].1.max(1);
        let required_num_over_den: (u64, u64) = match (strength, best_dist) {
            (Strength::Gentle, 1) => (5, 1),
            (Strength::Standard, 1) => (5, 2), // 2.5x
            (Strength::Eager, 1) => (3, 2),    // 1.5x
            (Strength::Standard, 2) => (4, 1), // 4.0x
            (Strength::Eager, 2) => (2, 1),    // 2.0x
            _ => return None,
        };

        if top_freq.saturating_mul(required_num_over_den.1)
            >= second_freq.saturating_mul(required_num_over_den.0)
        {
            Some(top_word.to_string())
        } else {
            None
        }
    }
}

/// Builds the default embedded dictionary from `data/en.txt` and optional Nigerian packs.
#[must_use]
pub fn default_dictionary(enable_en_ng: bool, enable_pcm: bool) -> SymSpell {
    let mut dict = SymSpell::new();
    dict.load_frequency_list(EN_PACK);
    if enable_en_ng {
        dict.load_frequency_list(EN_NG_PACK);
    }
    if enable_pcm {
        dict.load_frequency_list(PCM_PACK);
    }
    dict
}

/// Returns a shared handle to the embedded dictionary, caching the default full pack.
#[must_use]
pub fn shared_default_dictionary(enable_en_ng: bool, enable_pcm: bool) -> Arc<SymSpell> {
    if enable_en_ng && enable_pcm {
        Arc::clone(DEFAULT_FULL_DICT.get_or_init(|| Arc::new(default_dictionary(true, true))))
    } else {
        Arc::new(default_dictionary(enable_en_ng, enable_pcm))
    }
}

fn char_prefix(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn collect_deletes(word: &str, max_dist: usize, out: &mut HashSet<String>) {
    if max_dist == 0 {
        return;
    }
    let chars: Vec<char> = word.chars().collect();
    if chars.len() <= 1 {
        return;
    }
    for skip in 0..chars.len() {
        let deleted: String = chars
            .iter()
            .enumerate()
            .filter_map(|(idx, &ch)| if idx == skip { None } else { Some(ch) })
            .collect();
        if out.insert(deleted.clone()) && max_dist > 1 {
            collect_deletes(&deleted, max_dist - 1, out);
        }
    }
}

/// Optimal String Alignment (restricted Damerau-Levenshtein) distance.
///
/// Adjacent character transpositions count as edit distance 1.
fn osa_distance(a: &[char], b: &[char], max_dist: usize) -> usize {
    let m = a.len();
    let n = b.len();
    if m.abs_diff(n) > max_dist {
        return max_dist + 1;
    }

    let stride = n + 1;
    let mut dp = vec![0_usize; (m + 1) * stride];

    for i in 0..=m {
        dp[i * stride] = i;
    }
    for (j, cell) in dp.iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }

    for i in 1..=m {
        let mut row_min = usize::MAX;
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let del = dp[(i - 1) * stride + j] + 1;
            let ins = dp[i * stride + (j - 1)] + 1;
            let sub = dp[(i - 1) * stride + (j - 1)] + cost;
            let mut val = del.min(ins).min(sub);

            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                let trans = dp[(i - 2) * stride + (j - 2)] + 1;
                val = val.min(trans);
            }

            dp[i * stride + j] = val;
            row_min = row_min.min(val);
        }
        if row_min > max_dist + 1 {
            return max_dist + 1;
        }
    }

    dp[m * stride + n]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_dictionary_fixes_typos_and_preserves_local_packs() {
        let dict = default_dictionary(true, true);
        assert!(dict.word_count() > 500);

        assert_eq!(
            dict.lookup("teh", Strength::Standard).as_deref(),
            Some("the")
        );
        assert_eq!(
            dict.lookup("taht", Strength::Standard).as_deref(),
            Some("that")
        );
        assert_eq!(
            dict.lookup("recieve", Strength::Standard).as_deref(),
            Some("receive")
        );
        assert_eq!(
            dict.lookup("definately", Strength::Standard).as_deref(),
            Some("definitely")
        );
        assert_eq!(
            dict.lookup("publically", Strength::Standard).as_deref(),
            Some("publicly")
        );

        // Exact Nigerian English & Pidgin words return None (untouched).
        assert_eq!(dict.lookup("abeg", Strength::Eager), None);
        assert_eq!(dict.lookup("wahala", Strength::Eager), None);
        assert_eq!(dict.lookup("adebayo", Strength::Eager), None);
        assert_eq!(dict.lookup("jollof", Strength::Eager), None);
    }
}
