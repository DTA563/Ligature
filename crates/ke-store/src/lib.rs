//! Local configuration and user-managed dictionary store for Ligature.
//!
//! By design, this crate stores **only** explicit user settings, personal
//! words, snippet templates, per-app rules, and "never correct" overrides.
//! Raw keystrokes, active word buffers, and window titles are never stored.

pub mod sqlite;

use std::collections::BTreeMap;
use std::fmt;

use ke_core::AppMode;

pub use sqlite::SqliteStore;

/// Errors returned by a [`SettingsStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Io(String),
    Database(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "store I/O error: {msg}"),
            Self::Database(msg) => write!(f, "store database error: {msg}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// Key/value setting stored locally (`setting` table in SQLite).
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
    fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError>;
    fn set_setting(&mut self, key: String, value: String) -> Result<(), StoreError>;
    fn list_app_rules(&self) -> Result<Vec<AppRule>, StoreError>;
    fn upsert_app_rule(&mut self, rule: AppRule) -> Result<(), StoreError>;
    fn add_user_word(&mut self, entry: UserWord) -> Result<(), StoreError>;
    fn list_user_words(&self) -> Result<Vec<UserWord>, StoreError>;
    fn upsert_snippet(&mut self, snippet: Snippet) -> Result<(), StoreError>;
    fn list_snippets(&self) -> Result<Vec<Snippet>, StoreError>;
    fn add_never_correct(&mut self, entry: NeverCorrect) -> Result<(), StoreError>;
    fn list_never_correct(&self) -> Result<Vec<NeverCorrect>, StoreError>;
    fn wipe_everything(&mut self) -> Result<(), StoreError>;
}

/// In-memory [`SettingsStore`] implementation used in `--smoke` checks and unit tests.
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
    fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self.settings.get(key).cloned())
    }

    fn set_setting(&mut self, key: String, value: String) -> Result<(), StoreError> {
        self.settings.insert(key, value);
        Ok(())
    }

    fn list_app_rules(&self) -> Result<Vec<AppRule>, StoreError> {
        Ok(self
            .app_rules
            .iter()
            .map(|(exe, &mode)| AppRule {
                exe: exe.clone(),
                mode,
            })
            .collect())
    }

    fn upsert_app_rule(&mut self, rule: AppRule) -> Result<(), StoreError> {
        self.app_rules.insert(rule.exe, rule.mode);
        Ok(())
    }

    fn add_user_word(&mut self, entry: UserWord) -> Result<(), StoreError> {
        if !self
            .user_words
            .iter()
            .any(|existing| existing.word == entry.word)
        {
            self.user_words.push(entry);
        }
        Ok(())
    }

    fn list_user_words(&self) -> Result<Vec<UserWord>, StoreError> {
        Ok(self.user_words.clone())
    }

    fn upsert_snippet(&mut self, snippet: Snippet) -> Result<(), StoreError> {
        if let Some(existing) = self
            .snippets
            .iter_mut()
            .find(|existing| existing.trigger == snippet.trigger)
        {
            *existing = snippet;
        } else {
            self.snippets.push(snippet);
        }
        Ok(())
    }

    fn list_snippets(&self) -> Result<Vec<Snippet>, StoreError> {
        Ok(self.snippets.clone())
    }

    fn add_never_correct(&mut self, entry: NeverCorrect) -> Result<(), StoreError> {
        if !self.never_correct.contains(&entry) {
            self.never_correct.push(entry);
        }
        Ok(())
    }

    fn list_never_correct(&self) -> Result<Vec<NeverCorrect>, StoreError> {
        Ok(self.never_correct.clone())
    }

    fn wipe_everything(&mut self) -> Result<(), StoreError> {
        self.settings.clear();
        self.app_rules.clear();
        self.user_words.clear();
        self.snippets.clear();
        self.never_correct.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_manages_rules_words_and_wipe() {
        let mut store = MemoryStore::new();
        assert!(store
            .set_setting(String::from("strength"), String::from("standard"))
            .is_ok());
        assert!(store
            .upsert_app_rule(AppRule {
                exe: String::from("windowsterminal.exe"),
                mode: AppMode::Off,
            })
            .is_ok());
        assert!(store
            .add_user_word(UserWord {
                word: String::from("abeg"),
                kind: WordKind::LocalPack,
            })
            .is_ok());
        assert!(store
            .upsert_snippet(Snippet {
                trigger: String::from("omw"),
                body: String::from("On my way!"),
                allow_vars: false,
            })
            .is_ok());
        assert!(store
            .add_never_correct(NeverCorrect {
                word: String::from("wahala"),
                app: None,
            })
            .is_ok());

        assert_eq!(
            store.get_setting("strength").ok().flatten(),
            Some(String::from("standard"))
        );
        assert_eq!(store.list_app_rules().map(|v| v.len()).ok(), Some(1));
        assert_eq!(store.list_user_words().map(|v| v.len()).ok(), Some(1));
        assert_eq!(store.list_snippets().map(|v| v.len()).ok(), Some(1));
        assert_eq!(store.list_never_correct().map(|v| v.len()).ok(), Some(1));

        assert!(store.wipe_everything().is_ok());
        assert_eq!(store.get_setting("strength").ok().flatten(), None);
        assert!(store.list_app_rules().is_ok_and(|v| v.is_empty()));
        assert!(store.list_user_words().is_ok_and(|v| v.is_empty()));
        assert!(store.list_snippets().is_ok_and(|v| v.is_empty()));
        assert!(store.list_never_correct().is_ok_and(|v| v.is_empty()));
    }
}
