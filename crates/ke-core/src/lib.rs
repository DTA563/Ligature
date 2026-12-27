//! Pure-Rust typing decision engine for Ligature.
//!
//! This crate performs zero OS calls, zero disk I/O, and zero network I/O.
//! Typed characters live only in a RAM-only [`WordBuffer`] capped at
//! [`MAX_BUFFER_CHARS`] (32) characters and are explicitly zeroised on clear
//! and drop.

pub mod bigrams;
pub mod rules;
pub mod symspell;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{compiler_fence, Ordering};
use std::sync::Arc;

pub use symspell::Strength;

/// Maximum number of Unicode scalar values held in the active word buffer.
pub const MAX_BUFFER_CHARS: usize = 32;

/// Logical key event passed from an input backend into [`Engine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCode {
    /// A translated printable Unicode character.
    Char(char),
    /// Spacebar.
    Space,
    /// Backspace key.
    Backspace,
    /// Enter / Return key.
    Enter,
    /// Tab key.
    Tab,
    /// Escape key.
    Escape,
    /// Navigation or cursor-moving key (arrows, Home, End, PgUp, PgDn).
    Navigation,
    /// Explicit Pill alternative selection (`Ctrl+2` or `Ctrl+3`).
    PickSuggestion(u8),
    /// Foreground focus changed to another window or control.
    FocusLost,
}

/// Modifier state accompanying a key event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub win: bool,
}

impl Modifiers {
    /// Returns `true` when any shortcut modifier (Ctrl, Alt, or Win) is held.
    #[must_use]
    pub const fn any_shortcut(self) -> bool {
        self.ctrl || self.alt || self.win
    }
}

/// A single key-down input event translated for `ke-core`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: KeyCode,
    pub modifiers: Modifiers,
    /// Monotonic sequence ID assigned by the input layer to guard against stale edits.
    pub seq: u64,
}

/// Operating mode for the currently focused application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Off,
    SuggestOnly,
    Autocorrect,
}

/// Immutable snapshot of the focused window/control context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextSnapshot {
    pub app_id: String,
    pub is_password: bool,
    pub is_elevated: bool,
    pub is_ime_composing: bool,
    pub mode: AppMode,
}

impl Default for ContextSnapshot {
    fn default() -> Self {
        Self {
            app_id: String::from("unknown"),
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode: AppMode::SuggestOnly,
        }
    }
}

impl ContextSnapshot {
    /// Returns `true` if typing assistance must stay completely silent here.
    #[must_use]
    pub fn is_blocked(&self) -> bool {
        self.is_password
            || self.is_elevated
            || self.is_ime_composing
            || matches!(self.mode, AppMode::Off)
    }
}

/// Contiguous edit instruction for the input injector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditPlan {
    /// Number of characters to delete backward (includes the boundary character when applicable).
    pub delete_n: usize,
    /// Replacement text (including any re-emitted boundary character).
    pub insert_text: String,
}

/// Result produced by [`Engine::process_event`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineDecision {
    NoOp,
    Replace(EditPlan),
    Suggest(String),
}

/// Kind of live suggestion surfaced by [`Engine::live_suggestion`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKind {
    Correction,
    Completion,
    NextWord,
}

/// Structured live suggestion offer for the floating Pill overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionOffer {
    pub kind: SuggestionKind,
    pub candidate: String,
    /// Up to 2 ranked alternative candidates (excluding `candidate`).
    pub alternatives: Vec<String>,
    /// Number of characters to delete backward before inserting `candidate`
    /// (includes the boundary character for `Correction`, `0` for `NextWord`).
    pub replace_len: usize,
    /// Whether accepting the offer appends a trailing space.
    pub append_space: bool,
    /// Original boundary character for `Correction` offers, if any.
    pub boundary: Option<char>,
}

/// User-defined snippet definition synced from `ke-store`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetDef {
    pub trigger: String,
    pub body: String,
    pub allow_vars: bool,
}

/// Configuration knobs for [`Engine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineConfig {
    pub strength: Strength,
    pub enable_en_gb: bool,
    pub enable_en_ng: bool,
    pub enable_pcm: bool,
    pub sentence_capitalisation: bool,
    pub capslock_fix: bool,
    pub double_space_period: bool,
    pub smart_punctuation: bool,
    pub diacritics_helper: bool,
    pub word_suggestions: bool,
    pub double_word_fix: bool,
    pub typographic_symbols: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            strength: Strength::Standard,
            enable_en_gb: true,
            enable_en_ng: true,
            enable_pcm: true,
            sentence_capitalisation: true,
            capslock_fix: true,
            double_space_period: false,
            smart_punctuation: false,
            diacritics_helper: false,
            word_suggestions: true,
            double_word_fix: true,
            typographic_symbols: true,
        }
    }
}

/// Fixed-capacity RAM-only word buffer that zeroises its slots on clear and drop.
#[derive(Debug)]
pub struct WordBuffer {
    slots: [char; MAX_BUFFER_CHARS],
    len: usize,
    overflowed: bool,
}

impl Default for WordBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl WordBuffer {
    /// Creates an empty, zero-initialised word buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: ['\0'; MAX_BUFFER_CHARS],
            len: 0,
            overflowed: false,
        }
    }

    /// Number of characters currently buffered.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when no characters are buffered.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` if the current token exceeded [`MAX_BUFFER_CHARS`].
    #[must_use]
    pub const fn is_overflowed(&self) -> bool {
        self.overflowed
    }

    /// Appends a character if within capacity; otherwise marks the token overflowed.
    pub fn push(&mut self, ch: char) {
        if self.overflowed {
            return;
        }
        if self.len >= MAX_BUFFER_CHARS {
            self.clear();
            self.overflowed = true;
            return;
        }
        self.slots[self.len] = ch;
        self.len += 1;
    }

    /// Pops the most recent character if present, returning `true` when popped.
    pub fn pop(&mut self) -> bool {
        if self.overflowed || self.len == 0 {
            return false;
        }
        self.len -= 1;
        self.slots[self.len] = '\0';
        compiler_fence(Ordering::SeqCst);
        true
    }

    /// Copies the active slice into a temporary string for boundary evaluation.
    #[must_use]
    pub fn as_string(&self) -> String {
        self.slots[..self.len].iter().collect()
    }

    /// Overwrites all buffered slots with `'\0'` using volatile writes and resets state.
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            // SAFETY: `slot` is a valid, aligned, mutable reference inside `self.slots`.
            // `write_volatile` prevents dead-store elimination even under LTO.
            unsafe {
                std::ptr::write_volatile(slot, '\0');
            }
        }
        compiler_fence(Ordering::SeqCst);
        self.len = 0;
        self.overflowed = false;
    }
}

impl Drop for WordBuffer {
    fn drop(&mut self) {
        self.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LastFix {
    original_word: String,
    original_with_boundary: String,
    replacement_len_chars: usize,
    app_id: String,
}

fn zeroize_transient_string(s: &mut String) {
    // SAFETY: Overwriting UTF-8 buffer bytes with zeros (valid ASCII NUL) prevents
    // transient word context from lingering in heap memory after clear/drop.
    unsafe {
        let bytes = s.as_bytes_mut();
        for b in bytes.iter_mut() {
            std::ptr::write_volatile(b, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
    s.clear();
}

/// Pure-Rust decision engine tracking the active word buffer, dictionary,
/// bigrams, snippets, casing rules, and Backspace undo learning.
#[derive(Debug)]
pub struct Engine {
    buffer: WordBuffer,
    last_fix: Option<LastFix>,
    last_suggest_replace_len: Option<usize>,
    last_suggest_alternatives: Vec<String>,
    session_never_correct: BTreeSet<(String, String)>,
    config_never_correct: BTreeSet<(Option<String>, String)>,
    personal_words: HashSet<String>,
    snippets: HashMap<String, SnippetDef>,
    dictionary: Arc<symspell::SymSpell>,
    bigrams: Arc<bigrams::BigramIndex>,
    config: EngineConfig,
    prev_word: String,
    pending_semicolon_stem: Option<String>,
    at_sentence_start: bool,
    pending_sentence_end: bool,
    in_inline_compound: bool,
    last_was_word_space: bool,
    word_follows_space: bool,
    consecutive_dots: u8,
    date_str: String,
    time_str: String,
    clipboard_text: Option<String>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.clear_prev_word();
        self.clear_pending_semicolon();
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Creates a new [`Engine`] with default configuration and embedded packs.
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(EngineConfig::default())
    }

    /// Creates a new [`Engine`] with explicit [`EngineConfig`].
    #[must_use]
    pub fn with_config(config: EngineConfig) -> Self {
        let is_default_full = config.enable_en_gb && config.enable_en_ng && config.enable_pcm;
        let dictionary = symspell::shared_default_dictionary(
            config.enable_en_gb,
            config.enable_en_ng,
            config.enable_pcm,
        );
        let bigrams = bigrams::shared_default_bigrams(&dictionary, is_default_full);
        Self {
            buffer: WordBuffer::new(),
            last_fix: None,
            last_suggest_replace_len: None,
            last_suggest_alternatives: Vec::new(),
            session_never_correct: BTreeSet::new(),
            config_never_correct: BTreeSet::new(),
            personal_words: HashSet::new(),
            snippets: HashMap::new(),
            dictionary,
            bigrams,
            config,
            prev_word: String::with_capacity(MAX_BUFFER_CHARS),
            pending_semicolon_stem: None,
            at_sentence_start: false,
            pending_sentence_end: false,
            in_inline_compound: false,
            last_was_word_space: false,
            word_follows_space: false,
            consecutive_dots: 0,
            date_str: String::from("1970-01-01"),
            time_str: String::from("00:00"),
            clipboard_text: None,
        }
    }

    fn clear_prev_word(&mut self) {
        zeroize_transient_string(&mut self.prev_word);
    }

    fn clear_pending_semicolon(&mut self) {
        if let Some(mut stem) = self.pending_semicolon_stem.take() {
            zeroize_transient_string(&mut stem);
        }
    }

    fn set_prev_word(&mut self, word_lower: &str) {
        self.clear_prev_word();
        for ch in word_lower.chars().take(MAX_BUFFER_CHARS) {
            self.prev_word.push(ch);
        }
    }

    /// Returns the delete length associated with the most recent [`EngineDecision::Suggest`].
    #[must_use]
    pub const fn last_suggest_replace_len(&self) -> Option<usize> {
        self.last_suggest_replace_len
    }

    /// Returns up to 2 ranked alternatives associated with the most recent [`EngineDecision::Suggest`].
    #[must_use]
    pub fn last_suggest_alternatives(&self) -> &[String] {
        &self.last_suggest_alternatives
    }

    /// Returns the number of characters currently held in memory.
    #[must_use]
    pub const fn buffered_chars(&self) -> usize {
        self.buffer.len()
    }

    /// Returns the number of unique words in the loaded SymSpell dictionary.
    #[must_use]
    pub fn dictionary_word_count(&self) -> usize {
        self.dictionary.word_count()
    }

    /// Adds a word to the personal dictionary so it is preserved and suggested.
    pub fn add_personal_word(&mut self, word: &str) {
        let lower = word.trim().to_lowercase();
        if !lower.is_empty() {
            self.personal_words.insert(lower.clone());
            Arc::make_mut(&mut self.dictionary).insert_word(&lower, 1_000_000);
        }
    }

    /// Registers a persisted "never correct" word globally (`None`) or per-app.
    pub fn add_never_correct(&mut self, app_id: Option<&str>, word: &str) {
        let lower = word.trim().to_lowercase();
        if !lower.is_empty() {
            self.config_never_correct
                .insert((app_id.map(str::to_string), lower));
        }
    }

    /// Registers or updates a snippet trigger.
    pub fn upsert_snippet(&mut self, snippet: SnippetDef) {
        if !snippet.trigger.is_empty() {
            self.snippets.insert(snippet.trigger.clone(), snippet);
        }
    }

    /// Sets formatted date/time strings supplied by the host for `{date}`/`{time}` snippets.
    pub fn set_clock_context(&mut self, date: String, time: String) {
        self.date_str = date;
        self.time_str = time;
    }

    /// Sets optional clipboard text supplied by the host for explicit `{clipboard}` snippets.
    pub fn set_clipboard_for_trigger(&mut self, text: Option<String>) {
        self.clipboard_text = text;
    }

    /// Clears and zeroises transient word buffer state after an idle timeout (5 s).
    pub fn on_idle_timeout(&mut self) {
        self.buffer.clear();
        self.last_fix = None;
        self.last_suggest_replace_len = None;
        self.last_suggest_alternatives.clear();
        self.clear_prev_word();
        self.clear_pending_semicolon();
        self.last_was_word_space = false;
        self.word_follows_space = false;
        self.consecutive_dots = 0;
    }

    /// Clears the pending Backspace-undo fix (e.g. if `SendInput` injection aborted).
    pub fn abandon_last_fix(&mut self) {
        self.last_fix = None;
    }

    /// Clears all session-learned "never correct" overrides.
    pub fn clear_session_learning(&mut self) {
        self.session_never_correct.clear();
    }

    /// Evaluates whether a live completion or next-word suggestion should be shown
    /// in the floating Pill overlay right now.
    #[must_use]
    pub fn live_suggestion(&self, ctx: &ContextSnapshot) -> Option<SuggestionOffer> {
        if ctx.is_blocked() || !self.config.word_suggestions {
            return None;
        }

        // 1. Mid-word prefix completion (len >= 4, ASCII alphabetic).
        if !self.buffer.is_empty() && !self.buffer.is_overflowed() {
            let partial = self.buffer.as_string();
            if partial.len() >= 4
                && partial.bytes().all(|b| b.is_ascii_alphabetic())
                && !rules::should_skip_token(&partial, self.at_sentence_start)
            {
                let lower = partial.to_lowercase();
                if self.dictionary.contains(&lower) {
                    return None;
                }
                let prev_id = if self.prev_word.is_empty() {
                    None
                } else {
                    self.dictionary.word_id(&self.prev_word)
                };
                let list =
                    self.dictionary
                        .suggest_prefix_n(&lower, prev_id, Some(&self.bigrams), 3);
                if let Some((first, rest)) = list.split_first() {
                    let cased = rules::apply_case_like(&partial, first);
                    let alternatives: Vec<String> = rest
                        .iter()
                        .map(|alt| rules::apply_case_like(&partial, alt))
                        .filter(|alt| alt != &cased)
                        .take(2)
                        .collect();
                    return Some(SuggestionOffer {
                        kind: SuggestionKind::Completion,
                        candidate: cased,
                        alternatives,
                        replace_len: partial.chars().count(),
                        append_space: true,
                        boundary: None,
                    });
                }
            }
            return None;
        }

        // 2. High-confidence next-word prediction right after a word space.
        if self.last_was_word_space && !self.prev_word.is_empty() {
            let prev_id = self.dictionary.word_id(&self.prev_word)?;
            // Curated conversational bigrams scale down into the ~2M–25M range relative to `of the` (4B).
            let next_id = self.bigrams.top_next(prev_id, 9_000_000, (12, 10))?;
            let next_word = self.dictionary.word_str(next_id)?;
            if next_word.len() < 2 {
                return None;
            }
            let format_next = |w: &str| {
                if self.at_sentence_start && self.config.sentence_capitalisation {
                    rules::capitalize_first(w)
                } else if let Some(cap) = rules::canonical_capitalisation(w) {
                    cap.to_string()
                } else {
                    w.to_string()
                }
            };
            let cased = format_next(next_word);
            let alternatives: Vec<String> = self
                .bigrams
                .top_next_n(prev_id, 3, 9_000_000 / 10)
                .into_iter()
                .filter_map(|id| self.dictionary.word_str(id))
                .filter(|w| w.len() >= 2 && *w != next_word)
                .map(format_next)
                .take(2)
                .collect();
            return Some(SuggestionOffer {
                kind: SuggestionKind::NextWord,
                candidate: cased,
                alternatives,
                replace_len: 0,
                append_space: true,
                boundary: None,
            });
        }

        None
    }

    /// Updates transient engine state after the user explicitly accepts a Pill suggestion.
    pub fn notify_suggestion_accepted(&mut self, offer: &SuggestionOffer, app_id: &str) {
        self.buffer.clear();
        self.clear_pending_semicolon();
        self.last_fix = None;
        self.last_suggest_replace_len = None;
        self.last_suggest_alternatives.clear();
        self.at_sentence_start = false;
        self.pending_sentence_end = false;
        self.in_inline_compound = false;
        self.word_follows_space = false;
        self.consecutive_dots = 0;
        self.last_was_word_space = offer.append_space || offer.boundary == Some(' ');
        if !app_id.is_empty() {
            self.set_prev_word(&offer.candidate.to_lowercase());
        }
    }

    /// Processes a key event under the given [`ContextSnapshot`].
    pub fn process_event(&mut self, event: &KeyEvent, ctx: &ContextSnapshot) -> EngineDecision {
        if ctx.is_blocked() {
            self.reset_all_transient();
            return EngineDecision::NoOp;
        }

        if event.modifiers.any_shortcut() {
            self.buffer.clear();
            self.last_fix = None;
            self.last_suggest_replace_len = None;
            self.last_suggest_alternatives.clear();
            self.clear_prev_word();
            self.clear_pending_semicolon();
            self.last_was_word_space = false;
            self.word_follows_space = false;
            self.consecutive_dots = 0;
            return EngineDecision::NoOp;
        }

        self.last_suggest_replace_len = None;
        self.last_suggest_alternatives.clear();

        match event.key {
            KeyCode::FocusLost => {
                self.reset_all_transient();
                EngineDecision::NoOp
            }
            KeyCode::Escape | KeyCode::Tab | KeyCode::Navigation | KeyCode::PickSuggestion(_) => {
                self.buffer.clear();
                self.last_fix = None;
                self.clear_prev_word();
                self.clear_pending_semicolon();
                self.at_sentence_start = false;
                self.pending_sentence_end = false;
                self.in_inline_compound = false;
                self.last_was_word_space = false;
                self.word_follows_space = false;
                self.consecutive_dots = 0;
                EngineDecision::NoOp
            }
            KeyCode::Enter => {
                let decision = if self.buffer.is_empty() {
                    self.buffer.clear();
                    self.last_fix = None;
                    EngineDecision::NoOp
                } else {
                    self.evaluate_boundary('\n', ctx)
                };
                self.at_sentence_start = self.config.sentence_capitalisation;
                self.pending_sentence_end = false;
                self.clear_prev_word();
                self.clear_pending_semicolon();
                self.in_inline_compound = false;
                self.last_was_word_space = false;
                self.word_follows_space = false;
                self.consecutive_dots = 0;
                decision
            }
            KeyCode::Backspace => {
                self.last_was_word_space = false;
                self.word_follows_space = false;
                self.consecutive_dots = 0;
                self.in_inline_compound = false;
                self.pending_sentence_end = false;
                self.clear_pending_semicolon();
                if let Some(fix) = self.last_fix.take() {
                    if fix.app_id == ctx.app_id {
                        self.buffer.clear();
                        self.clear_prev_word();
                        self.session_never_correct
                            .insert((fix.app_id, fix.original_word.to_lowercase()));
                        return EngineDecision::Replace(EditPlan {
                            // The physical Backspace keystroke already deletes one character
                            // (typically the trailing boundary char) in the target app.
                            delete_n: fix.replacement_len_chars.saturating_sub(1),
                            insert_text: fix.original_with_boundary,
                        });
                    }
                }
                self.buffer.pop();
                EngineDecision::NoOp
            }
            KeyCode::Space => {
                self.consecutive_dots = 0;
                if self.buffer.is_empty() {
                    self.buffer.clear();
                    self.in_inline_compound = false;
                    self.clear_pending_semicolon();
                    self.last_fix = None;
                    if self.pending_sentence_end {
                        self.at_sentence_start = self.config.sentence_capitalisation;
                        self.pending_sentence_end = false;
                    }
                    if self.config.double_space_period
                        && self.last_was_word_space
                        && matches!(ctx.mode, AppMode::Autocorrect)
                    {
                        self.last_was_word_space = false;
                        self.clear_prev_word();
                        self.at_sentence_start = self.config.sentence_capitalisation;
                        return EngineDecision::Replace(EditPlan {
                            delete_n: 2,
                            insert_text: String::from(". "),
                        });
                    }
                    self.last_was_word_space = false;
                    return EngineDecision::NoOp;
                }
                let decision = self.evaluate_boundary(' ', ctx);
                self.in_inline_compound = false;
                self.clear_pending_semicolon();
                self.last_was_word_space = true;
                decision
            }
            KeyCode::Char(ch) if is_boundary_punctuation(ch) => {
                // Case A: `...` -> `…` under typographic symbols.
                if ch == '.'
                    && self.buffer.is_empty()
                    && self.consecutive_dots == 2
                    && self.config.typographic_symbols
                    && matches!(ctx.mode, AppMode::Autocorrect)
                {
                    self.consecutive_dots = 0;
                    self.last_was_word_space = false;
                    self.pending_sentence_end = true;
                    self.clear_prev_word();
                    self.in_inline_compound = false;
                    self.last_fix = Some(LastFix {
                        original_word: String::from("..."),
                        original_with_boundary: String::from("..."),
                        replacement_len_chars: 1,
                        app_id: ctx.app_id.clone(),
                    });
                    return EngineDecision::Replace(EditPlan {
                        delete_n: 3,
                        insert_text: String::from("…"),
                    });
                }

                // Case B: Opt-in smart punctuation spacing (`word ,` -> `word,`).
                if self.buffer.is_empty()
                    && self.last_was_word_space
                    && self.config.smart_punctuation
                    && matches!(ch, ',' | '.' | '?' | '!')
                    && matches!(ctx.mode, AppMode::Autocorrect)
                {
                    self.last_was_word_space = false;
                    self.consecutive_dots = if ch == '.' { 1 } else { 0 };
                    let ends_sentence = matches!(ch, '.' | '!' | '?');
                    self.pending_sentence_end = ends_sentence;
                    if ends_sentence {
                        self.clear_prev_word();
                    }
                    self.in_inline_compound = false;
                    self.last_fix = Some(LastFix {
                        original_word: format!(" {ch}"),
                        original_with_boundary: format!(" {ch}"),
                        replacement_len_chars: 1,
                        app_id: ctx.app_id.clone(),
                    });
                    return EngineDecision::Replace(EditPlan {
                        delete_n: 2,
                        insert_text: ch.to_string(),
                    });
                }

                self.last_was_word_space = false;
                let had_word = !self.buffer.is_empty();
                let decision = self.evaluate_boundary(ch, ctx);
                let ends_sentence = match &decision {
                    EngineDecision::Replace(plan) => plan
                        .insert_text
                        .chars()
                        .next_back()
                        .is_some_and(|c| matches!(c, '.' | '!' | '?')),
                    _ => matches!(ch, '.' | '!' | '?'),
                };
                self.pending_sentence_end = ends_sentence;
                if ends_sentence {
                    self.clear_prev_word();
                }
                let replaced = matches!(decision, EngineDecision::Replace(_));
                if ch == '.' {
                    if !had_word {
                        self.consecutive_dots = self.consecutive_dots.saturating_add(1);
                    } else if ends_sentence {
                        self.consecutive_dots = 1;
                    } else {
                        self.consecutive_dots = 0;
                    }
                } else {
                    self.consecutive_dots = 0;
                }
                if ch != ';' {
                    self.clear_pending_semicolon();
                }
                self.in_inline_compound =
                    (self.in_inline_compound || had_word) && !replaced && matches!(ch, '.' | ':');
                decision
            }
            KeyCode::Char(ch) => {
                if self.buffer.is_empty() {
                    self.word_follows_space = self.last_was_word_space;
                }
                self.last_fix = None;
                self.last_was_word_space = false;
                self.pending_sentence_end = false;
                self.consecutive_dots = 0;
                self.buffer.push(ch);
                EngineDecision::NoOp
            }
        }
    }

    fn reset_all_transient(&mut self) {
        self.buffer.clear();
        self.last_fix = None;
        self.last_suggest_replace_len = None;
        self.last_suggest_alternatives.clear();
        self.clear_prev_word();
        self.clear_pending_semicolon();
        self.at_sentence_start = false;
        self.pending_sentence_end = false;
        self.in_inline_compound = false;
        self.last_was_word_space = false;
        self.word_follows_space = false;
        self.consecutive_dots = 0;
    }

    fn is_never_correct(&self, app_id: &str, lower_word: &str) -> bool {
        if self.personal_words.contains(lower_word) {
            return true;
        }
        if self
            .session_never_correct
            .iter()
            .any(|(app, w)| app == app_id && w == lower_word)
        {
            return true;
        }
        self.config_never_correct
            .iter()
            .any(|(app, w)| w == lower_word && (app.is_none() || app.as_deref() == Some(app_id)))
    }

    fn evaluate_boundary(&mut self, boundary: char, ctx: &ContextSnapshot) -> EngineDecision {
        if self.buffer.is_empty() || self.buffer.is_overflowed() {
            self.buffer.clear();
            self.last_fix = None;
            self.clear_prev_word();
            self.clear_pending_semicolon();
            self.at_sentence_start = false;
            return EngineDecision::NoOp;
        }

        let word = self.buffer.as_string();
        self.buffer.clear();

        let sentence_start = self.at_sentence_start;
        self.at_sentence_start = false;

        if self.in_inline_compound {
            self.last_fix = None;
            self.clear_pending_semicolon();
            return EngineDecision::NoOp;
        }

        let lower = word.to_lowercase();

        // 0. Semicolon-for-apostrophe contraction repair (`don;t` -> `don't`, `i;m` -> `I'm`).
        if let Some(stem) = self.pending_semicolon_stem.take() {
            if let Some(fixed) = rules::fix_semicolon_contraction(&stem, &word) {
                let mut stem_to_zero = stem.clone();
                let combined_original = format!("{stem};{word}");
                zeroize_transient_string(&mut stem_to_zero);
                if matches!(boundary, ' ' | ',') {
                    self.set_prev_word(&fixed.to_lowercase());
                } else {
                    self.clear_prev_word();
                }
                return self.emit_replacement(combined_original, fixed, boundary, ctx);
            }
            let mut stem_to_zero = stem;
            zeroize_transient_string(&mut stem_to_zero);
        }

        // Skip URL scheme prefixes (`https:`, `mailto:`, etc.) even at sentence start.
        if boundary == ':'
            && matches!(
                lower.as_str(),
                "http" | "https" | "mailto" | "ftp" | "file" | "ws" | "wss"
            )
        {
            self.last_fix = None;
            self.clear_prev_word();
            return EngineDecision::NoOp;
        }

        let word_follows_space = self.word_follows_space;
        self.word_follows_space = false;

        let never_correct = self.is_never_correct(&ctx.app_id, &lower);

        // 0.5. Typographic symbol shortcuts (`--` -> `—`, `->` -> `→`, etc., exact match only).
        if self.config.typographic_symbols && matches!(boundary, ' ' | '\n') && !never_correct {
            let symbol = match word.as_str() {
                "--" => Some("—"),
                "->" => Some("→"),
                "<-" => Some("←"),
                "<->" => Some("↔"),
                "=>" => Some("⇒"),
                _ => None,
            };
            if let Some(sym) = symbol {
                self.clear_prev_word();
                return self.emit_replacement(word, sym.to_string(), boundary, ctx);
            }
        }

        // Remember potential contraction stems before `;` (e.g., `don;`, `it;`, `i;`, `let;`).
        if boundary == ';' && !never_correct && rules::is_contraction_stem(&lower) {
            let stored_stem = if lower == "i" {
                String::from("I")
            } else if sentence_start && self.config.sentence_capitalisation {
                rules::capitalize_first(&word)
            } else {
                word.clone()
            };
            self.pending_semicolon_stem = Some(stored_stem);
        }

        // 1. Optional Yoruba/Igbo dot-below diacritics helper (`o.` -> `ọ`).
        //    Restricted strictly to single characters and NEVER `i`/`I` so singular
        //    `i.` stays `I.` and words ending in `.` (`complaints.`, `chrome.`) keep their period.
        if self.config.diacritics_helper
            && boundary == '.'
            && !never_correct
            && word.chars().count() == 1
            && lower != "i"
        {
            let with_dot = format!("{word}.");
            if let Some(diacritic) = rules::apply_diacritic_shortcut(&with_dot) {
                self.clear_prev_word();
                return match ctx.mode {
                    AppMode::Off => EngineDecision::NoOp,
                    AppMode::SuggestOnly => {
                        self.last_suggest_replace_len = Some(word.chars().count() + 1);
                        EngineDecision::Suggest(diacritic)
                    }
                    AppMode::Autocorrect => {
                        let delete_n = word.chars().count() + 1;
                        self.last_fix = Some(LastFix {
                            original_word: word,
                            original_with_boundary: with_dot,
                            replacement_len_chars: diacritic.chars().count(),
                            app_id: ctx.app_id.clone(),
                        });
                        EngineDecision::Replace(EditPlan {
                            delete_n,
                            insert_text: diacritic,
                        })
                    }
                };
            }
        }

        // 1.5. Accidental double-word collapse (`the the ` -> `the `) in Autocorrect mode.
        if self.config.double_word_fix
            && matches!(ctx.mode, AppMode::Autocorrect)
            && word_follows_space
            && !never_correct
            && lower == self.prev_word
            && is_double_word_target(&lower)
        {
            let delete_n = word.chars().count() + 2;
            let insert_text = boundary.to_string();
            let mut original_with_boundary =
                String::with_capacity(1 + word.len() + boundary.len_utf8());
            original_with_boundary.push(' ');
            original_with_boundary.push_str(&word);
            original_with_boundary.push(boundary);
            self.last_fix = Some(LastFix {
                original_word: word,
                original_with_boundary,
                replacement_len_chars: 1,
                app_id: ctx.app_id.clone(),
            });
            return EngineDecision::Replace(EditPlan {
                delete_n,
                insert_text,
            });
        }

        // 2. Plain-text snippet expansion (exact match first; case-preserving fallback for lowercase triggers).
        let snippet_match = self.snippets.get(&word).map(|s| (s, false)).or_else(|| {
            if word != lower {
                self.snippets
                    .get(&lower)
                    .filter(|s| s.trigger == lower)
                    .map(|s| (s, true))
            } else {
                None
            }
        });
        if let Some((snippet, match_case)) = snippet_match {
            let mut expanded = rules::expand_snippet(
                &snippet.body,
                snippet.allow_vars,
                &self.date_str,
                &self.time_str,
                self.clipboard_text.as_deref(),
                ctx.is_password,
            );
            if match_case {
                expanded = rules::apply_case_like(&word, &expanded);
            } else if sentence_start
                && self.config.sentence_capitalisation
                && snippet.trigger == lower
                && expanded.chars().next().is_some_and(char::is_lowercase)
            {
                expanded = rules::capitalize_first(&expanded);
            }
            self.clear_prev_word();
            return self.emit_replacement(word, expanded, boundary, ctx);
        }

        // 3. CapsLock-accident fix (`tODAY` -> `Today`).
        let mut candidate: Option<String> = if !never_correct && self.config.capslock_fix {
            rules::fix_capslock_accident(&word)
        } else {
            None
        };

        let prev_word_ref = if self.prev_word.is_empty() {
            None
        } else {
            Some(self.prev_word.as_str())
        };
        let prev_word_id = prev_word_ref.and_then(|pw| self.dictionary.word_id(pw));

        // 4. Contractions, canonical proper-noun caps, and contextual SymSpell lookup.
        let mut dict_alternatives: Vec<String> = Vec::new();
        if candidate.is_none() && !never_correct && !rules::should_skip_token(&word, sentence_start)
        {
            if let Some(contraction) = rules::explicit_contraction(&lower) {
                let cased = rules::apply_case_like(&word, contraction);
                if cased != word {
                    candidate = Some(cased);
                }
            } else if let Some(split) = rules::explicit_split_word(&lower) {
                let cased = rules::apply_case_like(&word, split);
                if cased != word {
                    candidate = Some(cased);
                }
            } else if let Some(ctx_contraction) =
                rules::contextual_contraction(&lower, prev_word_ref, sentence_start)
            {
                let cased = rules::apply_case_like(&word, ctx_contraction);
                if cased != word {
                    candidate = Some(cased);
                }
            } else if let Some(ctx_word) =
                rules::contextual_word_fix(&lower, prev_word_ref, word_follows_space)
            {
                let cased = rules::apply_case_like(&word, ctx_word);
                if cased != word {
                    candidate = Some(cased);
                }
            } else if word == lower {
                if let Some(cap) = rules::canonical_capitalisation(&lower) {
                    candidate = Some(cap.to_string());
                } else if let Some(correction) = self.dictionary.lookup_with_context(
                    &word,
                    self.config.strength,
                    prev_word_id,
                    Some(&self.bigrams),
                ) {
                    let cased = rules::apply_case_like(&word, &correction);
                    if cased != word {
                        dict_alternatives = self
                            .dictionary
                            .lookup_candidates(
                                &word,
                                self.config.strength,
                                prev_word_id,
                                Some(&self.bigrams),
                                3,
                            )
                            .into_iter()
                            .map(|alt| rules::apply_case_like(&word, &alt))
                            .filter(|alt| alt != &cased && alt != &word)
                            .take(2)
                            .collect();
                        candidate = Some(cased);
                    }
                }
            } else if let Some(correction) = self.dictionary.lookup_with_context(
                &word,
                self.config.strength,
                prev_word_id,
                Some(&self.bigrams),
            ) {
                let cased = rules::apply_case_like(&word, &correction);
                if cased != word {
                    dict_alternatives = self
                        .dictionary
                        .lookup_candidates(
                            &word,
                            self.config.strength,
                            prev_word_id,
                            Some(&self.bigrams),
                            3,
                        )
                        .into_iter()
                        .map(|alt| rules::apply_case_like(&word, &alt))
                        .filter(|alt| alt != &cased && alt != &word)
                        .take(2)
                        .collect();
                    candidate = Some(cased);
                }
            }
        }

        // 5. Sentence-start capitalisation (even for already-valid lowercase words).
        if sentence_start
            && self.config.sentence_capitalisation
            && !rules::should_skip_token(&word, true)
        {
            let base = candidate.as_deref().unwrap_or(word.as_str());
            if base.chars().next().is_some_and(|c| c.is_lowercase()) {
                candidate = Some(rules::capitalize_first(base));
            }
        }

        let committed_lower = candidate.as_deref().unwrap_or(word.as_str()).to_lowercase();
        if matches!(boundary, ' ' | ',') {
            self.set_prev_word(&committed_lower);
        } else {
            self.clear_prev_word();
        }

        let Some(replacement) = candidate else {
            self.last_fix = None;
            return EngineDecision::NoOp;
        };

        let decision = self.emit_replacement(word, replacement, boundary, ctx);
        if matches!(decision, EngineDecision::Suggest(_)) {
            self.last_suggest_alternatives = dict_alternatives;
        }
        decision
    }

    fn emit_replacement(
        &mut self,
        word: String,
        replacement: String,
        boundary: char,
        ctx: &ContextSnapshot,
    ) -> EngineDecision {
        if replacement == word {
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        match ctx.mode {
            AppMode::Off => EngineDecision::NoOp,
            AppMode::SuggestOnly => {
                self.last_fix = None;
                self.last_suggest_replace_len = Some(word.chars().count() + 1);
                EngineDecision::Suggest(replacement)
            }
            AppMode::Autocorrect => {
                let delete_n = word.chars().count() + 1;
                let mut insert_text =
                    String::with_capacity(replacement.len() + boundary.len_utf8());
                insert_text.push_str(&replacement);
                insert_text.push(boundary);

                let mut original_with_boundary =
                    String::with_capacity(word.len() + boundary.len_utf8());
                original_with_boundary.push_str(&word);
                original_with_boundary.push(boundary);

                self.last_fix = Some(LastFix {
                    original_word: word,
                    original_with_boundary,
                    replacement_len_chars: insert_text.chars().count(),
                    app_id: ctx.app_id.clone(),
                });

                EngineDecision::Replace(EditPlan {
                    delete_n,
                    insert_text,
                })
            }
        }
    }
}

const fn is_boundary_punctuation(ch: char) -> bool {
    matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | ')')
}

fn is_double_word_target(lower: &str) -> bool {
    matches!(
        lower,
        "the"
            | "a"
            | "an"
            | "and"
            | "to"
            | "of"
            | "in"
            | "is"
            | "it"
            | "for"
            | "on"
            | "with"
            | "at"
            | "by"
            | "my"
            | "you"
            | "i"
            | "be"
            | "are"
            | "was"
            | "this"
            | "from"
            | "or"
            | "as"
            | "we"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn autocorrect_ctx() -> ContextSnapshot {
        ContextSnapshot {
            app_id: String::from("notepad.exe"),
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode: AppMode::Autocorrect,
        }
    }

    fn key(code: KeyCode, seq: u64) -> KeyEvent {
        KeyEvent {
            key: code,
            modifiers: Modifiers::default(),
            seq,
        }
    }

    fn feed_text(engine: &mut Engine, text: &str, ctx: &ContextSnapshot) -> String {
        let mut doc = String::new();
        for (idx, ch) in text.chars().enumerate() {
            let seq = idx as u64 + 1;
            let code = match ch {
                ' ' => KeyCode::Space,
                '\n' => KeyCode::Enter,
                other => KeyCode::Char(other),
            };
            match code {
                KeyCode::Space => doc.push(' '),
                KeyCode::Enter => doc.push('\n'),
                KeyCode::Char(c) => doc.push(c),
                _ => {}
            }
            if let EngineDecision::Replace(plan) = engine.process_event(&key(code, seq), ctx) {
                for _ in 0..plan.delete_n {
                    doc.pop();
                }
                doc.push_str(&plan.insert_text);
            }
        }
        doc
    }

    #[test]
    fn buffer_enforces_32_char_cap_and_zeroises_on_clear() {
        let mut buf = WordBuffer::new();
        for idx in 0..MAX_BUFFER_CHARS {
            buf.push(char::from(b'a' + u8::try_from(idx % 26).unwrap_or(0)));
        }
        assert_eq!(buf.len(), MAX_BUFFER_CHARS);
        assert!(!buf.is_overflowed());

        buf.push('z');
        assert_eq!(buf.len(), 0);
        assert!(buf.is_overflowed());
        assert!(buf.slots.iter().all(|&c| c == '\0'));
    }

    #[test]
    fn clears_buffer_on_focus_loss_and_shortcut_modifiers() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        engine.process_event(&key(KeyCode::Char('h'), 1), &ctx);
        engine.process_event(&key(KeyCode::Char('i'), 2), &ctx);
        assert_eq!(engine.buffered_chars(), 2);

        engine.process_event(&key(KeyCode::FocusLost, 3), &ctx);
        assert_eq!(engine.buffered_chars(), 0);

        engine.process_event(&key(KeyCode::Char('a'), 4), &ctx);
        assert_eq!(engine.buffered_chars(), 1);

        let ctrl_c = KeyEvent {
            key: KeyCode::Char('c'),
            modifiers: Modifiers {
                ctrl: true,
                alt: false,
                win: false,
            },
            seq: 5,
        };
        assert_eq!(engine.process_event(&ctrl_c, &ctx), EngineDecision::NoOp);
        assert_eq!(engine.buffered_chars(), 0);
    }

    #[test]
    fn blocked_in_password_and_off_contexts() {
        let mut engine = Engine::new();
        let mut password_ctx = autocorrect_ctx();
        password_ctx.is_password = true;

        assert_eq!(
            engine.process_event(&key(KeyCode::Char('i'), 1), &password_ctx),
            EngineDecision::NoOp
        );
        assert_eq!(engine.buffered_chars(), 0);
        assert_eq!(
            engine.process_event(&key(KeyCode::Space, 2), &password_ctx),
            EngineDecision::NoOp
        );

        let mut off_ctx = autocorrect_ctx();
        off_ctx.mode = AppMode::Off;
        assert_eq!(
            engine.process_event(&key(KeyCode::Char('i'), 3), &off_ctx),
            EngineDecision::NoOp
        );
        assert_eq!(engine.buffered_chars(), 0);
    }

    #[test]
    fn fixes_standalone_i_and_supports_backspace_undo() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        assert_eq!(
            engine.process_event(&key(KeyCode::Char('i'), 1), &ctx),
            EngineDecision::NoOp
        );
        assert_eq!(
            engine.process_event(&key(KeyCode::Space, 2), &ctx),
            EngineDecision::Replace(EditPlan {
                delete_n: 2,
                insert_text: String::from("I "),
            })
        );
        assert_eq!(
            engine.process_event(&key(KeyCode::Backspace, 3), &ctx),
            EngineDecision::Replace(EditPlan {
                delete_n: 1,
                insert_text: String::from("i "),
            })
        );
    }

    #[test]
    fn m2_fixes_typos_and_learns_from_backspace_undo_per_app() {
        let notepad = autocorrect_ctx();
        let mut engine = Engine::new();

        assert_eq!(feed_text(&mut engine, "teh ", &notepad), "the ");

        // Undo immediately; engine restores "teh " and suppresses re-correcting it in Notepad.
        assert_eq!(
            engine.process_event(&key(KeyCode::Backspace, 5), &notepad),
            EngineDecision::Replace(EditPlan {
                delete_n: 3,
                insert_text: String::from("teh "),
            })
        );

        assert_eq!(feed_text(&mut engine, "teh ", &notepad), "teh ");

        let mut browser = autocorrect_ctx();
        browser.app_id = String::from("msedge.exe");
        assert_eq!(feed_text(&mut engine, "dont ", &browser), "don't ");
    }

    #[test]
    fn m3_sentence_capitalisation_capslock_snippets_and_diacritics() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::with_config(EngineConfig {
            diacritics_helper: true,
            double_space_period: true,
            ..EngineConfig::default()
        });
        engine.upsert_snippet(SnippetDef {
            trigger: String::from("omw"),
            body: String::from("On my way!"),
            allow_vars: false,
        });

        assert_eq!(
            feed_text(&mut engine, "hello. world ", &ctx),
            "hello. World "
        );
        assert_eq!(feed_text(&mut engine, "tODAY ", &ctx), "Today ");
        assert_eq!(feed_text(&mut engine, "omw ", &ctx), "On my way! ");
        assert_eq!(feed_text(&mut engine, "o. s. ", &ctx), "ọ ṣ ");
        assert_eq!(feed_text(&mut engine, "abeg  ", &ctx), "abeg. ");
    }

    #[test]
    fn overflowed_buffer_recovers_after_space_and_enter() {
        let mut engine = Engine::new();
        let ctx = ContextSnapshot {
            app_id: String::from("notepad.exe"),
            mode: AppMode::Autocorrect,
            ..ContextSnapshot::default()
        };
        let long_token = "a".repeat(40);
        let output = feed_text(&mut engine, &format!("{long_token} teh "), &ctx);
        assert_eq!(output, format!("{long_token} the "));

        let output_enter = feed_text(&mut engine, &format!("{long_token}\nteh "), &ctx);
        assert_eq!(output_enter, format!("{long_token}\nThe "));
    }

    #[test]
    fn phase_1_2_3_real_world_fixes_caps_punctuation_and_suggestions() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::with_config(EngineConfig {
            diacritics_helper: true,
            ..EngineConfig::default()
        });

        // Valid words must never be chopped back to their root.
        let valid = "honestly currently areas improved complaints disappointing spelling punctuation suggesting ";
        assert_eq!(feed_text(&mut engine, valid, &ctx), valid);

        // Real-world typos & context-aware fixes.
        assert_eq!(feed_text(&mut engine, "i am tryong ", &ctx), "I am trying ");
        assert_eq!(feed_text(&mut engine, "just ine of ", &ctx), "just one of ");
        assert_eq!(
            feed_text(&mut engine, "bad spelllings ", &ctx),
            "bad spellings "
        );
        assert_eq!(
            feed_text(&mut engine, "still disapointing ", &ctx),
            "still disappointing "
        );

        // Singular `i` capitalized before every boundary, and `i.` must NOT become `ị`.
        assert_eq!(
            feed_text(&mut engine, "yes i. next i, i? i! i'm i've i'll i'd ", &ctx),
            "yes I. Next I, I? I! I'm I've I'll I'd "
        );
        assert_eq!(
            feed_text(&mut engine, "complaints. chrome. ", &ctx),
            "complaints. Chrome. "
        );

        // Semicolon-for-apostrophe contraction repair (both sentence-start and mid-sentence,
        // while real `; ` stays untouched).
        assert_eq!(feed_text(&mut engine, "don;t ", &ctx), "Don't ");
        assert_eq!(feed_text(&mut engine, "ok don;t ", &ctx), "ok don't ");
        assert_eq!(feed_text(&mut engine, "it;s ", &ctx), "it's ");
        assert_eq!(feed_text(&mut engine, "i;m ", &ctx), "I'm ");
        assert_eq!(feed_text(&mut engine, "can;t ", &ctx), "can't ");
        assert_eq!(feed_text(&mut engine, "let;s ", &ctx), "let's ");
        assert_eq!(feed_text(&mut engine, "it; then ", &ctx), "it; then ");

        // Context-aware `lets` vs `let's`.
        assert_eq!(feed_text(&mut engine, "so lets go ", &ctx), "so let's go ");
        assert_eq!(feed_text(&mut engine, "he lets me ", &ctx), "he lets me ");

        // Sentence capitalisation survives an autocorrected sentence-final word.
        assert_eq!(
            feed_text(&mut engine, "i dont. hello ", &ctx),
            "I don't. Hello "
        );

        // New line capitalisation after Enter.
        assert_eq!(
            feed_text(&mut engine, "first line\nsecond line ", &ctx),
            "first line\nSecond line "
        );

        // Unambiguous days, months, and proper nouns.
        assert_eq!(
            feed_text(&mut engine, "monday january nigeria lagos english ", &ctx),
            "Monday January Nigeria Lagos English "
        );
        assert_eq!(
            feed_text(&mut engine, "may march august windows ", &ctx),
            "may march august windows "
        );

        // Live mid-word completion (`disapp` -> `disappointed`, `still disapp` -> `disappointing`).
        engine.process_event(&key(KeyCode::FocusLost, 1), &ctx);
        for (idx, ch) in "disapp".chars().enumerate() {
            engine.process_event(&key(KeyCode::Char(ch), idx as u64 + 2), &ctx);
        }
        let comp = engine.live_suggestion(&ctx);
        assert_eq!(
            comp.as_ref()
                .map(|s| (s.kind, s.candidate.as_str(), s.replace_len)),
            Some((SuggestionKind::Completion, "disappointed", 6))
        );

        engine.process_event(&key(KeyCode::FocusLost, 20), &ctx);
        let _ = feed_text(&mut engine, "still ", &ctx);
        for (idx, ch) in "disapp".chars().enumerate() {
            engine.process_event(&key(KeyCode::Char(ch), idx as u64 + 30), &ctx);
        }
        let ctx_comp = engine.live_suggestion(&ctx);
        assert_eq!(
            ctx_comp
                .as_ref()
                .map(|s| (s.kind, s.candidate.as_str(), s.replace_len)),
            Some((SuggestionKind::Completion, "disappointing", 6))
        );

        // Live next-word prediction (`thank ` -> `you`).
        let _ = feed_text(&mut engine, " ", &ctx);
        let _ = feed_text(&mut engine, "thank ", &ctx);
        let next = engine.live_suggestion(&ctx);
        assert_eq!(
            next.as_ref()
                .map(|s| (s.kind, s.candidate.as_str(), s.replace_len)),
            Some((SuggestionKind::NextWord, "you", 0))
        );
    }

    #[test]
    fn double_word_collapse_undo_and_typographic_shortcuts() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        // Double-word collapse for common function words (while `that that` stays untouched).
        assert_eq!(feed_text(&mut engine, "the the ", &ctx), "the ");
        // Immediate Backspace undo restores `the the `.
        assert_eq!(
            engine.process_event(&key(KeyCode::Backspace, 50), &ctx),
            EngineDecision::Replace(EditPlan {
                delete_n: 0,
                insert_text: String::from(" the "),
            })
        );
        assert_eq!(feed_text(&mut engine, "and and ", &ctx), "and ");
        assert_eq!(feed_text(&mut engine, "that that ", &ctx), "that that ");

        // Typographic shortcuts (exact match only; `--help` untouched).
        assert_eq!(feed_text(&mut engine, "a -- b -> c ", &ctx), "a — b → c ");
        assert_eq!(
            feed_text(&mut engine, "x <- y <-> z => w ", &ctx),
            "x ← y ↔ z ⇒ w "
        );
        assert_eq!(feed_text(&mut engine, "--help ", &ctx), "--help ");
    }

    #[test]
    fn regression_last_fix_clear_and_abandon_prevent_corrupt_undo() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        // 1. abandon_last_fix clears pending undo after a failed OS injection.
        assert_eq!(feed_text(&mut engine, "teh ", &ctx), "the ");
        engine.abandon_last_fix();
        assert_eq!(
            engine.process_event(
                &KeyEvent {
                    key: KeyCode::Backspace,
                    modifiers: Modifiers::default(),
                    seq: 100,
                },
                &ctx
            ),
            EngineDecision::NoOp
        );

        // 2. Empty-buffer Space & Enter clear last_fix.
        let _ = feed_text(&mut engine, "teh ", &ctx);
        assert_eq!(
            engine.process_event(
                &KeyEvent {
                    key: KeyCode::Space,
                    modifiers: Modifiers::default(),
                    seq: 101,
                },
                &ctx
            ),
            EngineDecision::NoOp
        );
        assert_eq!(
            engine.process_event(
                &KeyEvent {
                    key: KeyCode::Backspace,
                    modifiers: Modifiers::default(),
                    seq: 102,
                },
                &ctx
            ),
            EngineDecision::NoOp
        );

        let _ = feed_text(&mut engine, "teh ", &ctx);
        assert_eq!(
            engine.process_event(
                &KeyEvent {
                    key: KeyCode::Enter,
                    modifiers: Modifiers::default(),
                    seq: 103,
                },
                &ctx
            ),
            EngineDecision::NoOp
        );
        assert_eq!(
            engine.process_event(
                &KeyEvent {
                    key: KeyCode::Backspace,
                    modifiers: Modifiers::default(),
                    seq: 104,
                },
                &ctx
            ),
            EngineDecision::NoOp
        );
    }

    #[test]
    fn regression_url_schemes_navigation_and_diacritic_undo() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::with_config(EngineConfig {
            diacritics_helper: true,
            ..EngineConfig::default()
        });

        // URL scheme at sentence start must not be capitalized (`Https://`).
        assert_eq!(
            feed_text(&mut engine, "done. https://ligature.app ", &ctx),
            "done. https://ligature.app "
        );

        // Navigation clears sentence-start state; Backspace clears pending sentence end.
        let mut out = feed_text(&mut engine, "hello.", &ctx);
        let _ = engine.process_event(
            &KeyEvent {
                key: KeyCode::Backspace,
                modifiers: Modifiers::default(),
                seq: 200,
            },
            &ctx,
        );
        out.push_str(&feed_text(&mut engine, " world ", &ctx));
        assert_eq!(out, "hello. world ");

        let _ = feed_text(&mut engine, "done. ", &ctx);
        let _ = engine.process_event(
            &KeyEvent {
                key: KeyCode::Navigation,
                modifiers: Modifiers::default(),
                seq: 201,
            },
            &ctx,
        );
        assert_eq!(feed_text(&mut engine, "hello ", &ctx), "hello ");

        // Diacritics helper respects session undo learning (`o.` -> Backspace -> keep `o.`).
        assert_eq!(feed_text(&mut engine, "o.", &ctx), "ọ");
        let undo = engine.process_event(
            &KeyEvent {
                key: KeyCode::Backspace,
                modifiers: Modifiers::default(),
                seq: 202,
            },
            &ctx,
        );
        assert!(matches!(undo, EngineDecision::Replace(_)));
        assert_eq!(feed_text(&mut engine, "o.", &ctx), "o.");
    }

    #[test]
    fn en_gb_split_words_contextual_ellipsis_smart_punct_and_rich_snippets() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        // en-GB spellings stay intact.
        assert_eq!(
            feed_text(
                &mut engine,
                "colour behaviour organise centre programme favour ",
                &ctx
            ),
            "colour behaviour organise centre programme favour "
        );

        // Unambiguous split words.
        assert_eq!(
            feed_text(&mut engine, "alot thankyou. atleast incase ", &ctx),
            "a lot thank you. At least in case "
        );

        // Contextual real-word fixes + comma / phrase guards.
        assert_eq!(
            feed_text(&mut engine, "better then should of away form ", &ctx),
            "better than should have away from "
        );
        assert_eq!(
            feed_text(&mut engine, "better, then a different form ", &ctx),
            "better, then a different form "
        );

        // Ellipsis under typographic_symbols (and `..` stays `..`) + Backspace undo.
        let mut ell = Engine::new();
        assert_eq!(feed_text(&mut ell, "wait.. ", &ctx), "wait.. ");
        assert_eq!(feed_text(&mut ell, "wait...", &ctx), "Wait…");
        let undo_ell = ell.process_event(&key(KeyCode::Backspace, 99), &ctx);
        assert_eq!(
            undo_ell,
            EngineDecision::Replace(EditPlan {
                delete_n: 0,
                insert_text: String::from("..."),
            })
        );

        // Smart punctuation spacing is OFF by default and works with undo when enabled.
        let mut sp_off = Engine::new();
        assert_eq!(
            feed_text(&mut sp_off, "hello , really ?", &ctx),
            "hello , really ?"
        );

        let mut sp_on = Engine::with_config(EngineConfig {
            smart_punctuation: true,
            ..EngineConfig::default()
        });
        assert_eq!(feed_text(&mut sp_on, "hello ,", &ctx), "hello,");
        let undo_sp = sp_on.process_event(&key(KeyCode::Backspace, 100), &ctx);
        assert_eq!(
            undo_sp,
            EngineDecision::Replace(EditPlan {
                delete_n: 0,
                insert_text: String::from(" ,"),
            })
        );
        assert_eq!(feed_text(&mut sp_on, " really ?", &ctx), " really?");

        // Rich snippet placeholders + sentence-start case preservation.
        let mut sn = Engine::new();
        sn.set_clock_context(String::from("2026-12-27"), String::from("21:41"));
        sn.upsert_snippet(SnippetDef {
            trigger: String::from("abt"),
            body: String::from("about"),
            allow_vars: false,
        });
        sn.upsert_snippet(SnippetDef {
            trigger: String::from("/stamp"),
            body: String::from("{isodate} {day} {year}"),
            allow_vars: true,
        });
        assert_eq!(
            feed_text(&mut sn, "hi. abt /stamp ", &ctx),
            "hi. About 2026-12-27 Sunday 2026 "
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod prop_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn prop_delete_n_never_exceeds_typed_word_plus_boundary(
            chars in proptest::collection::vec(prop::char::range('a', 'z'), 1..20)
        ) {
            let ctx = ContextSnapshot {
                app_id: String::from("notepad.exe"),
                mode: AppMode::Autocorrect,
                ..ContextSnapshot::default()
            };
            let mut engine = Engine::new();
            for (idx, ch) in chars.iter().enumerate() {
                engine.process_event(&KeyEvent {
                    key: KeyCode::Char(*ch),
                    modifiers: Modifiers::default(),
                    seq: idx as u64 + 1,
                }, &ctx);
            }
            if let EngineDecision::Replace(plan) = engine.process_event(&KeyEvent {
                key: KeyCode::Space,
                modifiers: Modifiers::default(),
                seq: 999,
            }, &ctx) {
                prop_assert!(plan.delete_n <= chars.len() + 1);
            }
        }

        #[test]
        fn prop_backspace_undo_restores_exact_original(
            word in "[a-z]{1,12}"
        ) {
            let ctx = ContextSnapshot {
                app_id: String::from("notepad.exe"),
                mode: AppMode::Autocorrect,
                ..ContextSnapshot::default()
            };
            let mut engine = Engine::new();
            let mut doc = String::new();
            for (idx, ch) in word.chars().enumerate() {
                doc.push(ch);
                engine.process_event(&KeyEvent {
                    key: KeyCode::Char(ch),
                    modifiers: Modifiers::default(),
                    seq: idx as u64 + 1,
                }, &ctx);
            }
            doc.push(' ');
            if let EngineDecision::Replace(plan) = engine.process_event(&KeyEvent {
                key: KeyCode::Space,
                modifiers: Modifiers::default(),
                seq: 100,
            }, &ctx) {
                for _ in 0..plan.delete_n {
                    doc.pop();
                }
                doc.push_str(&plan.insert_text);

                // Physical Backspace removes 1 char before Engine's undo plan runs.
                doc.pop();
                if let EngineDecision::Replace(undo) = engine.process_event(&KeyEvent {
                    key: KeyCode::Backspace,
                    modifiers: Modifiers::default(),
                    seq: 101,
                }, &ctx) {
                    for _ in 0..undo.delete_n {
                        doc.pop();
                    }
                    doc.push_str(&undo.insert_text);
                }
                prop_assert_eq!(doc, format!("{word} "));
            }
        }

        #[test]
        fn prop_buffer_never_exceeds_32_and_clears_on_focus_loss(
            chars in proptest::collection::vec(prop::char::range('a', 'z'), 0..64)
        ) {
            let ctx = ContextSnapshot {
                app_id: String::from("notepad.exe"),
                mode: AppMode::Autocorrect,
                ..ContextSnapshot::default()
            };
            let mut engine = Engine::new();
            for (idx, ch) in chars.iter().enumerate() {
                engine.process_event(&KeyEvent {
                    key: KeyCode::Char(*ch),
                    modifiers: Modifiers::default(),
                    seq: idx as u64 + 1,
                }, &ctx);
                prop_assert!(engine.buffered_chars() <= MAX_BUFFER_CHARS);
            }
            engine.process_event(&KeyEvent {
                key: KeyCode::FocusLost,
                modifiers: Modifiers::default(),
                seq: 999,
            }, &ctx);
            prop_assert_eq!(engine.buffered_chars(), 0);
        }
    }
}
