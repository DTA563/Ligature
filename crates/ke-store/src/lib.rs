//! Local configuration and user-managed dictionary store for Ligature.
//!
//! By design, this crate stores **only** explicit user settings, personal
//! words, snippet templates, per-app rules, and "never correct" overrides.
//! Raw keystrokes, active word buffers, and window titles are never stored.

use std::collections::BTreeMap;

use ke_core::AppMode;

/// Key/value setting stored locally (`setting` table in M3 SQLite).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub key: String,
    pub value: String,
}

/// Classification of a user-added word (`user_word` table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordKind {
    Personal,
    LocalPack,
}

/// Entry in the user's personal dictionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserWord {
    pub word: String,
    pub kind: WordKind,
}

/// User-defined plain-text snippet expansion (`snippet` table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub trigger: String,
    pub body: String,
    pub allow_vars: bool,
}

/// Per-application mode override (`app_rule` table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppRule {
    pub exe: String,
    pub mode: AppMode,
}

/// Word suppressed from autocorrection globally or for one app (`never_correct` table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeverCorrect {
    pub word: String,
    pub app: Option<String>,
}

/// Persistence interface for user preferences and dictionary overrides.
pub trait SettingsStore {
    fn get_setting(&self, key: &str) -> Option<&str>;
    fn set_setting(&mut self, key: String, value: String);
    fn list_app_rules(&self) -> Vec<AppRule>;
    fn upsert_app_rule(&mut self, rule: AppRule);
    fn add_user_word(&mut self, entry: UserWord);
    fn list_user_words(&self) -> &[UserWord];
    fn upsert_snippet(&mut self, snippet: Snippet);
    fn list_snippets(&self) -> &[Snippet];
    fn add_never_correct(&mut self, entry: NeverCorrect);
    fn list_never_correct(&self) -> &[NeverCorrect];
    fn wipe_everything(&mut self);
}

/// In-memory [`SettingsStore`] implementation used in M0 and unit tests.
///
/// M3 adds a SQLite implementation backed by `%LOCALAPPDATA%\Ligature\data.db`.
#[derive(Debug, Default)]
pub struct MemoryStore {
    settings: BTreeMap<String, String>,
    app_rules: BTreeMap<String, AppMode>,
    user_words: Vec<UserWord>,
    snippets: Vec<Snippet>,
    never_correct: Vec<NeverCorrect>,
}

impl MemoryStore {
    /// Creates an empty [`MemoryStore`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SettingsStore for MemoryStore {
    fn get_setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(String::as_str)
    }

    fn set_setting(&mut self, key: String, value: String) {
        self.settings.insert(key, value);
    }

    fn list_app_rules(&self) -> Vec<AppRule> {
        self.app_rules
            .iter()
            .map(|(exe, &mode)| AppRule {
                exe: exe.clone(),
                mode,
            })
            .collect()
    }

    fn upsert_app_rule(&mut self, rule: AppRule) {
        self.app_rules.insert(rule.exe, rule.mode);
    }

    fn add_user_word(&mut self, entry: UserWord) {
        if !self
            .user_words
            .iter()
            .any(|existing| existing.word == entry.word)
        {
            self.user_words.push(entry);
        }
    }

    fn list_user_words(&self) -> &[UserWord] {
        &self.user_words
    }

    fn upsert_snippet(&mut self, snippet: Snippet) {
        if let Some(existing) = self
            .snippets
            .iter_mut()
            .find(|existing| existing.trigger == snippet.trigger)
        {
            *existing = snippet;
        } else {
            self.snippets.push(snippet);
        }
    }

    fn list_snippets(&self) -> &[Snippet] {
        &self.snippets
    }

    fn add_never_correct(&mut self, entry: NeverCorrect) {
        if !self.never_correct.contains(&entry) {
            self.never_correct.push(entry);
        }
    }

    fn list_never_correct(&self) -> &[NeverCorrect] {
        &self.never_correct
    }

    fn wipe_everything(&mut self) {
        self.settings.clear();
        self.app_rules.clear();
        self.user_words.clear();
        self.snippets.clear();
        self.never_correct.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_manages_rules_words_and_wipe() {
        let mut store = MemoryStore::new();
        store.set_setting(String::from("strength"), String::from("standard"));
        store.upsert_app_rule(AppRule {
            exe: String::from("windowsterminal.exe"),
            mode: AppMode::Off,
        });
        store.add_user_word(UserWord {
            word: String::from("abeg"),
            kind: WordKind::LocalPack,
        });
        store.upsert_snippet(Snippet {
            trigger: String::from("omw"),
            body: String::from("On my way!"),
            allow_vars: false,
        });
        store.add_never_correct(NeverCorrect {
            word: String::from("wahala"),
            app: None,
        });

        assert_eq!(store.get_setting("strength"), Some("standard"));
        assert_eq!(store.list_app_rules().len(), 1);
        assert_eq!(store.list_user_words().len(), 1);
        assert_eq!(store.list_snippets().len(), 1);
        assert_eq!(store.list_never_correct().len(), 1);

        store.wipe_everything();
        assert_eq!(store.get_setting("strength"), None);
        assert!(store.list_app_rules().is_empty());
        assert!(store.list_user_words().is_empty());
        assert!(store.list_snippets().is_empty());
        assert!(store.list_never_correct().is_empty());
    }
}
