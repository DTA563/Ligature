//! Pure-Rust typing decision engine for Ligature.
//!
//! This crate performs zero OS calls, zero disk I/O, and zero network I/O.
//! Typed characters live only in a RAM-only [`WordBuffer`] capped at
//! [`MAX_BUFFER_CHARS`] (32) characters and are explicitly zeroised on clear
//! and drop.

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
    pub enable_en_ng: bool,
    pub enable_pcm: bool,
    pub sentence_capitalisation: bool,
    pub capslock_fix: bool,
    pub double_space_period: bool,
    pub diacritics_helper: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            strength: Strength::Standard,
            enable_en_ng: true,
            enable_pcm: true,
            sentence_capitalisation: true,
            capslock_fix: true,
            double_space_period: false,
            diacritics_helper: false,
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

/// Pure-Rust decision engine tracking the active word buffer, dictionary,
/// snippets, casing rules, and Backspace undo learning.
#[derive(Debug)]
pub struct Engine {
    buffer: WordBuffer,
    last_fix: Option<LastFix>,
    session_never_correct: BTreeSet<(String, String)>,
    config_never_correct: BTreeSet<(Option<String>, String)>,
    personal_words: HashSet<String>,
    snippets: HashMap<String, SnippetDef>,
    dictionary: Arc<symspell::SymSpell>,
    config: EngineConfig,
    at_sentence_start: bool,
    pending_sentence_end: bool,
    in_inline_compound: bool,
    last_was_word_space: bool,
    date_str: String,
    time_str: String,
    clipboard_text: Option<String>,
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
        let dictionary =
            symspell::shared_default_dictionary(config.enable_en_ng, config.enable_pcm);
        Self {
            buffer: WordBuffer::new(),
            last_fix: None,
            session_never_correct: BTreeSet::new(),
            config_never_correct: BTreeSet::new(),
            personal_words: HashSet::new(),
            snippets: HashMap::new(),
            dictionary,
            config,
            at_sentence_start: false,
            pending_sentence_end: false,
            in_inline_compound: false,
            last_was_word_space: false,
            date_str: String::from("1970-01-01"),
            time_str: String::from("00:00"),
            clipboard_text: None,
        }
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
        self.last_was_word_space = false;
    }

    /// Clears the pending Backspace-undo fix (e.g. if `SendInput` injection aborted).
    pub fn abandon_last_fix(&mut self) {
        self.last_fix = None;
    }

    /// Clears all session-learned "never correct" overrides.
    pub fn clear_session_learning(&mut self) {
        self.session_never_correct.clear();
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
            self.last_was_word_space = false;
            return EngineDecision::NoOp;
        }

        match event.key {
            KeyCode::FocusLost => {
                self.reset_all_transient();
                EngineDecision::NoOp
            }
            KeyCode::Escape | KeyCode::Tab | KeyCode::Navigation => {
                self.buffer.clear();
                self.last_fix = None;
                self.at_sentence_start = false;
                self.pending_sentence_end = false;
                self.in_inline_compound = false;
                self.last_was_word_space = false;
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
                if self.pending_sentence_end {
                    self.at_sentence_start = self.config.sentence_capitalisation;
                    self.pending_sentence_end = false;
                }
                self.in_inline_compound = false;
                self.last_was_word_space = false;
                decision
            }
            KeyCode::Backspace => {
                self.last_was_word_space = false;
                self.in_inline_compound = false;
                self.pending_sentence_end = false;
                if let Some(fix) = self.last_fix.take() {
                    if fix.app_id == ctx.app_id {
                        self.buffer.clear();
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
                if self.buffer.is_empty() {
                    self.buffer.clear();
                    self.in_inline_compound = false;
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
                self.last_was_word_space = true;
                decision
            }
            KeyCode::Char(ch) if is_boundary_punctuation(ch) => {
                self.last_was_word_space = false;
                let had_word = !self.buffer.is_empty();
                let decision = self.evaluate_boundary(ch, ctx);
                let replaced = matches!(decision, EngineDecision::Replace(_));
                self.pending_sentence_end = matches!(ch, '.' | '!' | '?') && !replaced;
                self.in_inline_compound =
                    (self.in_inline_compound || had_word) && !replaced && matches!(ch, '.' | ':');
                decision
            }
            KeyCode::Char(ch) => {
                self.last_fix = None;
                self.last_was_word_space = false;
                self.pending_sentence_end = false;
                self.buffer.push(ch);
                EngineDecision::NoOp
            }
        }
    }

    fn reset_all_transient(&mut self) {
        self.buffer.clear();
        self.last_fix = None;
        self.at_sentence_start = false;
        self.pending_sentence_end = false;
        self.in_inline_compound = false;
        self.last_was_word_space = false;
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
            self.at_sentence_start = false;
            return EngineDecision::NoOp;
        }

        let word = self.buffer.as_string();
        self.buffer.clear();

        let sentence_start = self.at_sentence_start;
        self.at_sentence_start = false;

        if self.in_inline_compound {
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        let lower = word.to_lowercase();

        // Skip URL scheme prefixes (`https:`, `mailto:`, etc.) even at sentence start.
        if boundary == ':'
            && matches!(
                lower.as_str(),
                "http" | "https" | "mailto" | "ftp" | "file" | "ws" | "wss"
            )
        {
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        let never_correct = self.is_never_correct(&ctx.app_id, &lower);

        // 1. Optional Yoruba/Igbo dot-below diacritics helper (`o.` -> `ọ`).
        if self.config.diacritics_helper && boundary == '.' && !never_correct {
            let allow_diacritic = word.chars().count() == 1 || !self.dictionary.contains(&lower);
            if allow_diacritic {
                let with_dot = format!("{word}.");
                if let Some(diacritic) = rules::apply_diacritic_shortcut(&with_dot) {
                    return match ctx.mode {
                        AppMode::Off => EngineDecision::NoOp,
                        AppMode::SuggestOnly => EngineDecision::Suggest(diacritic),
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
        }

        // 2. Plain-text snippet expansion (never auto-triggered in SuggestOnly mode unless shown).
        if let Some(snippet) = self.snippets.get(&word) {
            let expanded = rules::expand_snippet(
                &snippet.body,
                snippet.allow_vars,
                &self.date_str,
                &self.time_str,
                self.clipboard_text.as_deref(),
                ctx.is_password,
            );
            return self.emit_replacement(word, expanded, boundary, ctx);
        }

        // 3. CapsLock-accident fix (`tODAY` -> `Today`).
        let mut candidate: Option<String> = if !never_correct && self.config.capslock_fix {
            rules::fix_capslock_accident(&word)
        } else {
            None
        };

        // 4. Contractions + SymSpell dictionary lookup (skip URLs, emails, paths, code tokens).
        if candidate.is_none() && !never_correct && !rules::should_skip_token(&word, sentence_start)
        {
            if let Some(contraction) = rules::explicit_contraction(&lower) {
                let cased = rules::apply_case_like(&word, contraction);
                if cased != word {
                    candidate = Some(cased);
                }
            } else if let Some(correction) = self.dictionary.lookup(&word, self.config.strength) {
                let cased = rules::apply_case_like(&word, &correction);
                if cased != word {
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

        let Some(replacement) = candidate else {
            self.last_fix = None;
            return EngineDecision::NoOp;
        };

        self.emit_replacement(word, replacement, boundary, ctx)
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
        assert_eq!(output_enter, format!("{long_token}\nthe "));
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
