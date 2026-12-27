//! Compact Tiered SymSpell frequency-ranked typo lookup with morphology guard,
//! QWERTY keyboard-proximity scoring, and optional bigram context ranking.
//!
//! Embeds offline plain-data word frequency packs (`en`, `en-NG`, `pcm`) in a
//! compact CSR index designed to stay well under the 15 MB resident budget.

use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::sync::{Arc, OnceLock};

use crate::bigrams::BigramIndex;
use crate::rules;

const EN_PACK: &str = include_str!("../../../data/en.txt");
const EN_GB_PACK: &str = include_str!("../../../data/en-GB.txt");
const EN_NG_PACK: &str = include_str!("../../../data/en-NG.txt");
const PCM_PACK: &str = include_str!("../../../data/pcm.txt");

const PREFIX_LEN: usize = 7;
const MAX_EDIT_DISTANCE: usize = 2;
/// Only top-N highest-frequency words get edit-distance-2 deletes indexed,
/// keeping resident memory well under 15 MB while covering everyday English.
const DIST2_WORD_LIMIT: usize = 15_000;

static DEFAULT_FULL_DICT: OnceLock<Arc<SymSpell>> = OnceLock::new();

/// Autocorrect aggressiveness preset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Strength {
    Gentle,
    #[default]
    Standard,
    Eager,
}

struct ScoredCandidate<'a> {
    word: &'a str,
    freq: u64,
    dist: usize,
    weighted_cost: u32,
    score: i64,
}

#[derive(Debug, Clone, Copy)]
struct WordEntry {
    offset: u32,
    len: u16,
    freq: u64,
}

/// Compact offline SymSpell index with frozen CSR delete tables and dynamic overlay
/// for runtime personal dictionary additions.
#[derive(Debug, Clone)]
pub struct SymSpell {
    /// Concatenated UTF-8 bytes of all lowercase dictionary words.
    words_arena: String,
    entries: Vec<WordEntry>,
    /// Word IDs sorted lexicographically by word text (O(log N) exact + prefix lookup).
    sorted_ids: Vec<u32>,
    /// Sorted unique FNV-1a 64-bit hashes of indexed prefix deletes.
    del_hashes: Vec<u64>,
    /// CSR offsets into `del_postings` (`len == del_hashes.len() + 1`).
    del_offsets: Vec<u32>,
    /// Word IDs matching each delete hash.
    del_postings: Vec<u32>,
    /// Dynamic overlay for words inserted after `finalize()` (personal words).
    extra_words: HashMap<String, u32>,
    extra_deletes: HashMap<u64, Vec<u32>>,
    finalized: bool,
    /// Minimum frequency among the top ~20k words (gate for dist-2 corrections).
    dist2_freq_floor: u64,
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
            words_arena: String::new(),
            entries: Vec::new(),
            sorted_ids: Vec::new(),
            del_hashes: Vec::new(),
            del_offsets: Vec::new(),
            del_postings: Vec::new(),
            extra_words: HashMap::new(),
            extra_deletes: HashMap::new(),
            finalized: false,
            dist2_freq_floor: 1,
        }
    }

    /// Number of unique words indexed.
    #[must_use]
    pub fn word_count(&self) -> usize {
        self.entries.len()
    }

    /// Approximate resident heap footprint in bytes.
    #[must_use]
    pub fn estimated_bytes(&self) -> usize {
        let arena = self.words_arena.len();
        let entries = self.entries.len() * size_of::<WordEntry>();
        let sorted = self.sorted_ids.len() * size_of::<u32>();
        let hashes = self.del_hashes.len() * size_of::<u64>();
        let offsets = self.del_offsets.len() * size_of::<u32>();
        let postings = self.del_postings.len() * size_of::<u32>();
        let extra = self.extra_words.capacity() * (size_of::<String>() + size_of::<u32>() + 16)
            + self.extra_deletes.capacity() * (size_of::<u64>() + size_of::<Vec<u32>>() + 8);
        arena + entries + sorted + hashes + offsets + postings + extra
    }

    /// Returns the dictionary word string for `id`.
    #[must_use]
    pub fn word_str(&self, id: u32) -> Option<&str> {
        let entry = self.entries.get(id as usize)?;
        let start = entry.offset as usize;
        let end = start.checked_add(usize::from(entry.len))?;
        self.words_arena.get(start..end)
    }

    /// Returns the stable word ID for a lowercase exact dictionary entry.
    #[must_use]
    pub fn word_id(&self, lowercase_word: &str) -> Option<u32> {
        if let Some(&id) = self.extra_words.get(lowercase_word) {
            return Some(id);
        }
        if self.finalized {
            self.sorted_ids
                .binary_search_by(|&id| {
                    let s = self.word_str(id).unwrap_or("");
                    s.cmp(lowercase_word)
                })
                .ok()
                .and_then(|idx| self.sorted_ids.get(idx).copied())
        } else {
            self.entries.iter().enumerate().find_map(|(idx, e)| {
                let start = e.offset as usize;
                let end = start + usize::from(e.len);
                if self.words_arena.get(start..end) == Some(lowercase_word) {
                    u32::try_from(idx).ok()
                } else {
                    None
                }
            })
        }
    }

    /// Returns the unigram frequency for a lowercase exact word, if present.
    #[must_use]
    pub fn word_freq(&self, lowercase_word: &str) -> Option<u64> {
        let id = self.word_id(lowercase_word)?;
        self.entries.get(id as usize).map(|e| e.freq)
    }

    /// Returns `true` if the lowercase word is an exact dictionary entry.
    #[must_use]
    pub fn contains(&self, lowercase_word: &str) -> bool {
        self.word_id(lowercase_word).is_some()
    }

    /// Loads `<word> <frequency>` lines into the index.
    ///
    /// Deduplication keeps the highest frequency. Call [`Self::finalize`] after
    /// loading bulk packs to build the compact CSR delete tables.
    pub fn load_frequency_list(&mut self, text: &str) {
        if self.finalized {
            for raw_line in text.lines() {
                if let Some((word, freq)) = parse_freq_line(raw_line) {
                    self.insert_word(word, freq);
                }
            }
            return;
        }

        // Fast bulk path with temporary map to keep highest frequency without O(N^2) scans.
        let mut seen: HashMap<String, usize> = HashMap::with_capacity(self.entries.len() + 1024);
        for (idx, entry) in self.entries.iter().enumerate() {
            let start = entry.offset as usize;
            let end = start + usize::from(entry.len);
            if let Some(w) = self.words_arena.get(start..end) {
                seen.insert(w.to_string(), idx);
            }
        }

        for raw_line in text.lines() {
            let Some((raw_word, freq)) = parse_freq_line(raw_line) else {
                continue;
            };
            let lower = raw_word.to_lowercase();
            if lower.is_empty() || lower.len() > usize::from(u16::MAX) {
                continue;
            }
            if let Some(&idx) = seen.get(&lower) {
                if self.entries[idx].freq < freq {
                    self.entries[idx].freq = freq;
                }
                continue;
            }
            let Ok(offset) = u32::try_from(self.words_arena.len()) else {
                continue;
            };
            let Ok(len) = u16::try_from(lower.len()) else {
                continue;
            };
            let idx = self.entries.len();
            if u32::try_from(idx).is_err() {
                continue;
            }
            self.words_arena.push_str(&lower);
            self.entries.push(WordEntry { offset, len, freq });
            seen.insert(lower, idx);
        }
    }

    /// Inserts or boosts a word in the dictionary. When called after [`Self::finalize`],
    /// places the word into the small dynamic overlay without rebuilding the CSR tables.
    pub fn insert_word(&mut self, word: &str, freq: u64) {
        let lower = word.trim().to_lowercase();
        if lower.is_empty() || lower.len() > usize::from(u16::MAX) {
            return;
        }

        if let Some(id) = self.word_id(&lower) {
            if let Some(entry) = self.entries.get_mut(id as usize) {
                if entry.freq < freq {
                    entry.freq = freq;
                }
            }
            return;
        }

        let Ok(offset) = u32::try_from(self.words_arena.len()) else {
            return;
        };
        let Ok(len) = u16::try_from(lower.len()) else {
            return;
        };
        let Ok(entry_id) = u32::try_from(self.entries.len()) else {
            return;
        };
        self.words_arena.push_str(&lower);
        self.entries.push(WordEntry { offset, len, freq });

        if self.finalized {
            self.extra_words.insert(lower.clone(), entry_id);
            let prefix = char_prefix(&lower, PREFIX_LEN);
            let mut seen_deletes = HashSet::new();
            seen_deletes.insert(prefix.clone());
            collect_deletes(&prefix, MAX_EDIT_DISTANCE, &mut seen_deletes);
            for del in seen_deletes {
                let hash = fnv1a64(del.as_bytes());
                self.extra_deletes.entry(hash).or_default().push(entry_id);
            }
        }
    }

    /// Compiles loaded entries into sorted lookup vectors and a compact tiered CSR
    /// delete table (dist-1 for all words, dist-2 for the top [`DIST2_WORD_LIMIT`]).
    pub fn finalize(&mut self) {
        let count = self.entries.len();
        let mut sorted_ids: Vec<u32> = (0..count).filter_map(|i| u32::try_from(i).ok()).collect();

        // Sort lexicographically by word bytes in words_arena.
        sorted_ids.sort_unstable_by(|&a, &b| {
            let ea = &self.entries[a as usize];
            let eb = &self.entries[b as usize];
            let sa =
                &self.words_arena[ea.offset as usize..ea.offset as usize + usize::from(ea.len)];
            let sb =
                &self.words_arena[eb.offset as usize..eb.offset as usize + usize::from(eb.len)];
            sa.cmp(sb)
        });
        self.sorted_ids = sorted_ids;

        // Rank word IDs by frequency descending to decide which get dist-2 deletes.
        let mut by_freq: Vec<u32> = (0..count).filter_map(|i| u32::try_from(i).ok()).collect();
        by_freq.sort_unstable_by(|&a, &b| {
            self.entries[b as usize]
                .freq
                .cmp(&self.entries[a as usize].freq)
        });

        let mut is_dist2 = vec![false; count];
        for &id in by_freq.iter().take(DIST2_WORD_LIMIT) {
            is_dist2[id as usize] = true;
        }

        // Minimum frequency gate for accepting edit-distance-2 suggestions (~top 20k words).
        let floor_idx = count.min(20_000).saturating_sub(1);
        self.dist2_freq_floor = by_freq
            .get(floor_idx)
            .and_then(|&id| self.entries.get(id as usize))
            .map_or(1, |e| e.freq);

        // Build flat (hash, word_id) pairs, then sort and pack into CSR.
        let mut pairs: Vec<(u64, u32)> = Vec::with_capacity(count * 8);
        let mut seen_deletes: HashSet<String> = HashSet::with_capacity(32);

        for (idx, (&entry, &use_dist2)) in self.entries.iter().zip(&is_dist2).enumerate() {
            let Ok(id) = u32::try_from(idx) else {
                continue;
            };
            let word = &self.words_arena
                [entry.offset as usize..entry.offset as usize + usize::from(entry.len)];
            let prefix = char_prefix(word, PREFIX_LEN);
            let max_d = if use_dist2 { MAX_EDIT_DISTANCE } else { 1 };

            seen_deletes.clear();
            seen_deletes.insert(prefix.clone());
            collect_deletes(&prefix, max_d, &mut seen_deletes);
            for del in &seen_deletes {
                pairs.push((fnv1a64(del.as_bytes()), id));
            }
        }

        pairs.sort_unstable();
        pairs.dedup();

        let mut del_hashes: Vec<u64> = Vec::new();
        let mut del_offsets: Vec<u32> = Vec::new();
        let mut del_postings: Vec<u32> = Vec::with_capacity(pairs.len());

        let mut prev_hash: Option<u64> = None;
        for (hash, id) in pairs {
            if prev_hash != Some(hash) {
                del_hashes.push(hash);
                del_offsets.push(u32::try_from(del_postings.len()).unwrap_or(u32::MAX));
                prev_hash = Some(hash);
            }
            del_postings.push(id);
        }
        del_offsets.push(u32::try_from(del_postings.len()).unwrap_or(u32::MAX));

        del_hashes.shrink_to_fit();
        del_offsets.shrink_to_fit();
        del_postings.shrink_to_fit();

        self.del_hashes = del_hashes;
        self.del_offsets = del_offsets;
        self.del_postings = del_postings;
        self.extra_words.clear();
        self.extra_deletes.clear();
        self.finalized = true;
    }

    /// Returns `true` if `lower` is in the dictionary, is a known apostrophe contraction,
    /// possessive, hyphenated compound of valid parts, or a productive English inflection
    /// of a known root (so `"honestly"` is never chopped back to `"honest"`).
    #[must_use]
    pub fn is_valid_word_or_inflection(&self, lower: &str) -> bool {
        if lower.is_empty() {
            return true;
        }
        if self.contains(lower) {
            return true;
        }
        if rules::is_known_apostrophe_contraction(lower) {
            return true;
        }
        if let Some(stem) = lower.strip_suffix("'s") {
            if stem.chars().count() >= 2 && self.is_valid_word_or_inflection(stem) {
                return true;
            }
        }
        if lower.contains('-') {
            let parts: Vec<&str> = lower.split('-').collect();
            if parts.len() >= 2
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && self.is_valid_word_or_inflection(p))
            {
                return true;
            }
        }

        // Only apply productive suffix stripping to pure lowercase ASCII alphabetic tokens.
        if lower.len() < 4 || !lower.bytes().all(|b| b.is_ascii_lowercase()) {
            return false;
        }

        self.is_productive_inflection(lower)
    }

    fn is_productive_inflection(&self, w: &str) -> bool {
        let has_root =
            |stem: &str, min_len: usize| -> bool { stem.len() >= min_len && self.contains(stem) };

        // -ly / -ily (e.g., honestly -> honest, happily -> happy)
        if let Some(stem) = w.strip_suffix("ily") {
            if has_root(&format!("{stem}y"), 3) {
                return true;
            }
        }
        if let Some(stem) = w.strip_suffix("ly") {
            if has_root(stem, 3) || (stem.ends_with("al") && has_root(stem, 4)) {
                return true;
            }
        }

        // -s / -es / -ies (e.g., complaints -> complaint, areas -> area, boxes -> box)
        if let Some(stem) = w.strip_suffix("ies") {
            if has_root(&format!("{stem}y"), 3) {
                return true;
            }
        }
        if let Some(stem) = w.strip_suffix("es") {
            if has_root(stem, 3)
                && (stem.ends_with('s')
                    || stem.ends_with('x')
                    || stem.ends_with('z')
                    || stem.ends_with("ch")
                    || stem.ends_with("sh")
                    || stem.ends_with('o'))
            {
                return true;
            }
        }
        if let Some(stem) = w.strip_suffix('s') {
            if !stem.ends_with('s') && has_root(stem, 3) {
                return true;
            }
        }

        // Helper: returns true if `stem` ends with a single ASCII consonant `c` and the
        // doubled-consonant spelling `{stem}{c}{suf}` is already in the dictionary
        // (so `occured` is NOT shielded when `occurred` exists).
        let has_doubled_variant = |stem: &str, suf: &str| -> bool {
            let bytes = stem.as_bytes();
            let Some(&last) = bytes.last() else {
                return false;
            };
            if !last.is_ascii_lowercase() || matches!(last, b'a' | b'e' | b'i' | b'o' | b'u') {
                return false;
            }
            if bytes.len() >= 2 && bytes[bytes.len() - 2] == last {
                return false;
            }
            self.contains(&format!("{stem}{}{suf}", char::from(last)))
        };

        // Helper: returns true if `stem` ends with `'e'` and the drop-`e` spelling
        // `{stem_without_e}{suf}` is already in the dictionary (so `makeing` -> `making`).
        let has_dropped_e_variant = |stem: &str, suf: &str| -> bool {
            stem.strip_suffix('e')
                .is_some_and(|no_e| self.contains(&format!("{no_e}{suf}")))
        };

        // -ed / -ied / doubled consonant / drop-e (e.g., improved -> improve, stopped -> stop)
        if let Some(stem) = w.strip_suffix("ied") {
            if has_root(&format!("{stem}y"), 3) {
                return true;
            }
        }
        if let Some(stem) = w.strip_suffix("ed") {
            if !has_doubled_variant(stem, "ed")
                && !has_dropped_e_variant(stem, "ed")
                && (has_root(stem, 3) || has_root(&format!("{stem}e"), 3))
            {
                return true;
            }
            if let Some(short) = undouble_trailing(stem) {
                if has_root(short, 3) {
                    return true;
                }
            }
        }

        // -ing / doubled consonant / drop-e (e.g., interacting -> interact, typing -> type)
        if let Some(stem) = w.strip_suffix("ing") {
            if !has_doubled_variant(stem, "ing")
                && !has_dropped_e_variant(stem, "ing")
                && (has_root(stem, 3) || has_root(&format!("{stem}e"), 3))
            {
                return true;
            }
            if let Some(short) = undouble_trailing(stem) {
                if has_root(short, 3) {
                    return true;
                }
            }
        }

        // -er / -est / -ier / -iest
        for (y_suf, suf) in [("ier", "er"), ("iest", "est")] {
            if let Some(stem) = w.strip_suffix(y_suf) {
                // Require `-y` root len >= 4 so archaic 3-letter `thy` never shields `thier`.
                if has_root(&format!("{stem}y"), 4) {
                    return true;
                }
            }
            if let Some(stem) = w.strip_suffix(suf) {
                if !has_doubled_variant(stem, suf)
                    && !has_dropped_e_variant(stem, suf)
                    && (has_root(stem, 3) || has_root(&format!("{stem}e"), 3))
                {
                    return true;
                }
                if let Some(short) = undouble_trailing(stem) {
                    if has_root(short, 3) {
                        return true;
                    }
                }
            }
        }

        // -ness / -iness, -ful / -iful, -ment, -less, -able, -ible, -ish
        for (y_suf, suf) in [("iness", "ness"), ("iful", "ful")] {
            if let Some(stem) = w.strip_suffix(y_suf) {
                if has_root(&format!("{stem}y"), 3) {
                    return true;
                }
            }
            if let Some(stem) = w.strip_suffix(suf) {
                if has_root(stem, 3) {
                    return true;
                }
            }
        }
        for suf in ["ment", "less", "able", "ible", "ish"] {
            if let Some(stem) = w.strip_suffix(suf) {
                if has_root(stem, 3) || has_root(&format!("{stem}e"), 3) {
                    return true;
                }
            }
        }

        // -ize / -ise / -ized / -ised / -izing / -ising
        for suf in ["izing", "ising", "ized", "ised", "ize", "ise"] {
            if let Some(stem) = w.strip_suffix(suf) {
                if has_root(stem, 3) {
                    return true;
                }
            }
        }

        false
    }

    /// Looks up a likely typo correction for `word` without bigram context.
    #[must_use]
    pub fn lookup(&self, word: &str, strength: Strength) -> Option<String> {
        self.lookup_with_context(word, strength, None, None)
    }

    /// Looks up a likely typo correction for `word` using QWERTY keyboard-proximity
    /// scoring, repeated-key collapse, suffix-amputation penalties, and optional bigram context.
    #[must_use]
    pub fn lookup_with_context(
        &self,
        word: &str,
        strength: Strength,
        prev_word_id: Option<u32>,
        bigrams: Option<&BigramIndex>,
    ) -> Option<String> {
        let lower = word.to_lowercase();
        let query_chars: Vec<char> = lower.chars().collect();
        let scored = self.scored_candidates(&lower, &query_chars, strength, prev_word_id, bigrams);
        let top = scored.first()?;

        if self.is_blocked_single_char_truncation(&lower, &query_chars, top) {
            return None;
        }

        if scored.len() == 1 {
            return Some(top.word.to_string());
        }

        let second = &scored[1];
        let margin = top.score - second.score;
        let required_margin: i64 = match (strength, top.dist) {
            (Strength::Gentle, 1) => 420,
            (Strength::Standard, 1) => 180,
            (Strength::Eager, 1) => 80,
            (Strength::Standard, 2) => 320,
            (Strength::Eager, 2) => 140,
            _ => return None,
        };

        if margin >= required_margin {
            Some(top.word.to_string())
        } else {
            None
        }
    }

    /// Returns up to `n` ranked typo correction candidates for `word` without the
    /// auto-fix margin gate (while preserving valid-word, inflection, and dist-2 safety checks).
    #[must_use]
    pub fn lookup_candidates(
        &self,
        word: &str,
        strength: Strength,
        prev_word_id: Option<u32>,
        bigrams: Option<&BigramIndex>,
        n: usize,
    ) -> Vec<String> {
        if n == 0 {
            return Vec::new();
        }
        let lower = word.to_lowercase();
        let query_chars: Vec<char> = lower.chars().collect();
        let scored = self.scored_candidates(&lower, &query_chars, strength, prev_word_id, bigrams);
        if let Some(top) = scored.first() {
            if scored.len() == 1
                && self.is_blocked_single_char_truncation(&lower, &query_chars, top)
            {
                return Vec::new();
            }
        }
        scored
            .into_iter()
            .take(n)
            .map(|c| c.word.to_string())
            .collect()
    }

    fn is_blocked_single_char_truncation(
        &self,
        lower: &str,
        query_chars: &[char],
        top: &ScoredCandidate<'_>,
    ) -> bool {
        top.dist == 1
            && query_chars.len() == top.word.chars().count() + 1
            && lower.starts_with(top.word)
            && is_common_single_char_suffix(query_chars.last().copied().unwrap_or('\0'))
            && top.weighted_cost >= 100
            && top.freq < self.dist2_freq_floor
    }

    fn scored_candidates(
        &self,
        lower: &str,
        query_chars: &[char],
        strength: Strength,
        prev_word_id: Option<u32>,
        bigrams: Option<&BigramIndex>,
    ) -> Vec<ScoredCandidate<'_>> {
        if self.is_valid_word_or_inflection(lower) {
            return Vec::new();
        }
        if query_chars.len() < 3 {
            return Vec::new();
        }
        if lower.contains('\'') || lower.contains('-') {
            return Vec::new();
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

        let query_prefix = char_prefix(lower, PREFIX_LEN);
        let mut query_deletes = HashSet::with_capacity(28);
        query_deletes.insert(query_prefix.clone());
        collect_deletes(&query_prefix, max_dist, &mut query_deletes);

        let mut candidate_ids: HashSet<u32> = HashSet::with_capacity(64);
        for del in &query_deletes {
            let hash = fnv1a64(del.as_bytes());
            if let Ok(bucket_idx) = self.del_hashes.binary_search(&hash) {
                let start = self.del_offsets[bucket_idx] as usize;
                let end = self.del_offsets[bucket_idx + 1] as usize;
                for &id in &self.del_postings[start..end] {
                    candidate_ids.insert(id);
                }
            }
            if let Some(extra_ids) = self.extra_deletes.get(&hash) {
                for &id in extra_ids {
                    candidate_ids.insert(id);
                }
            }
        }

        let mut scored: Vec<ScoredCandidate<'_>> = Vec::new();

        for id in candidate_ids {
            let Some(entry) = self.entries.get(id as usize) else {
                continue;
            };
            let Some(dict_word) = self.word_str(id) else {
                continue;
            };
            if dict_word.len() < 2 {
                continue;
            }
            let dict_chars: Vec<char> = dict_word.chars().collect();
            if query_chars.len().abs_diff(dict_chars.len()) > max_dist {
                continue;
            }

            let dist = osa_distance(query_chars, &dict_chars, max_dist);
            if dist == 0 || dist > max_dist {
                continue;
            }

            let weighted_cost =
                compute_weighted_edit_cost(query_chars, &dict_chars, lower, dict_word);

            if dist == 2 {
                let cost_cap = match strength {
                    Strength::Gentle => 0,
                    Strength::Standard => 165,
                    Strength::Eager => 200,
                };
                if weighted_cost > cost_cap {
                    continue;
                }
                if entry.freq < self.dist2_freq_floor && weighted_cost > 115 {
                    continue;
                }
                if query_chars.len() >= dict_chars.len() + 2
                    && lower.starts_with(dict_word)
                    && weighted_cost > 115
                {
                    continue;
                }
            }

            let unigram_score = log_score(entry.freq);
            let bigram_boost = match (prev_word_id, bigrams) {
                (Some(prev_id), Some(bg)) => {
                    let bf = bg.freq(prev_id, id);
                    if bf > 0 {
                        (log_score(u64::from(bf)) * 3) / 4 + 250
                    } else {
                        0
                    }
                }
                _ => 0,
            };

            let cost_penalty = i64::from(weighted_cost) * 14;
            let total_score = unigram_score + bigram_boost - cost_penalty;

            scored.push(ScoredCandidate {
                word: dict_word,
                freq: entry.freq,
                dist,
                weighted_cost,
                score: total_score,
            });
        }

        scored.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.weighted_cost.cmp(&b.weighted_cost))
                .then_with(|| b.freq.cmp(&a.freq))
        });
        scored
    }

    /// Suggests the highest-ranked word completion for a lowercase alphabetic prefix
    /// of length `>= 4` (e.g., `"disapp"` -> `"disappointed"`).
    #[must_use]
    pub fn suggest_prefix(
        &self,
        prefix_lower: &str,
        prev_word_id: Option<u32>,
        bigrams: Option<&BigramIndex>,
    ) -> Option<String> {
        self.suggest_prefix_n(prefix_lower, prev_word_id, bigrams, 1)
            .into_iter()
            .next()
    }

    /// Suggests up to `n` ranked word completions for a lowercase alphabetic prefix
    /// of length `>= 4`, sorted by unigram + bigram score descending.
    #[must_use]
    pub fn suggest_prefix_n(
        &self,
        prefix_lower: &str,
        prev_word_id: Option<u32>,
        bigrams: Option<&BigramIndex>,
        n: usize,
    ) -> Vec<String> {
        if n == 0 || !self.finalized || prefix_lower.len() < 4 {
            return Vec::new();
        }
        if !prefix_lower.bytes().all(|b| b.is_ascii_lowercase()) {
            return Vec::new();
        }

        let min_len = prefix_lower.len() + 2;
        let start = self
            .sorted_ids
            .partition_point(|&id| self.word_str(id).unwrap_or("") < prefix_lower);

        let min_freq = self.dist2_freq_floor;
        let mut ranked: Vec<(i64, u64, &str)> = Vec::new();

        for &id in self.sorted_ids[start..].iter().take(500) {
            let Some(cand) = self.word_str(id) else {
                continue;
            };
            if !cand.starts_with(prefix_lower) {
                break;
            }
            if cand.len() < min_len {
                continue;
            }
            let Some(entry) = self.entries.get(id as usize) else {
                continue;
            };
            if entry.freq < min_freq {
                continue;
            }

            let bigram_boost = match (prev_word_id, bigrams) {
                (Some(prev_id), Some(bg)) => {
                    let bf = bg.freq(prev_id, id);
                    if bf > 0 {
                        log_score(u64::from(bf)) + 400
                    } else {
                        0
                    }
                }
                _ => 0,
            };

            let score = log_score(entry.freq) + bigram_boost;
            ranked.push((score, entry.freq, cand));
        }

        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        ranked
            .into_iter()
            .take(n)
            .map(|(_, _, w)| w.to_string())
            .collect()
    }
}

/// Builds the default embedded dictionary from `data/en.txt` and optional Commonwealth/Nigerian packs.
#[must_use]
pub fn default_dictionary(enable_en_gb: bool, enable_en_ng: bool, enable_pcm: bool) -> SymSpell {
    let mut dict = SymSpell::new();
    dict.load_frequency_list(EN_PACK);
    if enable_en_gb {
        dict.load_frequency_list(EN_GB_PACK);
    }
    if enable_en_ng {
        dict.load_frequency_list(EN_NG_PACK);
    }
    if enable_pcm {
        dict.load_frequency_list(PCM_PACK);
    }
    dict.finalize();
    dict
}

/// Returns a shared handle to the embedded dictionary, caching the default full pack.
#[must_use]
pub fn shared_default_dictionary(
    enable_en_gb: bool,
    enable_en_ng: bool,
    enable_pcm: bool,
) -> Arc<SymSpell> {
    if enable_en_gb && enable_en_ng && enable_pcm {
        Arc::clone(DEFAULT_FULL_DICT.get_or_init(|| Arc::new(default_dictionary(true, true, true))))
    } else {
        Arc::new(default_dictionary(enable_en_gb, enable_en_ng, enable_pcm))
    }
}

fn parse_freq_line(raw_line: &str) -> Option<(&str, u64)> {
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let mut parts = line.split_whitespace();
    let word = parts.next()?;
    let freq = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1)
        .max(1);
    Some((word, freq))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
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

fn undouble_trailing(stem: &str) -> Option<&str> {
    let bytes = stem.as_bytes();
    if bytes.len() < 2 {
        return None;
    }
    let last = bytes[bytes.len() - 1];
    let prev = bytes[bytes.len() - 2];
    if last == prev
        && last.is_ascii_lowercase()
        && !matches!(last, b'a' | b'e' | b'i' | b'o' | b'u')
    {
        stem.get(..stem.len() - 1)
    } else {
        None
    }
}

const fn is_common_single_char_suffix(ch: char) -> bool {
    matches!(ch, 's' | 'd' | 'r' | 'y')
}

/// Deterministic integer log-scale frequency score (`ln(freq + 1) * 100`).
fn log_score(freq: u64) -> i64 {
    let v = (freq.saturating_add(1)) as f64;
    (v.ln() * 100.0) as i64
}

/// US QWERTY staggered key coordinates `(row, col_x10)` for proximity scoring.
const fn qwerty_pos(ch: char) -> Option<(i32, i32)> {
    match ch {
        'q' => Some((0, 0)),
        'w' => Some((0, 10)),
        'e' => Some((0, 20)),
        'r' => Some((0, 30)),
        't' => Some((0, 40)),
        'y' => Some((0, 50)),
        'u' => Some((0, 60)),
        'i' => Some((0, 70)),
        'o' => Some((0, 80)),
        'p' => Some((0, 90)),
        'a' => Some((10, 3)),
        's' => Some((10, 13)),
        'd' => Some((10, 23)),
        'f' => Some((10, 33)),
        'g' => Some((10, 43)),
        'h' => Some((10, 53)),
        'j' => Some((10, 63)),
        'k' => Some((10, 73)),
        'l' => Some((10, 83)),
        'z' => Some((20, 8)),
        'x' => Some((20, 18)),
        'c' => Some((20, 28)),
        'v' => Some((20, 38)),
        'b' => Some((20, 48)),
        'n' => Some((20, 58)),
        'm' => Some((20, 68)),
        _ => None,
    }
}

const fn is_qwerty_adjacent(a: char, b: char) -> bool {
    let (Some((r1, c1)), Some((r2, c2))) = (qwerty_pos(a), qwerty_pos(b)) else {
        return false;
    };
    let dr = r1 - r2;
    let dc = c1 - c2;
    // Distance <= 1.45 key pitches -> squared <= 210 in x10 units.
    (dr * dr + dc * dc) <= 210
}

/// Computes weighted edit cost where `100` ≈ one standard edit, adjacent QWERTY
/// substitutions cost `55`, transpositions cost `60`, and repeated/doubled-letter
/// bounce/omission errors cost `50`.
fn compute_weighted_edit_cost(query: &[char], dict: &[char], q_str: &str, d_str: &str) -> u32 {
    let m = query.len();
    let n = dict.len();
    let stride = n + 1;
    let mut dp = vec![0_u32; (m + 1) * stride];

    for i in 0..=m {
        dp[i * stride] = (i as u32) * 100;
    }
    for (j, cell) in dp.iter_mut().enumerate().take(n + 1) {
        *cell = (j as u32) * 100;
    }

    for i in 1..=m {
        for j in 1..=n {
            let qa = query[i - 1];
            let db = dict[j - 1];

            let del_cost = if (i > 1 && query[i - 2] == qa) || (i < m && query[i] == qa) {
                50
            } else {
                100
            };
            let ins_cost = if (j > 1 && dict[j - 2] == db) || (j < n && dict[j] == db) {
                50
            } else {
                100
            };
            let sub_cost = if qa == db {
                0
            } else if is_qwerty_adjacent(qa, db) {
                55
            } else {
                100
            };

            let del = dp[(i - 1) * stride + j] + del_cost;
            let ins = dp[i * stride + (j - 1)] + ins_cost;
            let sub = dp[(i - 1) * stride + (j - 1)] + sub_cost;
            let mut val = del.min(ins).min(sub);

            if i > 1 && j > 1 && query[i - 1] == dict[j - 2] && query[i - 2] == dict[j - 1] {
                let trans = dp[(i - 2) * stride + (j - 2)] + 60;
                val = val.min(trans);
            }
            dp[i * stride + j] = val;
        }
    }

    let mut cost = dp[m * stride + n];

    // Penalize first-character mismatch unless adjacent QWERTY key or leading transposition.
    if !query.is_empty() && !dict.is_empty() && query[0] != dict[0] {
        let leading_trans = m >= 2 && n >= 2 && query[0] == dict[1] && query[1] == dict[0];
        if !leading_trans && !is_qwerty_adjacent(query[0], dict[0]) {
            cost = cost.saturating_add(35);
        }
    }

    // Penalize chopping a common English suffix off the end of a typed word.
    if m > n && q_str.starts_with(d_str) {
        let tail = &q_str[d_str.len()..];
        if matches!(tail, "s" | "es" | "d" | "ed" | "ly" | "er" | "ing") {
            cost = cost.saturating_add(90);
        }
    }

    cost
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
    use std::time::Instant;

    #[test]
    fn default_dictionary_size_memory_latency_and_accuracy() {
        let dict = shared_default_dictionary(true, true, true);
        let bg = crate::bigrams::shared_default_bigrams(&dict, true);

        assert!(
            dict.word_count() >= 50_000,
            "expected >= 50,000 words, got {}",
            dict.word_count()
        );
        let total_bytes = dict.estimated_bytes() + bg.estimated_bytes();
        assert!(
            total_bytes < 15 * 1024 * 1024,
            "dictionary + bigram RAM exceeded 15 MB budget: {} bytes",
            total_bytes
        );

        let start = Instant::now();
        let _ = dict.lookup_with_context("definately", Strength::Standard, None, Some(&bg));
        assert!(
            start.elapsed().as_millis() < 5,
            "lookup exceeded 5 ms budget: {:?}",
            start.elapsed()
        );

        // Classic typos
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

        // User's reported real-world words & typos
        for valid in [
            "honestly",
            "currently",
            "areas",
            "improved",
            "complaints",
            "spellings",
            "disappointing",
            "punctuation",
            "suggesting",
            "envisioned",
            "interacting",
            "abeg",
            "wahala",
            "adebayo",
            "jollof",
        ] {
            assert_eq!(
                dict.lookup(valid, Strength::Eager),
                None,
                "valid word '{valid}' must never be autocorrected"
            );
        }

        assert_eq!(
            dict.lookup("tryong", Strength::Standard).as_deref(),
            Some("trying")
        );
        assert_eq!(
            dict.lookup("spelllings", Strength::Standard).as_deref(),
            Some("spellings")
        );
        assert_eq!(
            dict.lookup("disapointing", Strength::Standard).as_deref(),
            Some("disappointing")
        );

        // Context-aware bigram disambiguation
        let just_id = dict.word_id("just");
        assert_eq!(
            dict.lookup_with_context("ine", Strength::Standard, just_id, Some(&bg))
                .as_deref(),
            Some("one")
        );
        let am_id = dict.word_id("am");
        assert_eq!(
            dict.lookup_with_context("tryong", Strength::Standard, am_id, Some(&bg))
                .as_deref(),
            Some("trying")
        );

        // Prefix completion (unigram + bigram context disambiguation)
        assert_eq!(
            dict.suggest_prefix("disapp", None, Some(&bg)).as_deref(),
            Some("disappointed")
        );
        let still_id = dict.word_id("still");
        assert_eq!(
            dict.suggest_prefix("disapp", still_id, Some(&bg))
                .as_deref(),
            Some("disappointing")
        );
        assert!(dict
            .lookup_candidates("tryong", Strength::Standard, None, Some(&bg), 3)
            .iter()
            .any(|c| c == "trying"));
        assert!(dict.suggest_prefix_n("disapp", None, Some(&bg), 3).len() >= 2);
    }
}
