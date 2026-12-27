//! Compact offline bigram frequency index for contextual autocorrect and
//! next-word suggestions (`ke-core`).

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::{Arc, OnceLock};

use crate::symspell::SymSpell;

const BIGRAM_PACK: &str = include_str!("../../../data/bigrams.txt");

static DEFAULT_BIGRAMS: OnceLock<Arc<BigramIndex>> = OnceLock::new();

/// Compact CSR-style bigram index keyed by [`SymSpell`] word IDs.
#[derive(Debug, Clone, Default)]
pub struct BigramIndex {
    /// Sorted by `prev_id`; parallel to `ranges`.
    prev_ids: Vec<u32>,
    /// Start/end index into `edges` for each `prev_id`.
    ranges: Vec<(u32, u32)>,
    /// `(next_id, freq)` sorted by `next_id` within each `prev_id` slice.
    edges: Vec<(u32, u32)>,
    /// Fast lookup of `(prev_id -> range index)`.
    prev_map: HashMap<u32, u32>,
}

impl BigramIndex {
    /// Parses `<word1> <word2> <frequency>` lines into a compact index using `dict` word IDs.
    #[must_use]
    pub fn from_str(text: &str, dict: &SymSpell) -> Self {
        let mut grouped: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(w1) = parts.next() else {
                continue;
            };
            let Some(w2) = parts.next() else {
                continue;
            };
            let Some(freq_str) = parts.next() else {
                continue;
            };
            let Ok(freq_u64) = freq_str.parse::<u64>() else {
                continue;
            };
            if freq_u64 == 0 {
                continue;
            }
            let freq = u32::try_from(freq_u64.min(u64::from(u32::MAX))).unwrap_or(u32::MAX);
            let (Some(id1), Some(id2)) = (dict.word_id(w1), dict.word_id(w2)) else {
                continue;
            };
            grouped.entry(id1).or_default().push((id2, freq));
        }

        let mut prev_ids: Vec<u32> = grouped.keys().copied().collect();
        prev_ids.sort_unstable();

        let mut ranges = Vec::with_capacity(prev_ids.len());
        let mut edges = Vec::new();
        let mut prev_map = HashMap::with_capacity(prev_ids.len());

        for (slot, prev_id) in prev_ids.iter().copied().enumerate() {
            let Some(mut list) = grouped.remove(&prev_id) else {
                continue;
            };
            list.sort_unstable_by_key(|&(next_id, _)| next_id);
            // Deduplicate by keeping maximum frequency.
            let mut deduped: Vec<(u32, u32)> = Vec::with_capacity(list.len());
            for (next_id, freq) in list {
                if let Some(last) = deduped.last_mut() {
                    if last.0 == next_id {
                        last.1 = last.1.max(freq);
                        continue;
                    }
                }
                deduped.push((next_id, freq));
            }
            let start = u32::try_from(edges.len()).unwrap_or(u32::MAX);
            edges.extend(deduped);
            let end = u32::try_from(edges.len()).unwrap_or(u32::MAX);
            if let Ok(slot_u32) = u32::try_from(slot) {
                prev_map.insert(prev_id, slot_u32);
            }
            ranges.push((start, end));
        }

        Self {
            prev_ids,
            ranges,
            edges,
            prev_map,
        }
    }

    /// Number of indexed bigram pairs.
    #[must_use]
    pub fn len(&self) -> usize {
        self.edges.len()
    }

    /// Returns `true` when no bigrams are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Returns the frequency of `(prev_id, next_id)` in `< 1 µs`, or `0` if absent.
    #[must_use]
    pub fn freq(&self, prev_id: u32, next_id: u32) -> u32 {
        let Some(&slot) = self.prev_map.get(&prev_id) else {
            return 0;
        };
        let Some(&(start, end)) = self.ranges.get(slot as usize) else {
            return 0;
        };
        let slice = &self.edges[start as usize..end as usize];
        slice
            .binary_search_by_key(&next_id, |&(id, _)| id)
            .ok()
            .and_then(|idx| slice.get(idx))
            .map_or(0, |&(_, freq)| freq)
    }

    /// Returns the strongest next-word ID for `prev_id` only if it clears both
    /// `min_freq` and `min_dominance_ratio` `(num, den)` over the runner-up.
    #[must_use]
    pub fn top_next(
        &self,
        prev_id: u32,
        min_freq: u64,
        min_dominance_ratio: (u64, u64),
    ) -> Option<u32> {
        let &slot = self.prev_map.get(&prev_id)?;
        let &(start, end) = self.ranges.get(slot as usize)?;
        let slice = &self.edges[start as usize..end as usize];
        if slice.is_empty() {
            return None;
        }

        let mut best_id = 0_u32;
        let mut best_freq = 0_u64;
        let mut second_freq = 0_u64;

        for &(next_id, freq_u32) in slice {
            let freq = u64::from(freq_u32);
            if freq > best_freq {
                second_freq = best_freq;
                best_freq = freq;
                best_id = next_id;
            } else if freq > second_freq {
                second_freq = freq;
            }
        }

        if best_freq < min_freq {
            return None;
        }
        if second_freq == 0 {
            return Some(best_id);
        }
        if best_freq.saturating_mul(min_dominance_ratio.1)
            >= second_freq.saturating_mul(min_dominance_ratio.0)
        {
            Some(best_id)
        } else {
            None
        }
    }

    /// Returns up to `n` highest-frequency next-word IDs for `prev_id` clearing `min_freq`.
    #[must_use]
    pub fn top_next_n(&self, prev_id: u32, n: usize, min_freq: u64) -> Vec<u32> {
        if n == 0 {
            return Vec::new();
        }
        let Some(&slot) = self.prev_map.get(&prev_id) else {
            return Vec::new();
        };
        let Some(&(start, end)) = self.ranges.get(slot as usize) else {
            return Vec::new();
        };
        let slice = &self.edges[start as usize..end as usize];
        let mut cands: Vec<(u32, u32)> = slice
            .iter()
            .copied()
            .filter(|&(_, freq)| u64::from(freq) >= min_freq)
            .collect();
        cands.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        cands.into_iter().take(n).map(|(id, _)| id).collect()
    }

    /// Approximate heap footprint in bytes.
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        self.prev_ids.len() * size_of::<u32>()
            + self.ranges.len() * size_of::<(u32, u32)>()
            + self.edges.len() * size_of::<(u32, u32)>()
            + self.prev_map.capacity() * (size_of::<u32>() + size_of::<u32>() + 1)
    }
}

/// Returns a shared handle to the embedded default bigram index.
#[must_use]
pub fn shared_default_bigrams(dict: &SymSpell, is_default_full_dict: bool) -> Arc<BigramIndex> {
    if is_default_full_dict {
        Arc::clone(
            DEFAULT_BIGRAMS.get_or_init(|| Arc::new(BigramIndex::from_str(BIGRAM_PACK, dict))),
        )
    } else {
        Arc::new(BigramIndex::from_str(BIGRAM_PACK, dict))
    }
}
