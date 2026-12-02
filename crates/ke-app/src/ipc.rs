//! Typed Tauri 2 IPC DTOs and host [`AppController`] for Ligature (M5).
//!
//! All DTOs serialize to `camelCase` JSON for 1:1 parity with the React UI.
//! Raw keystrokes are never persisted or exposed over IPC; only explicit
//! configuration, dictionary/snippet rules, aggregate counts, and opt-in
//! RAM-only Ledger summaries cross this boundary.

use std::path::PathBuf;

use ke_core::{
    AppMode, ContextSnapshot, Engine, EngineConfig, EngineDecision, KeyCode, KeyEvent, Modifiers,
    SnippetDef, Strength, MAX_BUFFER_CHARS,
};
use ke_input::policy::normalize_exe_name;
use ke_store::{
    AppRule, MemoryStore, NeverCorrect, SettingsStore, Snippet, SqliteStore, UserWord, WordKind,
};
use serde::{Deserialize, Serialize};

use crate::ledger::{zeroize_string, Ledger, LedgerEntry, LedgerKind};

/// Operating mode serialized for the Settings and Pill UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppModeDto {
    Off,
    SuggestOnly,
    Autocorrect,
}

impl From<AppMode> for AppModeDto {
    fn from(value: AppMode) -> Self {
        match value {
            AppMode::Off => Self::Off,
            AppMode::SuggestOnly => Self::SuggestOnly,
            AppMode::Autocorrect => Self::Autocorrect,
        }
    }
}

impl From<AppModeDto> for AppMode {
    fn from(value: AppModeDto) -> Self {
        match value {
            AppModeDto::Off => Self::Off,
            AppModeDto::SuggestOnly => Self::SuggestOnly,
            AppModeDto::Autocorrect => Self::Autocorrect,
        }
    }
}

/// Correction aggressiveness preset serialized for UI controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StrengthDto {
    Gentle,
    Standard,
    Eager,
}

impl StrengthDto {
    const fn as_setting_str(self) -> &'static str {
        match self {
            Self::Gentle => "gentle",
            Self::Standard => "standard",
            Self::Eager => "eager",
        }
    }

    fn from_setting_str(raw: Option<&str>) -> Self {
        match raw {
            Some("gentle") => Self::Gentle,
            Some("eager") => Self::Eager,
            _ => Self::Standard,
        }
    }
}

impl From<Strength> for StrengthDto {
    fn from(value: Strength) -> Self {
        match value {
            Strength::Gentle => Self::Gentle,
            Strength::Standard => Self::Standard,
            Strength::Eager => Self::Eager,
        }
    }
}

impl From<StrengthDto> for Strength {
    fn from(value: StrengthDto) -> Self {
        match value {
            StrengthDto::Gentle => Self::Gentle,
            StrengthDto::Standard => Self::Standard,
            StrengthDto::Eager => Self::Eager,
        }
    }
}

/// UI color theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeModeDto {
    System,
    Light,
    Dark,
}

impl ThemeModeDto {
    const fn as_setting_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn from_setting_str(raw: Option<&str>) -> Self {
        match raw {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::System,
        }
    }
}

/// Classification of a dictionary entry (`personal` or `localPack`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WordKindDto {
    Personal,
    LocalPack,
}

impl From<WordKind> for WordKindDto {
    fn from(value: WordKind) -> Self {
        match value {
            WordKind::Personal => Self::Personal,
            WordKind::LocalPack => Self::LocalPack,
        }
    }
}

impl From<WordKindDto> for WordKind {
    fn from(value: WordKindDto) -> Self {
        match value {
            WordKindDto::Personal => Self::Personal,
            WordKindDto::LocalPack => Self::LocalPack,
        }
    }
}

/// Kind of entry stored in the RAM-only Ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LedgerKindDto {
    Fixed,
    Kept,
}

impl From<LedgerKind> for LedgerKindDto {
    fn from(value: LedgerKind) -> Self {
        match value {
            LedgerKind::Fixed => Self::Fixed,
            LedgerKind::Kept => Self::Kept,
        }
    }
}

/// Live engine status summary (`0 characters stored` / `0 network requests`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub enabled: bool,
    pub autocorrect_enabled: bool,
    pub mode: AppModeDto,
    pub current_app: Option<String>,
    pub pause_reason: Option<String>,
    pub buffered_chars: usize,
    pub network_activity: bool,
    pub ledger_enabled: bool,
    pub dictionary_words: usize,
}

/// Per-application mode rule DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRuleDto {
    pub exe: String,
    pub mode: AppModeDto,
}

/// Personal or local-pack dictionary word DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserWordDto {
    pub word: String,
    pub kind: WordKindDto,
}

/// Plain-text snippet expansion DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetDto {
    pub trigger: String,
    pub body: String,
    pub allow_vars: bool,
}

/// Complete engine and UI options payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineOptionsDto {
    pub strength: StrengthDto,
    pub suggest_only_global: bool,
    pub enable_en_ng: bool,
    pub enable_pcm: bool,
    pub sentence_capitalisation: bool,
    pub capslock_fix: bool,
    pub double_space_period: bool,
    pub diacritics_helper: bool,
    pub theme: ThemeModeDto,
    pub dyslexia_font: bool,
    pub hotkey: String,
}

impl Default for EngineOptionsDto {
    fn default() -> Self {
        Self {
            strength: StrengthDto::Standard,
            suggest_only_global: false,
            enable_en_ng: true,
            enable_pcm: true,
            sentence_capitalisation: true,
            capslock_fix: true,
            double_space_period: false,
            diacritics_helper: false,
            theme: ThemeModeDto::System,
            dyslexia_font: false,
            hotkey: String::from("Ctrl+Alt+P"),
        }
    }
}

impl EngineOptionsDto {
    fn to_engine_config(&self) -> EngineConfig {
        EngineConfig {
            strength: Strength::from(self.strength),
            enable_en_ng: self.enable_en_ng,
            enable_pcm: self.enable_pcm,
            sentence_capitalisation: self.sentence_capitalisation,
            capslock_fix: self.capslock_fix,
            double_space_period: self.double_space_period,
            diacritics_helper: self.diacritics_helper,
        }
    }
}

/// Opt-in RAM-only Ledger entry DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntryDto {
    pub id: u64,
    pub original: String,
    pub replacement: String,
    pub app_id: String,
    pub kind: LedgerKindDto,
    pub timestamp_label: String,
}

impl From<LedgerEntry> for LedgerEntryDto {
    fn from(value: LedgerEntry) -> Self {
        Self {
            id: value.id,
            original: value.original,
            replacement: value.replacement,
            app_id: value.app_id,
            kind: LedgerKindDto::from(value.kind),
            timestamp_label: value.timestamp_label,
        }
    }
}

/// Never-correct suppression rule DTO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeverCorrectDto {
    pub word: String,
    pub app: Option<String>,
}

/// Complete local settings export DTO (zero keystrokes, zero window titles, zero Ledger).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsExportDto {
    pub options: EngineOptionsDto,
    pub app_rules: Vec<AppRuleDto>,
    pub user_words: Vec<UserWordDto>,
    pub snippets: Vec<SnippetDto>,
    pub never_correct: Vec<NeverCorrectDto>,
}

/// Result returned to the in-app Test field after evaluating a key event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestFieldResultDto {
    pub decision: String,
    pub delete_n: usize,
    pub insert_text: String,
    pub suggestion: Option<String>,
    pub buffered_chars: usize,
}

/// Stateful host controller backing all Ligature Tauri IPC commands.
pub struct AppController {
    store: Box<dyn SettingsStore + Send>,
    engine: Engine,
    ledger: Ledger,
    options: EngineOptionsDto,
    enabled: bool,
    current_app: Option<String>,
    pause_reason: Option<String>,
    next_seq: u64,
    test_word: String,
}

impl Drop for AppController {
    fn drop(&mut self) {
        zeroize_string(&mut self.test_word);
        self.ledger.clear();
    }
}

/// Opens the local `%LOCALAPPDATA%\Ligature\data.db` store, falling back to RAM-only storage.
#[must_use]
pub fn open_local_store() -> Box<dyn SettingsStore + Send> {
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let db_path = PathBuf::from(local_app_data)
            .join("Ligature")
            .join("data.db");
        if let Ok(sqlite) = SqliteStore::open(&db_path) {
            return Box::new(sqlite);
        }
    }
    Box::new(MemoryStore::new())
}

impl AppController {
    /// Creates an [`AppController`] backed by `store`, loading persisted options and dictionary overrides.
    pub fn new(store: Box<dyn SettingsStore + Send>) -> Self {
        let options = load_options_from_store(store.as_ref());
        let enabled = setting_bool(store.as_ref(), "engine_enabled", true);
        let engine = build_engine(store.as_ref(), &options);
        Self {
            store,
            engine,
            ledger: Ledger::new(),
            options,
            enabled,
            current_app: None,
            pause_reason: None,
            next_seq: 1,
            test_word: String::new(),
        }
    }

    /// Creates an isolated in-memory [`AppController`] for tests and smoke checks.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::new(Box::new(MemoryStore::new()))
    }

    /// Updates the current foreground executable basename and pause reason reported in [`StatusDto`].
    pub fn set_runtime_context(
        &mut self,
        current_app: Option<String>,
        pause_reason: Option<String>,
    ) {
        self.current_app = current_app.and_then(|exe| normalize_exe_name(&exe));
        self.pause_reason = pause_reason;
    }

    /// Returns the live status snapshot (`networkActivity` is always `false`).
    #[must_use]
    pub fn get_status(&self) -> StatusDto {
        let mode = AppModeDto::from(self.effective_mode());
        StatusDto {
            enabled: self.enabled,
            autocorrect_enabled: self.enabled && !self.options.suggest_only_global,
            mode,
            current_app: self.current_app.clone(),
            pause_reason: self.pause_reason.clone(),
            buffered_chars: self.engine.buffered_chars(),
            network_activity: false,
            ledger_enabled: self.ledger.is_enabled(),
            dictionary_words: self.engine.dictionary_word_count(),
        }
    }

    /// Enables or pauses the typing assistant and persists `"engine_enabled"`.
    pub fn set_enabled(&mut self, enabled: bool) -> Result<StatusDto, String> {
        self.store
            .set_setting(
                String::from("engine_enabled"),
                String::from(bool_str(enabled)),
            )
            .map_err(|err| err.to_string())?;
        self.enabled = enabled;
        if !enabled {
            self.engine.on_idle_timeout();
            zeroize_string(&mut self.test_word);
        }
        Ok(self.get_status())
    }

    /// Sets or updates a per-application mode override (`app_rule`).
    pub fn set_mode(&mut self, exe: String, mode: AppModeDto) -> Result<(), String> {
        let norm = normalize_exe_name(&exe)
            .ok_or_else(|| String::from("executable name cannot be empty"))?;
        self.store
            .upsert_app_rule(AppRule {
                exe: norm,
                mode: AppMode::from(mode),
            })
            .map_err(|err| err.to_string())
    }

    /// Removes a per-application mode override by executable name.
    pub fn remove_app_rule(&mut self, exe: &str) -> Result<(), String> {
        let norm = normalize_exe_name(exe)
            .ok_or_else(|| String::from("executable name cannot be empty"))?;
        self.store
            .remove_app_rule(&norm)
            .map_err(|err| err.to_string())
    }

    /// Lists all persisted per-application mode overrides.
    pub fn list_apps(&self) -> Result<Vec<AppRuleDto>, String> {
        let rules = self.store.list_app_rules().map_err(|err| err.to_string())?;
        Ok(rules
            .into_iter()
            .map(|rule| AppRuleDto {
                exe: rule.exe,
                mode: AppModeDto::from(rule.mode),
            })
            .collect())
    }

    /// Adds a word to the personal dictionary and live SymSpell engine.
    pub fn add_word(&mut self, word: String, kind: WordKindDto) -> Result<(), String> {
        let trimmed = word.trim().to_string();
        if trimmed.is_empty() {
            return Err(String::from("word cannot be empty"));
        }
        self.store
            .add_user_word(UserWord {
                word: trimmed.clone(),
                kind: WordKind::from(kind),
            })
            .map_err(|err| err.to_string())?;
        self.engine.add_personal_word(&trimmed);
        Ok(())
    }

    /// Removes a word from the personal dictionary and rebuilds the engine dictionary.
    pub fn remove_word(&mut self, word: &str) -> Result<(), String> {
        let trimmed = word.trim();
        if trimmed.is_empty() {
            return Err(String::from("word cannot be empty"));
        }
        self.store
            .remove_user_word(trimmed)
            .map_err(|err| err.to_string())?;
        self.rebuild_engine();
        Ok(())
    }

    /// Lists all user-added dictionary words.
    pub fn list_words(&self) -> Result<Vec<UserWordDto>, String> {
        let words = self
            .store
            .list_user_words()
            .map_err(|err| err.to_string())?;
        Ok(words
            .into_iter()
            .map(|entry| UserWordDto {
                word: entry.word,
                kind: WordKindDto::from(entry.kind),
            })
            .collect())
    }

    /// Inserts or updates a plain-text snippet trigger.
    pub fn upsert_snippet(&mut self, snippet: SnippetDto) -> Result<(), String> {
        let trigger = snippet.trigger.trim().to_string();
        if trigger.is_empty() {
            return Err(String::from("snippet trigger cannot be empty"));
        }
        self.store
            .upsert_snippet(Snippet {
                trigger: trigger.clone(),
                body: snippet.body.clone(),
                allow_vars: snippet.allow_vars,
            })
            .map_err(|err| err.to_string())?;
        self.engine.upsert_snippet(SnippetDef {
            trigger,
            body: snippet.body,
            allow_vars: snippet.allow_vars,
        });
        Ok(())
    }

    /// Removes a snippet by trigger and refreshes the live engine.
    pub fn remove_snippet(&mut self, trigger: &str) -> Result<(), String> {
        let trimmed = trigger.trim();
        if trimmed.is_empty() {
            return Err(String::from("snippet trigger cannot be empty"));
        }
        self.store
            .remove_snippet(trimmed)
            .map_err(|err| err.to_string())?;
        self.rebuild_engine();
        Ok(())
    }

    /// Lists all configured snippets.
    pub fn list_snippets(&self) -> Result<Vec<SnippetDto>, String> {
        let snippets = self.store.list_snippets().map_err(|err| err.to_string())?;
        Ok(snippets
            .into_iter()
            .map(|snippet| SnippetDto {
                trigger: snippet.trigger,
                body: snippet.body,
                allow_vars: snippet.allow_vars,
            })
            .collect())
    }

    /// Updates the correction strength preset (`gentle | standard | eager`).
    pub fn set_strength(&mut self, strength: StrengthDto) -> Result<(), String> {
        self.store
            .set_setting(
                String::from("strength"),
                String::from(strength.as_setting_str()),
            )
            .map_err(|err| err.to_string())?;
        self.options.strength = strength;
        self.rebuild_engine();
        Ok(())
    }

    /// Persists all engine and UI preferences and reloads the engine configuration.
    pub fn set_engine_options(&mut self, options: EngineOptionsDto) -> Result<(), String> {
        persist_options(self.store.as_mut(), &options).map_err(|err| err.to_string())?;
        self.options = options;
        self.rebuild_engine();
        Ok(())
    }

    /// Returns the active engine and UI options.
    #[must_use]
    pub fn get_options(&self) -> EngineOptionsDto {
        self.options.clone()
    }

    /// Returns all entries currently held in the opt-in RAM-only Ledger (empty when disabled).
    #[must_use]
    pub fn get_ledger(&self) -> Vec<LedgerEntryDto> {
        self.ledger
            .entries()
            .into_iter()
            .map(LedgerEntryDto::from)
            .collect()
    }

    /// Enables or disables the RAM-only Ledger; disabling immediately clears & overwrites entries.
    pub fn set_ledger_enabled(&mut self, enabled: bool) -> bool {
        self.ledger.set_enabled(enabled);
        self.ledger.is_enabled()
    }

    /// Reverts a Ledger fix by adding its `original` word to `never_correct` and removing the entry.
    pub fn undo_ledger_entry(&mut self, id: u64) -> Result<bool, String> {
        let Some(mut entry) = self.ledger.remove(id) else {
            return Ok(false);
        };
        let word = entry.original.trim().to_lowercase();
        let app = if entry.app_id.trim().is_empty() || entry.app_id == "unknown" {
            None
        } else {
            Some(entry.app_id.clone())
        };

        zeroize_string(&mut entry.original);
        zeroize_string(&mut entry.replacement);
        zeroize_string(&mut entry.app_id);
        zeroize_string(&mut entry.timestamp_label);

        if !word.is_empty() {
            self.store
                .add_never_correct(NeverCorrect {
                    word: word.clone(),
                    app: app.clone(),
                })
                .map_err(|err| err.to_string())?;
            self.engine.add_never_correct(app.as_deref(), &word);
        }
        Ok(true)
    }

    /// One-click `Forget everything`: wipes SQLite/store, clears & disables Ledger, and resets defaults.
    pub fn wipe_everything(&mut self) -> Result<(), String> {
        self.store
            .wipe_everything()
            .map_err(|err| err.to_string())?;
        self.ledger.set_enabled(false);
        self.ledger.clear();
        zeroize_string(&mut self.test_word);
        self.options = EngineOptionsDto::default();
        self.enabled = false;
        self.current_app = None;
        self.pause_reason = None;
        self.engine = Engine::new();
        Ok(())
    }

    /// Exports explicit settings, rules, personal words, snippets, and never-correct overrides as JSON.
    ///
    /// Never contains keystrokes, word buffers, window titles, or Ledger entries.
    pub fn export_settings_json(&self) -> Result<String, String> {
        let snapshot = self
            .store
            .export_snapshot()
            .map_err(|err| err.to_string())?;
        let payload = SettingsExportDto {
            options: self.options.clone(),
            app_rules: snapshot
                .app_rules
                .into_iter()
                .map(|r| AppRuleDto {
                    exe: r.exe,
                    mode: AppModeDto::from(r.mode),
                })
                .collect(),
            user_words: snapshot
                .user_words
                .into_iter()
                .map(|w| UserWordDto {
                    word: w.word,
                    kind: WordKindDto::from(w.kind),
                })
                .collect(),
            snippets: snapshot
                .snippets
                .into_iter()
                .map(|s| SnippetDto {
                    trigger: s.trigger,
                    body: s.body,
                    allow_vars: s.allow_vars,
                })
                .collect(),
            never_correct: snapshot
                .never_correct
                .into_iter()
                .map(|n| NeverCorrectDto {
                    word: n.word,
                    app: n.app,
                })
                .collect(),
        };
        serde_json::to_string_pretty(&payload).map_err(|err| err.to_string())
    }

    /// Feeds a single logical key into `Engine` for the Settings/First-run Test field.
    ///
    /// Records word-level decisions into the RAM-only [`Ledger`] when enabled.
    pub fn eval_test_field_event(
        &mut self,
        key: &str,
        mode_override: Option<AppModeDto>,
    ) -> TestFieldResultDto {
        let Some(code) = parse_test_key(key) else {
            return TestFieldResultDto {
                decision: String::from("noOp"),
                delete_n: 0,
                insert_text: String::new(),
                suggestion: None,
                buffered_chars: self.engine.buffered_chars(),
            };
        };

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let event = KeyEvent {
            key: code.clone(),
            modifiers: Modifiers::default(),
            seq,
        };
        let ctx = ContextSnapshot {
            app_id: String::from("ligature-test-field"),
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode: mode_override
                .map(AppMode::from)
                .unwrap_or_else(|| self.effective_mode()),
        };

        let mut boundary_char: Option<char> = None;
        let mut original_for_boundary: Option<String> = None;

        match &code {
            KeyCode::Char(ch) if is_boundary_punct(*ch) => {
                boundary_char = Some(*ch);
                original_for_boundary = Some(std::mem::take(&mut self.test_word));
            }
            KeyCode::Char(ch) => {
                if self.test_word.chars().count() < MAX_BUFFER_CHARS {
                    self.test_word.push(*ch);
                } else {
                    zeroize_string(&mut self.test_word);
                }
            }
            KeyCode::Space => {
                boundary_char = Some(' ');
                original_for_boundary = Some(std::mem::take(&mut self.test_word));
            }
            KeyCode::Enter => {
                boundary_char = Some('\n');
                original_for_boundary = Some(std::mem::take(&mut self.test_word));
            }
            KeyCode::Escape | KeyCode::Tab | KeyCode::Navigation | KeyCode::FocusLost => {
                zeroize_string(&mut self.test_word);
            }
            KeyCode::Backspace => {}
        }

        let decision = self.engine.process_event(&event, &ctx);

        let result = match decision {
            EngineDecision::NoOp => {
                if matches!(code, KeyCode::Backspace) {
                    self.test_word.pop();
                }
                TestFieldResultDto {
                    decision: String::from("noOp"),
                    delete_n: 0,
                    insert_text: String::new(),
                    suggestion: None,
                    buffered_chars: self.engine.buffered_chars(),
                }
            }
            EngineDecision::Suggest(suggestion) => TestFieldResultDto {
                decision: String::from("suggest"),
                delete_n: 0,
                insert_text: String::new(),
                suggestion: Some(suggestion),
                buffered_chars: self.engine.buffered_chars(),
            },
            EngineDecision::Replace(plan) => {
                if matches!(code, KeyCode::Backspace) {
                    zeroize_string(&mut self.test_word);
                    let restored = plan.insert_text.trim_end().to_string();
                    if self.ledger.is_enabled() && !restored.is_empty() {
                        let _ = self.ledger.record(
                            restored.clone(),
                            restored,
                            ctx.app_id.clone(),
                            LedgerKind::Kept,
                            String::from("just now"),
                        );
                    }
                } else if let Some(mut original) = original_for_boundary.take() {
                    if self.ledger.is_enabled() && !original.is_empty() {
                        let replacement = match boundary_char {
                            Some(b) => plan
                                .insert_text
                                .strip_suffix(b)
                                .unwrap_or(&plan.insert_text)
                                .to_string(),
                            None => plan.insert_text.clone(),
                        };
                        let _ = self.ledger.record(
                            std::mem::take(&mut original),
                            replacement,
                            ctx.app_id.clone(),
                            LedgerKind::Fixed,
                            String::from("just now"),
                        );
                    }
                    zeroize_string(&mut original);
                }

                TestFieldResultDto {
                    decision: String::from("replace"),
                    delete_n: plan.delete_n,
                    insert_text: plan.insert_text,
                    suggestion: None,
                    buffered_chars: self.engine.buffered_chars(),
                }
            }
        };

        if let Some(mut leftover) = original_for_boundary {
            zeroize_string(&mut leftover);
        }

        result
    }

    const fn effective_mode(&self) -> AppMode {
        if !self.enabled {
            AppMode::Off
        } else if self.options.suggest_only_global {
            AppMode::SuggestOnly
        } else {
            AppMode::Autocorrect
        }
    }

    fn rebuild_engine(&mut self) {
        self.engine = build_engine(self.store.as_ref(), &self.options);
    }
}

fn parse_test_key(key: &str) -> Option<KeyCode> {
    match key {
        " " | "Space" => Some(KeyCode::Space),
        "\n" | "\r" | "Enter" => Some(KeyCode::Enter),
        "Backspace" => Some(KeyCode::Backspace),
        "\t" | "Tab" => Some(KeyCode::Tab),
        "Escape" | "Esc" => Some(KeyCode::Escape),
        "FocusLost" => Some(KeyCode::FocusLost),
        "Navigation" | "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
        | "PageUp" | "PageDown" => Some(KeyCode::Navigation),
        other => {
            let mut chars = other.chars();
            let first = chars.next()?;
            if chars.next().is_none() {
                Some(KeyCode::Char(first))
            } else {
                None
            }
        }
    }
}

const fn is_boundary_punct(ch: char) -> bool {
    matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | ')')
}

const fn bool_str(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

fn setting_bool(store: &dyn SettingsStore, key: &str, default: bool) -> bool {
    match store.get_setting(key).ok().flatten().as_deref() {
        Some("true" | "1") => true,
        Some("false" | "0") => false,
        _ => default,
    }
}

fn load_options_from_store(store: &dyn SettingsStore) -> EngineOptionsDto {
    let strength_raw = store.get_setting("strength").ok().flatten();
    let theme_raw = store.get_setting("theme").ok().flatten();
    let hotkey = store
        .get_setting("hotkey")
        .ok()
        .flatten()
        .filter(|h| !h.trim().is_empty())
        .unwrap_or_else(|| String::from("Ctrl+Alt+P"));

    EngineOptionsDto {
        strength: StrengthDto::from_setting_str(strength_raw.as_deref()),
        suggest_only_global: setting_bool(store, "suggest_only_global", false),
        enable_en_ng: setting_bool(store, "pack_en_ng", true),
        enable_pcm: setting_bool(store, "pack_pcm", true),
        sentence_capitalisation: setting_bool(store, "sentence_capitalisation", true),
        capslock_fix: setting_bool(store, "capslock_fix", true),
        double_space_period: setting_bool(store, "double_space_period", false),
        diacritics_helper: setting_bool(store, "diacritics_helper", false),
        theme: ThemeModeDto::from_setting_str(theme_raw.as_deref()),
        dyslexia_font: setting_bool(store, "dyslexia_font", false),
        hotkey,
    }
}

fn persist_options(
    store: &mut dyn SettingsStore,
    options: &EngineOptionsDto,
) -> Result<(), ke_store::StoreError> {
    store.set_setting(
        String::from("strength"),
        String::from(options.strength.as_setting_str()),
    )?;
    store.set_setting(
        String::from("suggest_only_global"),
        String::from(bool_str(options.suggest_only_global)),
    )?;
    store.set_setting(
        String::from("pack_en_ng"),
        String::from(bool_str(options.enable_en_ng)),
    )?;
    store.set_setting(
        String::from("pack_pcm"),
        String::from(bool_str(options.enable_pcm)),
    )?;
    store.set_setting(
        String::from("sentence_capitalisation"),
        String::from(bool_str(options.sentence_capitalisation)),
    )?;
    store.set_setting(
        String::from("capslock_fix"),
        String::from(bool_str(options.capslock_fix)),
    )?;
    store.set_setting(
        String::from("double_space_period"),
        String::from(bool_str(options.double_space_period)),
    )?;
    store.set_setting(
        String::from("diacritics_helper"),
        String::from(bool_str(options.diacritics_helper)),
    )?;
    store.set_setting(
        String::from("theme"),
        String::from(options.theme.as_setting_str()),
    )?;
    store.set_setting(
        String::from("dyslexia_font"),
        String::from(bool_str(options.dyslexia_font)),
    )?;
    store.set_setting(String::from("hotkey"), options.hotkey.clone())?;
    Ok(())
}

fn build_engine(store: &dyn SettingsStore, options: &EngineOptionsDto) -> Engine {
    let mut engine = Engine::with_config(options.to_engine_config());
    for entry in store.list_user_words().unwrap_or_default() {
        engine.add_personal_word(&entry.word);
    }
    for snippet in store.list_snippets().unwrap_or_default() {
        engine.upsert_snippet(SnippetDef {
            trigger: snippet.trigger,
            body: snippet.body,
            allow_vars: snippet.allow_vars,
        });
    }
    for rule in store.list_never_correct().unwrap_or_default() {
        engine.add_never_correct(rule.app.as_deref(), &rule.word);
    }
    engine
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_in_test_field(
        ctrl: &mut AppController,
        text: &str,
        mode: Option<AppModeDto>,
    ) -> TestFieldResultDto {
        let mut last = TestFieldResultDto {
            decision: String::from("noOp"),
            delete_n: 0,
            insert_text: String::new(),
            suggestion: None,
            buffered_chars: 0,
        };
        for ch in text.chars() {
            let key = ch.to_string();
            last = ctrl.eval_test_field_event(&key, mode);
        }
        last
    }

    #[test]
    fn dtos_round_trip_camel_case_json() {
        let status = StatusDto {
            enabled: true,
            autocorrect_enabled: true,
            mode: AppModeDto::Autocorrect,
            current_app: Some(String::from("notepad.exe")),
            pause_reason: None,
            buffered_chars: 0,
            network_activity: false,
            ledger_enabled: false,
            dictionary_words: 1200,
        };
        let status_json = match serde_json::to_string(&status) {
            Ok(j) => j,
            Err(err) => panic!("status serialize failed: {err}"),
        };
        assert!(status_json.contains("\"autocorrectEnabled\":true"));
        assert!(status_json.contains("\"mode\":\"autocorrect\""));
        assert!(status_json.contains("\"networkActivity\":false"));
        assert!(status_json.contains("\"ledgerEnabled\":false"));
        let decoded_status: StatusDto = match serde_json::from_str(&status_json) {
            Ok(d) => d,
            Err(err) => panic!("status deserialize failed: {err}"),
        };
        assert_eq!(decoded_status, status);

        let export = SettingsExportDto {
            options: EngineOptionsDto {
                strength: StrengthDto::Eager,
                theme: ThemeModeDto::Dark,
                ..EngineOptionsDto::default()
            },
            app_rules: vec![AppRuleDto {
                exe: String::from("code.exe"),
                mode: AppModeDto::SuggestOnly,
            }],
            user_words: vec![UserWordDto {
                word: String::from("abeg"),
                kind: WordKindDto::LocalPack,
            }],
            snippets: vec![SnippetDto {
                trigger: String::from("omw"),
                body: String::from("On my way!"),
                allow_vars: false,
            }],
            never_correct: vec![NeverCorrectDto {
                word: String::from("wahala"),
                app: None,
            }],
        };
        let export_json = match serde_json::to_string(&export) {
            Ok(j) => j,
            Err(err) => panic!("export serialize failed: {err}"),
        };
        assert!(export_json.contains("\"suggestOnlyGlobal\":false"));
        assert!(export_json.contains("\"suggestOnly\""));
        assert!(export_json.contains("\"localPack\""));
        assert!(export_json.contains("\"allowVars\":false"));
        assert!(export_json.contains("\"appRules\""));
        assert!(export_json.contains("\"neverCorrect\""));
        let decoded_export: SettingsExportDto = match serde_json::from_str(&export_json) {
            Ok(d) => d,
            Err(err) => panic!("export deserialize failed: {err}"),
        };
        assert_eq!(decoded_export, export);
    }

    #[test]
    fn buffer_is_zero_after_word_boundary_and_ledger_is_off_by_default() {
        let mut ctrl = AppController::in_memory();
        let initial = ctrl.get_status();
        assert!(!initial.ledger_enabled);
        assert!(!initial.network_activity);
        assert_eq!(initial.buffered_chars, 0);

        // Type "teh" without boundary: bufferedChars == 3
        let mid = type_in_test_field(&mut ctrl, "teh", Some(AppModeDto::Autocorrect));
        assert_eq!(mid.buffered_chars, 3);
        assert_eq!(ctrl.get_status().buffered_chars, 3);

        // Word boundary clears buffer immediately and keeps Ledger empty while disabled.
        let boundary = ctrl.eval_test_field_event(" ", Some(AppModeDto::Autocorrect));
        assert_eq!(boundary.decision, "replace");
        assert_eq!(boundary.insert_text, "the ");
        assert_eq!(boundary.buffered_chars, 0);
        assert_eq!(ctrl.get_status().buffered_chars, 0);
        assert!(ctrl.get_ledger().is_empty());

        // Enable Ledger -> record fix -> disable Ledger -> cleared immediately.
        assert!(ctrl.set_ledger_enabled(true));
        let fixed = type_in_test_field(&mut ctrl, "dont ", Some(AppModeDto::Autocorrect));
        assert_eq!(fixed.decision, "replace");
        assert_eq!(fixed.insert_text, "don't ");
        let entries = ctrl.get_ledger();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original, "dont");
        assert_eq!(entries[0].replacement, "don't");
        assert_eq!(entries[0].kind, LedgerKindDto::Fixed);

        assert!(!ctrl.set_ledger_enabled(false));
        assert!(ctrl.get_ledger().is_empty());
    }

    #[test]
    fn wipe_everything_and_export_contain_zero_keystrokes() {
        let mut ctrl = AppController::in_memory();
        assert!(ctrl.set_ledger_enabled(true));
        assert!(ctrl
            .set_mode(String::from(r"C:\Apps\Code.exe"), AppModeDto::Off)
            .is_ok());
        assert!(ctrl
            .add_word(String::from("ligature"), WordKindDto::Personal)
            .is_ok());
        assert!(ctrl
            .upsert_snippet(SnippetDto {
                trigger: String::from("omw"),
                body: String::from("On my way!"),
                allow_vars: false,
            })
            .is_ok());
        assert!(ctrl.set_strength(StrengthDto::Eager).is_ok());

        // Trigger a fix recorded in the RAM-only Ledger + undo it into never_correct.
        let _ = type_in_test_field(&mut ctrl, "teh ", Some(AppModeDto::Autocorrect));
        let ledger_entries = ctrl.get_ledger();
        assert_eq!(ledger_entries.len(), 1);
        let id = ledger_entries[0].id;
        assert_eq!(ctrl.undo_ledger_entry(id), Ok(true));
        assert!(ctrl.get_ledger().is_empty());

        // Type another unique key sequence that must NEVER appear in settings export.
        let _ = type_in_test_field(&mut ctrl, "secretkeystroke", Some(AppModeDto::SuggestOnly));
        let exported = match ctrl.export_settings_json() {
            Ok(json) => json,
            Err(err) => panic!("export_settings_json failed: {err}"),
        };
        assert!(!exported.contains("secretkeystroke"));
        assert!(exported.contains("ligature"));
        assert!(exported.contains("code.exe"));
        assert!(exported.contains("omw"));

        assert!(ctrl.wipe_everything().is_ok());
        assert!(!ctrl.get_status().enabled);
        assert!(!ctrl.get_status().ledger_enabled);
        assert_eq!(ctrl.get_status().buffered_chars, 0);
        assert!(ctrl.list_apps().is_ok_and(|v| v.is_empty()));
        assert!(ctrl.list_words().is_ok_and(|v| v.is_empty()));
        assert!(ctrl.list_snippets().is_ok_and(|v| v.is_empty()));
        assert!(ctrl.get_ledger().is_empty());
        assert_eq!(ctrl.get_options(), EngineOptionsDto::default());
    }

    #[test]
    fn removals_and_engine_options_round_trip() {
        let mut ctrl = AppController::in_memory();
        let custom = EngineOptionsDto {
            strength: StrengthDto::Gentle,
            suggest_only_global: true,
            enable_en_ng: false,
            enable_pcm: true,
            sentence_capitalisation: false,
            capslock_fix: false,
            double_space_period: true,
            diacritics_helper: true,
            theme: ThemeModeDto::Dark,
            dyslexia_font: true,
            hotkey: String::from("Ctrl+Shift+L"),
        };
        assert!(ctrl.set_engine_options(custom.clone()).is_ok());
        assert_eq!(ctrl.get_options(), custom);
        assert_eq!(ctrl.get_status().mode, AppModeDto::SuggestOnly);

        assert!(ctrl
            .set_mode(String::from("notepad.exe"), AppModeDto::Autocorrect)
            .is_ok());
        assert!(ctrl.remove_app_rule("notepad.exe").is_ok());
        assert!(ctrl.list_apps().is_ok_and(|v| v.is_empty()));

        assert!(ctrl
            .add_word(String::from("ekabo"), WordKindDto::LocalPack)
            .is_ok());
        assert!(ctrl.remove_word("ekabo").is_ok());
        assert!(ctrl.list_words().is_ok_and(|v| v.is_empty()));

        assert!(ctrl
            .upsert_snippet(SnippetDto {
                trigger: String::from("brb"),
                body: String::from("Be right back"),
                allow_vars: false,
            })
            .is_ok());
        assert!(ctrl.remove_snippet("brb").is_ok());
        assert!(ctrl.list_snippets().is_ok_and(|v| v.is_empty()));
    }
}
