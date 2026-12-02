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

/// Complete local settings snapshot suitable for user export.
///
/// Contains only explicit configuration, rules, dictionary words, snippets,
/// and "never correct" overrides—never keystrokes, buffers, or window titles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsSnapshot {
    pub settings: Vec<Setting>,
    pub app_rules: Vec<AppRule>,
    pub user_words: Vec<UserWord>,
    pub snippets: Vec<Snippet>,
    pub never_correct: Vec<NeverCorrect>,
}

/// Persistence interface for user preferences and dictionary overrides.
pub trait SettingsStore {
    fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError>;
    fn set_setting(&mut self, key: String, value: String) -> Result<(), StoreError>;
    fn list_settings(&self) -> Result<Vec<Setting>, StoreError>;
    fn list_app_rules(&self) -> Result<Vec<AppRule>, StoreError>;
    fn upsert_app_rule(&mut self, rule: AppRule) -> Result<(), StoreError>;
    fn remove_app_rule(&mut self, exe: &str) -> Result<(), StoreError>;
    fn add_user_word(&mut self, entry: UserWord) -> Result<(), StoreError>;
    fn remove_user_word(&mut self, word: &str) -> Result<(), StoreError>;
    fn list_user_words(&self) -> Result<Vec<UserWord>, StoreError>;
    fn upsert_snippet(&mut self, snippet: Snippet) -> Result<(), StoreError>;
    fn remove_snippet(&mut self, trigger: &str) -> Result<(), StoreError>;
    fn list_snippets(&self) -> Result<Vec<Snippet>, StoreError>;
    fn add_never_correct(&mut self, entry: NeverCorrect) -> Result<(), StoreError>;
    fn remove_never_correct(&mut self, word: &str, app: Option<&str>) -> Result<(), StoreError>;
    fn list_never_correct(&self) -> Result<Vec<NeverCorrect>, StoreError>;
    fn wipe_everything(&mut self) -> Result<(), StoreError>;

    /// Exports a complete snapshot of local settings, rules, words, snippets, and overrides.
    fn export_snapshot(&self) -> Result<SettingsSnapshot, StoreError> {
        Ok(SettingsSnapshot {
            settings: self.list_settings()?,
            app_rules: self.list_app_rules()?,
            user_words: self.list_user_words()?,
            snippets: self.list_snippets()?,
            never_correct: self.list_never_correct()?,
        })
    }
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

    fn list_settings(&self) -> Result<Vec<Setting>, StoreError> {
        Ok(self
            .settings
            .iter()
            .map(|(key, value)| Setting {
                key: key.clone(),
                value: value.clone(),
            })
            .collect())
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

    fn remove_app_rule(&mut self, exe: &str) -> Result<(), StoreError> {
        self.app_rules.remove(exe);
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

    fn remove_user_word(&mut self, word: &str) -> Result<(), StoreError> {
        self.user_words.retain(|existing| existing.word != word);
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

    fn remove_snippet(&mut self, trigger: &str) -> Result<(), StoreError> {
        self.snippets.retain(|existing| existing.trigger != trigger);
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

    fn remove_never_correct(&mut self, word: &str, app: Option<&str>) -> Result<(), StoreError> {
        self.never_correct
            .retain(|existing| !(existing.word == word && existing.app.as_deref() == app));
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

    #[test]
    fn memory_store_supports_removals_and_snapshot_export() {
        let mut store = MemoryStore::new();
        assert!(store
            .set_setting(String::from("theme"), String::from("dark"))
            .is_ok());
        assert!(store
            .upsert_app_rule(AppRule {
                exe: String::from("notepad.exe"),
                mode: AppMode::Autocorrect,
            })
            .is_ok());
        assert!(store
            .upsert_app_rule(AppRule {
                exe: String::from("code.exe"),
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
            .add_user_word(UserWord {
                word: String::from("ligature"),
                kind: WordKind::Personal,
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
        assert!(store
            .add_never_correct(NeverCorrect {
                word: String::from("wahala"),
                app: Some(String::from("notepad.exe")),
            })
            .is_ok());

        let snap = match store.export_snapshot() {
            Ok(s) => s,
            Err(err) => panic!("export_snapshot failed: {err}"),
        };
        assert_eq!(snap.settings.len(), 1);
        assert_eq!(snap.app_rules.len(), 2);
        assert_eq!(snap.user_words.len(), 2);
        assert_eq!(snap.snippets.len(), 1);
        assert_eq!(snap.never_correct.len(), 2);

        assert!(store.remove_app_rule("code.exe").is_ok());
        assert!(store.remove_user_word("abeg").is_ok());
        assert!(store.remove_snippet("omw").is_ok());
        assert!(store
            .remove_never_correct("wahala", Some("notepad.exe"))
            .is_ok());
        // Removing missing entries is idempotent.
        assert!(store.remove_app_rule("missing.exe").is_ok());
        assert!(store.remove_user_word("missing").is_ok());
        assert!(store.remove_snippet("missing").is_ok());
        assert!(store.remove_never_correct("missing", None).is_ok());

        let after = match store.export_snapshot() {
            Ok(s) => s,
            Err(err) => panic!("export_snapshot after removal failed: {err}"),
        };
        assert_eq!(after.app_rules.len(), 1);
        assert_eq!(after.app_rules[0].exe, "notepad.exe");
        assert_eq!(after.user_words.len(), 1);
        assert_eq!(after.user_words[0].word, "ligature");
        assert!(after.snippets.is_empty());
        assert_eq!(after.never_correct.len(), 1);
        assert_eq!(after.never_correct[0].app, None);
    }
}
