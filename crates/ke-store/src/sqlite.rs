//! SQLite-backed [`SettingsStore`] implementation (`%LOCALAPPDATA%\Ligature\data.db`).
//!
//! Stores only explicit configuration, personal words, snippets, per-app rules,
//! and "never correct" overrides—never keystrokes or typed text.

use std::fs;
use std::path::Path;

use ke_core::AppMode;
use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    AppRule, NeverCorrect, Setting, SettingsStore, Snippet, StoreError, UserWord, WordKind,
};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS setting (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS user_word (
    word TEXT PRIMARY KEY,
    kind TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS snippet (
    trigger TEXT PRIMARY KEY,
    body TEXT NOT NULL,
    allow_vars INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS app_rule (
    exe TEXT PRIMARY KEY,
    mode TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS never_correct (
    word TEXT NOT NULL,
    app TEXT NOT NULL,
    PRIMARY KEY (word, app)
);
"#;

/// Local SQLite persistence store for Ligature settings and dictionary overrides.
#[derive(Debug)]
pub struct SqliteStore {
    conn: Connection,
}

impl SqliteStore {
    /// Opens (and migrates if needed) a SQLite database at `path`.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| StoreError::Io(err.to_string()))?;
            }
        }
        let conn = Connection::open(path).map_err(|err| StoreError::Database(err.to_string()))?;
        Self::init(conn)
    }

    /// Opens an isolated in-memory SQLite database (useful for tests).
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn =
            Connection::open_in_memory().map_err(|err| StoreError::Database(err.to_string()))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch("PRAGMA busy_timeout = 2000; PRAGMA secure_delete = ON;")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|err| StoreError::Database(err.to_string()))?;
        conn.execute(
            "INSERT OR IGNORE INTO schema_meta (key, value) VALUES ('version', '1')",
            [],
        )
        .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(Self { conn })
    }
}

fn mode_to_str(mode: AppMode) -> &'static str {
    match mode {
        AppMode::Off => "off",
        AppMode::SuggestOnly => "suggest_only",
        AppMode::Autocorrect => "autocorrect",
    }
}

fn str_to_mode(raw: &str) -> AppMode {
    match raw {
        "off" => AppMode::Off,
        "autocorrect" => AppMode::Autocorrect,
        _ => AppMode::SuggestOnly,
    }
}

fn word_kind_to_str(kind: WordKind) -> &'static str {
    match kind {
        WordKind::Personal => "personal",
        WordKind::LocalPack => "local_pack",
    }
}

fn str_to_word_kind(raw: &str) -> WordKind {
    match raw {
        "local_pack" => WordKind::LocalPack,
        _ => WordKind::Personal,
    }
}

impl SettingsStore for SqliteStore {
    fn get_setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        self.conn
            .query_row(
                "SELECT value FROM setting WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn set_setting(&mut self, key: String, value: String) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT INTO setting (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn list_settings(&self) -> Result<Vec<Setting>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT key, value FROM setting ORDER BY key")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Setting {
                    key: row.get(0)?,
                    value: row.get(1)?,
                })
            })
            .map_err(|err| StoreError::Database(err.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn list_app_rules(&self) -> Result<Vec<AppRule>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT exe, mode FROM app_rule ORDER BY exe")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let exe: String = row.get(0)?;
                let mode_str: String = row.get(1)?;
                Ok(AppRule {
                    exe,
                    mode: str_to_mode(&mode_str),
                })
            })
            .map_err(|err| StoreError::Database(err.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn upsert_app_rule(&mut self, rule: AppRule) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT INTO app_rule (exe, mode) VALUES (?1, ?2)
                 ON CONFLICT(exe) DO UPDATE SET mode = excluded.mode",
                params![rule.exe, mode_to_str(rule.mode)],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn remove_app_rule(&mut self, exe: &str) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM app_rule WHERE exe = ?1", params![exe])
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn add_user_word(&mut self, entry: UserWord) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO user_word (word, kind) VALUES (?1, ?2)",
                params![entry.word, word_kind_to_str(entry.kind)],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn remove_user_word(&mut self, word: &str) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM user_word WHERE word = ?1", params![word])
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn list_user_words(&self) -> Result<Vec<UserWord>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT word, kind FROM user_word ORDER BY word")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let word: String = row.get(0)?;
                let kind_str: String = row.get(1)?;
                Ok(UserWord {
                    word,
                    kind: str_to_word_kind(&kind_str),
                })
            })
            .map_err(|err| StoreError::Database(err.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn upsert_snippet(&mut self, snippet: Snippet) -> Result<(), StoreError> {
        self.conn
            .execute(
                "INSERT INTO snippet (trigger, body, allow_vars) VALUES (?1, ?2, ?3)
                 ON CONFLICT(trigger) DO UPDATE SET body = excluded.body, allow_vars = excluded.allow_vars",
                params![snippet.trigger, snippet.body, i64::from(snippet.allow_vars)],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn remove_snippet(&mut self, trigger: &str) -> Result<(), StoreError> {
        self.conn
            .execute("DELETE FROM snippet WHERE trigger = ?1", params![trigger])
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn list_snippets(&self) -> Result<Vec<Snippet>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT trigger, body, allow_vars FROM snippet ORDER BY trigger")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let trigger: String = row.get(0)?;
                let body: String = row.get(1)?;
                let allow_vars: i64 = row.get(2)?;
                Ok(Snippet {
                    trigger,
                    body,
                    allow_vars: allow_vars != 0,
                })
            })
            .map_err(|err| StoreError::Database(err.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn add_never_correct(&mut self, entry: NeverCorrect) -> Result<(), StoreError> {
        let app_key = entry.app.unwrap_or_default();
        self.conn
            .execute(
                "INSERT OR IGNORE INTO never_correct (word, app) VALUES (?1, ?2)",
                params![entry.word, app_key],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn remove_never_correct(&mut self, word: &str, app: Option<&str>) -> Result<(), StoreError> {
        let app_key = app.unwrap_or_default();
        self.conn
            .execute(
                "DELETE FROM never_correct WHERE word = ?1 AND app = ?2",
                params![word, app_key],
            )
            .map_err(|err| StoreError::Database(err.to_string()))?;
        Ok(())
    }

    fn list_never_correct(&self) -> Result<Vec<NeverCorrect>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT word, app FROM never_correct ORDER BY word, app")
            .map_err(|err| StoreError::Database(err.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let word: String = row.get(0)?;
                let app_raw: String = row.get(1)?;
                Ok(NeverCorrect {
                    word,
                    app: if app_raw.is_empty() {
                        None
                    } else {
                        Some(app_raw)
                    },
                })
            })
            .map_err(|err| StoreError::Database(err.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|err| StoreError::Database(err.to_string()))
    }

    fn wipe_everything(&mut self) -> Result<(), StoreError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|err| StoreError::Database(err.to_string()))?;
        for table in [
            "setting",
            "user_word",
            "snippet",
            "app_rule",
            "never_correct",
        ] {
            let sql = format!("DELETE FROM {table}");
            tx.execute(&sql, [])
                .map_err(|err| StoreError::Database(err.to_string()))?;
        }
        tx.commit()
            .map_err(|err| StoreError::Database(err.to_string()))?;
        self.conn
            .execute_batch("VACUUM;")
            .map_err(|err| StoreError::Database(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sqlite_in_memory_crud_and_wipe() {
        let mut store = match SqliteStore::open_in_memory() {
            Ok(s) => s,
            Err(err) => panic!("failed to open in-memory sqlite: {err}"),
        };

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
    fn sqlite_file_persists_across_reopen() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let db_path = std::env::temp_dir().join(format!("ligature-store-test-{nonce}.db"));

        {
            let mut store = match SqliteStore::open(&db_path) {
                Ok(s) => s,
                Err(err) => panic!("failed to open temp sqlite: {err}"),
            };
            assert!(store
                .set_setting(String::from("pack_pcm"), String::from("true"))
                .is_ok());
            assert!(store
                .add_never_correct(NeverCorrect {
                    word: String::from("japa"),
                    app: Some(String::from("notepad.exe")),
                })
                .is_ok());
        }

        {
            let reopened = match SqliteStore::open(&db_path) {
                Ok(s) => s,
                Err(err) => panic!("failed to reopen temp sqlite: {err}"),
            };
            assert_eq!(
                reopened.get_setting("pack_pcm").ok().flatten(),
                Some(String::from("true"))
            );
            let never = reopened.list_never_correct().unwrap_or_default();
            assert_eq!(never.len(), 1);
            assert_eq!(never[0].word, "japa");
            assert_eq!(never[0].app.as_deref(), Some("notepad.exe"));
        }

        let _ = fs::remove_file(&db_path);
    }

    #[test]
    fn sqlite_removals_and_snapshot_export() {
        let mut store = match SqliteStore::open_in_memory() {
            Ok(s) => s,
            Err(err) => panic!("failed to open in-memory sqlite: {err}"),
        };

        assert!(store
            .set_setting(String::from("strength"), String::from("gentle"))
            .is_ok());
        assert!(store
            .set_setting(String::from("theme"), String::from("light"))
            .is_ok());
        assert!(store
            .upsert_app_rule(AppRule {
                exe: String::from("notepad.exe"),
                mode: AppMode::Autocorrect,
            })
            .is_ok());
        assert!(store
            .upsert_app_rule(AppRule {
                exe: String::from("wt.exe"),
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
        assert_eq!(snap.settings.len(), 2);
        assert_eq!(snap.app_rules.len(), 2);
        assert_eq!(snap.user_words.len(), 2);
        assert_eq!(snap.snippets.len(), 1);
        assert_eq!(snap.never_correct.len(), 2);

        assert!(store.remove_app_rule("wt.exe").is_ok());
        assert!(store.remove_user_word("abeg").is_ok());
        assert!(store.remove_snippet("omw").is_ok());
        assert!(store.remove_never_correct("wahala", None).is_ok());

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
        assert_eq!(after.never_correct[0].app.as_deref(), Some("notepad.exe"));
    }

    #[test]
    fn sqlite_wipe_purges_free_pages_on_disk() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let db_path = std::env::temp_dir().join(format!("ligature-wipe-test-{nonce}.db"));
        let secret_marker = "secretpersonalmarkerword";

        {
            let mut store = match SqliteStore::open(&db_path) {
                Ok(s) => s,
                Err(err) => panic!("failed to open temp sqlite: {err}"),
            };
            assert!(store
                .add_user_word(UserWord {
                    word: String::from(secret_marker),
                    kind: WordKind::Personal,
                })
                .is_ok());
            assert!(store.wipe_everything().is_ok());
        }

        let raw_bytes = match fs::read(&db_path) {
            Ok(b) => b,
            Err(err) => panic!("failed to read temp sqlite bytes: {err}"),
        };
        assert!(
            !raw_bytes
                .windows(secret_marker.len())
                .any(|w| w == secret_marker.as_bytes()),
            "deleted word bytes survived wipe_everything + VACUUM in SQLite file"
        );
        let _ = fs::remove_file(&db_path);
    }
}
