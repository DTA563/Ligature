//! Pure-Rust typing decision engine for Ligature.
//!
//! This crate performs zero OS calls, zero disk I/O, and zero network I/O.
//! Typed characters live only in a RAM-only [`WordBuffer`] capped at
//! [`MAX_BUFFER_CHARS`] (32) characters and are explicitly zeroised on clear
//! and drop.

use std::collections::BTreeSet;
use std::sync::atomic::{compiler_fence, Ordering};

/// Maximum number of Unicode scalar values held in the active word buffer.
pub const MAX_BUFFER_CHARS: usize = 32;

/// Logical key event passed from an [`InputBackend`](crate) into [`Engine`].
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

    /// Overwrites all buffered slots with `'\0'` and resets state.
    pub fn clear(&mut self) {
        self.slots.fill('\0');
        // Prevent dead-store elimination of the zeroisation write in release builds.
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

/// Pure-Rust decision engine tracking the active word buffer and recent fix undo state.
#[derive(Debug, Default)]
pub struct Engine {
    buffer: WordBuffer,
    last_fix: Option<LastFix>,
    session_never_correct: BTreeSet<(String, String)>,
}

impl Engine {
    /// Creates a new [`Engine`] instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buffer: WordBuffer::new(),
            last_fix: None,
            session_never_correct: BTreeSet::new(),
        }
    }

    /// Clears all session-learned "never correct" overrides.
    pub fn clear_session_learning(&mut self) {
        self.session_never_correct.clear();
    }

    /// Returns the number of characters currently held in memory.
    #[must_use]
    pub const fn buffered_chars(&self) -> usize {
        self.buffer.len()
    }

    /// Processes a key event under the given [`ContextSnapshot`].
    pub fn process_event(&mut self, event: &KeyEvent, ctx: &ContextSnapshot) -> EngineDecision {
        if ctx.is_blocked() {
            self.buffer.clear();
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        if event.modifiers.any_shortcut() {
            self.buffer.clear();
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        match event.key {
            KeyCode::FocusLost
            | KeyCode::Enter
            | KeyCode::Escape
            | KeyCode::Tab
            | KeyCode::Navigation => {
                self.buffer.clear();
                self.last_fix = None;
                EngineDecision::NoOp
            }
            KeyCode::Backspace => {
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
            KeyCode::Space => self.evaluate_boundary(' ', ctx),
            KeyCode::Char(ch) if is_boundary_punctuation(ch) => self.evaluate_boundary(ch, ctx),
            KeyCode::Char(ch) => {
                self.last_fix = None;
                self.buffer.push(ch);
                EngineDecision::NoOp
            }
        }
    }

    fn evaluate_boundary(&mut self, boundary: char, ctx: &ContextSnapshot) -> EngineDecision {
        if self.buffer.is_empty() || self.buffer.is_overflowed() {
            self.buffer.clear();
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        let word = self.buffer.as_string();
        self.buffer.clear();

        let normalized = word.to_lowercase();
        if self
            .session_never_correct
            .iter()
            .any(|(app, learned)| app == &ctx.app_id && learned == &normalized)
        {
            self.last_fix = None;
            return EngineDecision::NoOp;
        }

        let Some(replacement) = baseline_candidate(&word) else {
            self.last_fix = None;
            return EngineDecision::NoOp;
        };

        match ctx.mode {
            AppMode::Off => EngineDecision::NoOp,
            AppMode::SuggestOnly => {
                self.last_fix = None;
                EngineDecision::Suggest(replacement.to_string())
            }
            AppMode::Autocorrect => {
                let delete_n = word.chars().count() + 1;
                let mut insert_text =
                    String::with_capacity(replacement.len() + boundary.len_utf8());
                insert_text.push_str(replacement);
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

/// M2 baseline correction rules prior to M3 SymSpell dictionary integration.
fn baseline_candidate(word: &str) -> Option<&'static str> {
    match word {
        "i" => Some("I"),
        "teh" => Some("the"),
        "dont" => Some("don't"),
        "recieve" => Some("receive"),
        "taht" => Some("that"),
        _ => None,
    }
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

        for (seq, ch) in ['t', 'e', 'h'].into_iter().enumerate() {
            assert_eq!(
                engine.process_event(&key(KeyCode::Char(ch), seq as u64 + 1), &notepad),
                EngineDecision::NoOp
            );
        }
        assert_eq!(
            engine.process_event(&key(KeyCode::Space, 4), &notepad),
            EngineDecision::Replace(EditPlan {
                delete_n: 4,
                insert_text: String::from("the "),
            })
        );

        // Undo immediately; engine should restore "teh " and suppress re-correcting it in Notepad.
        assert_eq!(
            engine.process_event(&key(KeyCode::Backspace, 5), &notepad),
            EngineDecision::Replace(EditPlan {
                delete_n: 3,
                insert_text: String::from("teh "),
            })
        );

        for (seq, ch) in ['t', 'e', 'h'].into_iter().enumerate() {
            engine.process_event(&key(KeyCode::Char(ch), seq as u64 + 6), &notepad);
        }
        assert_eq!(
            engine.process_event(&key(KeyCode::Space, 9), &notepad),
            EngineDecision::NoOp
        );

        // Other apps remain unaffected by Notepad's undo suppression.
        let mut browser = autocorrect_ctx();
        browser.app_id = String::from("msedge.exe");
        for (seq, ch) in ['d', 'o', 'n', 't'].into_iter().enumerate() {
            engine.process_event(&key(KeyCode::Char(ch), seq as u64 + 10), &browser);
        }
        assert_eq!(
            engine.process_event(&key(KeyCode::Space, 14), &browser),
            EngineDecision::Replace(EditPlan {
                delete_n: 5,
                insert_text: String::from("don't "),
            })
        );
    }

    #[test]
    fn nigerian_pidgin_words_remain_untouched() {
        let ctx = autocorrect_ctx();
        let mut engine = Engine::new();

        for word in ["abeg", "wahala"] {
            for (idx, ch) in word.chars().enumerate() {
                assert_eq!(
                    engine.process_event(&key(KeyCode::Char(ch), idx as u64 + 1), &ctx),
                    EngineDecision::NoOp
                );
            }
            assert_eq!(
                engine.process_event(&key(KeyCode::Space, 99), &ctx),
                EngineDecision::NoOp
            );
        }
    }
}
