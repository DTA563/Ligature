//! Typed Tauri 2 IPC DTOs and host [`AppController`] for Ligature (M5).
//!
//! All DTOs serialize to `camelCase` JSON for 1:1 parity with the React UI.
//! Raw keystrokes are never persisted or exposed over IPC; only explicit
//! configuration, dictionary/snippet rules, aggregate counts, and opt-in
//! RAM-only Ledger summaries cross this boundary.

use std::collections::VecDeque;
use std::path::PathBuf;

use ke_core::{
    AppMode, ContextSnapshot, Engine, EngineConfig, EngineDecision, KeyCode, KeyEvent, Modifiers,
    SnippetDef, Strength, SuggestionKind, MAX_BUFFER_CHARS,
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
    pub fixes_applied: u64,
    pub chars_saved: u64,
    pub recent_apps: Vec<String>,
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

const fn default_true() -> bool {
    true
}

/// Complete engine and UI options payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineOptionsDto {
    pub strength: StrengthDto,
    pub suggest_only_global: bool,
    #[serde(default = "default_true")]
    pub enable_en_gb: bool,
    pub enable_en_ng: bool,
    pub enable_pcm: bool,
    pub sentence_capitalisation: bool,
    pub capslock_fix: bool,
    pub double_space_period: bool,
    #[serde(default)]
    pub smart_punctuation: bool,
    pub diacritics_helper: bool,
    #[serde(default = "default_true")]
    pub word_suggestions: bool,
    #[serde(default = "default_true")]
    pub double_word_fix: bool,
    #[serde(default = "default_true")]
    pub typographic_symbols: bool,
    pub theme: ThemeModeDto,
    pub dyslexia_font: bool,
    pub hotkey: String,
}

impl Default for EngineOptionsDto {
    fn default() -> Self {
        Self {
            strength: StrengthDto::Standard,
            suggest_only_global: false,
            enable_en_gb: true,
            enable_en_ng: true,
            enable_pcm: true,
            sentence_capitalisation: true,
            capslock_fix: true,
            double_space_period: false,
            smart_punctuation: false,
            diacritics_helper: true,
            word_suggestions: true,
            double_word_fix: true,
            typographic_symbols: true,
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
            enable_en_gb: self.enable_en_gb,
            enable_en_ng: self.enable_en_ng,
            enable_pcm: self.enable_pcm,
            sentence_capitalisation: self.sentence_capitalisation,
            capslock_fix: self.capslock_fix,
            double_space_period: self.double_space_period,
            smart_punctuation: self.smart_punctuation,
            diacritics_helper: self.diacritics_helper,
            word_suggestions: self.word_suggestions,
            double_word_fix: self.double_word_fix,
            typographic_symbols: self.typographic_symbols,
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

/// Metadata tracking the most recent Test field auto-fix for Backspace undo learning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedFixDto {
    pub original: String,
    pub replacement: String,
    pub app_id: String,
    pub start_offset: usize,
    pub end_offset: usize,
}

/// Interactive suggestion payload shown inside the in-app Pill preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestFieldSuggestionDto {
    pub original: String,
    pub candidate: String,
    pub start_offset: usize,
    pub end_offset: usize,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub append_space: Option<bool>,
    #[serde(default)]
    pub alternatives: Option<Vec<String>>,
}

/// Diff-based Test field evaluation request matching `ui/src/ipc/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestFieldInputDto {
    pub previous_text: String,
    pub next_text: String,
    pub key_pressed: Option<String>,
    pub suggest_only_override: Option<bool>,
    pub last_applied_fix: Option<AppliedFixDto>,
}

/// Diff-based Test field evaluation result matching `ui/src/ipc/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestFieldEvalResultDto {
    pub text: String,
    pub buffered_chars: usize,
    pub applied_fix: Option<AppliedFixDto>,
    pub suggestion: Option<TestFieldSuggestionDto>,
    pub undo_notice: Option<String>,
    pub undone_word: Option<String>,
}

/// Result returned when accepting a Test field Pill suggestion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptSuggestionResultDto {
    pub text: String,
    pub ledger_updated: bool,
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
    fixes_applied: u64,
    chars_saved: u64,
    recent_apps: VecDeque<String>,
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
            fixes_applied: 0,
            chars_saved: 0,
            recent_apps: VecDeque::with_capacity(8),
            next_seq: 1,
            test_word: String::with_capacity(MAX_BUFFER_CHARS * 4),
        }
    }

    /// Creates an isolated in-memory [`AppController`] for tests and smoke checks.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::new(Box::new(MemoryStore::new()))
    }

    /// Returns `true` when first-run onboarding has been completed and persisted.
    #[must_use]
    pub fn is_onboarding_completed(&self) -> bool {
        setting_bool(self.store.as_ref(), "onboarding_completed", false)
    }

    /// Persists whether first-run onboarding has been completed.
    pub fn set_onboarding_completed(&mut self, completed: bool) -> Result<(), String> {
        self.store
            .set_setting(
                String::from("onboarding_completed"),
                String::from(bool_str(completed)),
            )
            .map_err(|err| err.to_string())
    }

    /// Synchronizes global enabled state triggered from tray menu or global hotkey.
    pub fn sync_enabled_from_runtime(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.engine.on_idle_timeout();
            zeroize_string(&mut self.test_word);
        }
    }

    /// Synchronizes suggest-only mode toggled from tray menu without touching Settings edits.
    pub fn sync_mode_from_runtime(&mut self, suggest_only_global: bool) {
        if self.options.suggest_only_global != suggest_only_global {
            self.options.suggest_only_global = suggest_only_global;
        }
    }

    /// Records a live external-app fix or undo into the opt-in RAM-only [`Ledger`].
    pub fn record_live_fix(
        &mut self,
        original: String,
        replacement: String,
        app_id: String,
        kept: bool,
    ) {
        if !kept {
            self.fixes_applied = self.fixes_applied.saturating_add(1);
            let orig_chars = original.chars().count() as u64;
            let repl_chars = replacement.chars().count() as u64;
            let saved = if replacement.starts_with(&original) {
                repl_chars.saturating_sub(orig_chars)
            } else {
                orig_chars
            };
            self.chars_saved = self.chars_saved.saturating_add(saved);
        }
        if self.ledger.is_enabled() && !original.is_empty() {
            let kind = if kept {
                LedgerKind::Kept
            } else {
                LedgerKind::Fixed
            };
            let _ = self.ledger.record(
                original,
                replacement,
                app_id,
                kind,
                String::from("just now"),
            );
        }
    }

    /// Updates the current foreground executable basename and pause reason reported in [`StatusDto`].
    pub fn set_runtime_context(
        &mut self,
        current_app: Option<String>,
        pause_reason: Option<String>,
    ) {
        let normalized = current_app.and_then(|exe| normalize_exe_name(&exe));
        if let Some(ref exe) = normalized {
            if !matches!(exe.as_str(), "ke-app.exe" | "ligature.exe") {
                self.recent_apps.retain(|existing| existing != exe);
                self.recent_apps.push_front(exe.clone());
                self.recent_apps.truncate(8);
            }
        }
        self.current_app = normalized;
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
            fixes_applied: self.fixes_applied,
            chars_saved: self.chars_saved,
            recent_apps: self.recent_apps.iter().cloned().collect(),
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

    /// Inserts or updates a capped batch of snippets (max 500 entries) in a single call.
    pub fn upsert_snippets_batch(&mut self, snippets: Vec<SnippetDto>) -> Result<usize, String> {
        const MAX_BATCH: usize = 500;
        if snippets.len() > MAX_BATCH {
            return Err(format!("snippet batch exceeds max limit of {MAX_BATCH}"));
        }
        let mut count = 0_usize;
        for snippet in snippets {
            let trigger = snippet.trigger.trim().to_string();
            if trigger.is_empty() || snippet.body.trim().is_empty() {
                continue;
            }
            let body: String = snippet
                .body
                .chars()
                .take(ke_core::rules::MAX_SNIPPET_CHARS)
                .collect();
            self.store
                .upsert_snippet(Snippet {
                    trigger: trigger.clone(),
                    body: body.clone(),
                    allow_vars: snippet.allow_vars,
                })
                .map_err(|err| err.to_string())?;
            self.engine.upsert_snippet(SnippetDef {
                trigger,
                body,
                allow_vars: snippet.allow_vars,
            });
            count += 1;
        }
        Ok(count)
    }

    /// Removes a capped batch of snippets by trigger (max 500 entries) and rebuilds once.
    pub fn remove_snippets_batch(&mut self, triggers: Vec<String>) -> Result<usize, String> {
        const MAX_BATCH: usize = 500;
        if triggers.len() > MAX_BATCH {
            return Err(format!("snippet batch exceeds max limit of {MAX_BATCH}"));
        }
        let mut count = 0_usize;
        for raw in triggers {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            self.store
                .remove_snippet(trimmed)
                .map_err(|err| err.to_string())?;
            count += 1;
        }
        if count > 0 {
            self.rebuild_engine();
        }
        Ok(count)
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
        self.fixes_applied = 0;
        self.chars_saved = 0;
        self.recent_apps.clear();
        self.engine = Engine::new();
        Ok(())
    }

    /// Imports settings from JSON produced by [`Self::export_settings_json`].
    ///
    /// Rejects payloads larger than 256 KiB and caps rules/words/snippets/never-correct
    /// lists at 500 entries each. Snippet bodies are truncated to 1024 characters.
    pub fn import_settings_json(&mut self, json: &str) -> Result<(), String> {
        const MAX_IMPORT_BYTES: usize = 256 * 1024;
        const MAX_LIST_ENTRIES: usize = 500;
        if json.len() > MAX_IMPORT_BYTES {
            return Err(String::from("settings file exceeds 256 KiB limit"));
        }
        let parsed: SettingsExportDto =
            serde_json::from_str(json).map_err(|err| format!("invalid settings JSON: {err}"))?;

        persist_options(self.store.as_mut(), &parsed.options).map_err(|err| err.to_string())?;
        self.options = parsed.options;

        for rule in parsed.app_rules.into_iter().take(MAX_LIST_ENTRIES) {
            if let Some(exe) = normalize_exe_name(&rule.exe) {
                self.store
                    .upsert_app_rule(AppRule {
                        exe,
                        mode: AppMode::from(rule.mode),
                    })
                    .map_err(|err| err.to_string())?;
            }
        }
        for entry in parsed.user_words.into_iter().take(MAX_LIST_ENTRIES) {
            let word = entry.word.trim().to_string();
            if !word.is_empty() {
                self.store
                    .add_user_word(UserWord {
                        word,
                        kind: WordKind::from(entry.kind),
                    })
                    .map_err(|err| err.to_string())?;
            }
        }
        for snippet in parsed.snippets.into_iter().take(MAX_LIST_ENTRIES) {
            let trigger = snippet.trigger.trim().to_string();
            if !trigger.is_empty() {
                let body: String = snippet
                    .body
                    .chars()
                    .take(ke_core::rules::MAX_SNIPPET_CHARS)
                    .collect();
                self.store
                    .upsert_snippet(Snippet {
                        trigger,
                        body,
                        allow_vars: snippet.allow_vars,
                    })
                    .map_err(|err| err.to_string())?;
            }
        }
        for rule in parsed.never_correct.into_iter().take(MAX_LIST_ENTRIES) {
            let word = rule.word.trim().to_lowercase();
            if !word.is_empty() {
                let app = rule.app.and_then(|a| normalize_exe_name(&a));
                self.store
                    .add_never_correct(NeverCorrect { word, app })
                    .map_err(|err| err.to_string())?;
            }
        }

        self.rebuild_engine();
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
            KeyCode::Escape
            | KeyCode::Tab
            | KeyCode::Navigation
            | KeyCode::PickSuggestion(_)
            | KeyCode::FocusLost => {
                zeroize_string(&mut self.test_word);
            }
            KeyCode::Backspace => {}
        }

        let (date, time) = local_date_time_strings();
        self.engine.set_clock_context(date, time);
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

    /// Evaluates full-text Test field edits using the live pure-Rust `Engine` (zero disk writes).
    pub fn eval_test_field(&mut self, input: TestFieldInputDto) -> TestFieldEvalResultDto {
        const TEST_APP_ID: &str = "ligature-sandbox";

        // 1. Handle immediate Backspace undo right after an applied fix.
        if let Some(fix) = input.last_applied_fix.as_ref() {
            let prev_chars = input.previous_text.chars().count();
            let next_chars = input.next_text.chars().count();
            let looks_like_backspace = input.key_pressed.as_deref() == Some("Backspace")
                || (next_chars.saturating_add(1) == prev_chars
                    && input.previous_text.starts_with(&input.next_text));

            if looks_like_backspace {
                if let (Some(start_b), Some(end_b)) = (
                    utf16_offset_to_byte_index(&input.previous_text, fix.start_offset),
                    utf16_offset_to_byte_index(&input.previous_text, fix.end_offset),
                ) {
                    if start_b <= end_b && end_b <= input.previous_text.len() {
                        let restored = format!(
                            "{}{}{}",
                            &input.previous_text[..start_b],
                            fix.original,
                            &input.previous_text[end_b..]
                        );
                        self.engine
                            .add_never_correct(Some(TEST_APP_ID), &fix.original);
                        if self.ledger.is_enabled() {
                            let _ = self.ledger.record(
                                fix.original.clone(),
                                fix.replacement.clone(),
                                String::from(TEST_APP_ID),
                                LedgerKind::Kept,
                                String::from("just now"),
                            );
                        }
                        self.reset_test_engine_buffer();
                        return TestFieldEvalResultDto {
                            text: restored,
                            buffered_chars: 0,
                            applied_fix: None,
                            suggestion: None,
                            undo_notice: Some(format!(
                                "Got it — I'll leave '{}' alone",
                                fix.original
                            )),
                            undone_word: Some(fix.original.clone()),
                        };
                    }
                }
            }
        }

        if !self.enabled {
            self.reset_test_engine_buffer();
            return TestFieldEvalResultDto {
                text: input.next_text,
                buffered_chars: 0,
                applied_fix: None,
                suggestion: None,
                undo_notice: None,
                undone_word: None,
            };
        }

        let suggest_mode = input
            .suggest_only_override
            .unwrap_or(self.options.suggest_only_global);

        let ctx = ContextSnapshot {
            app_id: String::from(TEST_APP_ID),
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode: if suggest_mode {
                AppMode::SuggestOnly
            } else {
                AppMode::Autocorrect
            },
        };

        let (cur_date, cur_time) = local_date_time_strings();
        self.engine.set_clock_context(cur_date, cur_time);

        // 2. Check trailing active word (user still typing mid-word).
        if let Some(word) = extract_trailing_word(&input.next_text) {
            let prefix = &input.next_text[..input.next_text.len() - word.len()];
            self.feed_word_into_test_engine(prefix, word, &ctx);
            let live_sugg = self.engine.live_suggestion(&ctx).map(|offer| {
                let start_u16 = utf16_len(prefix);
                let word_u16 = utf16_len(word);
                TestFieldSuggestionDto {
                    original: word.to_string(),
                    candidate: offer.candidate,
                    start_offset: start_u16,
                    end_offset: start_u16 + word_u16,
                    kind: Some(String::from(match offer.kind {
                        SuggestionKind::Correction => "correction",
                        SuggestionKind::Completion => "completion",
                        SuggestionKind::NextWord => "nextWord",
                    })),
                    append_space: Some(offer.append_space),
                    alternatives: if offer.alternatives.is_empty() {
                        None
                    } else {
                        Some(offer.alternatives)
                    },
                }
            });
            return TestFieldEvalResultDto {
                text: input.next_text,
                buffered_chars: self.engine.buffered_chars(),
                applied_fix: None,
                suggestion: live_sugg,
                undo_notice: None,
                undone_word: None,
            };
        }

        // 3. Double-space period shortcut (`letter  ` -> `letter. `).
        if self.options.double_space_period
            && !suggest_mode
            && input.next_text.len() == input.previous_text.len() + 1
            && input.next_text.ends_with("  ")
            && input.previous_text.ends_with(' ')
        {
            let before_spaces = &input.next_text[..input.next_text.len() - 2];
            if before_spaces
                .chars()
                .next_back()
                .is_some_and(char::is_alphabetic)
            {
                self.reset_test_engine_buffer();
                return TestFieldEvalResultDto {
                    text: format!("{before_spaces}. "),
                    buffered_chars: 0,
                    applied_fix: None,
                    suggestion: None,
                    undo_notice: None,
                    undone_word: None,
                };
            }
        }

        // 3.2. Ellipsis (`...` -> `…`) under typographic symbols.
        if self.options.typographic_symbols
            && !suggest_mode
            && input.next_text.len() == input.previous_text.len() + 1
            && input.next_text.ends_with("...")
        {
            let before_dots = &input.next_text[..input.next_text.len() - 3];
            let start_u16 = utf16_len(before_dots);
            self.reset_test_engine_buffer();
            return TestFieldEvalResultDto {
                text: format!("{before_dots}…"),
                buffered_chars: 0,
                applied_fix: Some(AppliedFixDto {
                    original: String::from("..."),
                    replacement: String::from("…"),
                    app_id: String::from(TEST_APP_ID),
                    start_offset: start_u16,
                    end_offset: start_u16 + 1,
                }),
                suggestion: None,
                undo_notice: None,
                undone_word: None,
            };
        }

        // 3.5. Opt-in smart punctuation spacing (`word ,` -> `word,`).
        if self.options.smart_punctuation
            && !suggest_mode
            && input.next_text.len() == input.previous_text.len() + 1
        {
            if let Some(punct) = input.next_text.chars().next_back() {
                if matches!(punct, ',' | '.' | '?' | '!') && input.next_text.len() >= 2 {
                    let before_punct = &input.next_text[..input.next_text.len() - punct.len_utf8()];
                    if let Some(before_space) = before_punct.strip_suffix(' ') {
                        if before_space
                            .chars()
                            .next_back()
                            .is_some_and(char::is_alphanumeric)
                        {
                            let start_u16 = utf16_len(before_space);
                            let punct_str = punct.to_string();
                            self.reset_test_engine_buffer();
                            return TestFieldEvalResultDto {
                                text: format!("{before_space}{punct_str}"),
                                buffered_chars: 0,
                                applied_fix: Some(AppliedFixDto {
                                    original: format!(" {punct_str}"),
                                    replacement: punct_str,
                                    app_id: String::from(TEST_APP_ID),
                                    start_offset: start_u16,
                                    end_offset: start_u16 + 1,
                                }),
                                suggestion: None,
                                undo_notice: None,
                                undone_word: None,
                            };
                        }
                    }
                }
            }
        }

        // 4. Word boundary reached -> evaluate trailing `<prefix><word><boundary>` via real `Engine`.
        self.reset_test_engine_buffer();
        let Some((prefix, word, boundary_ch, trailing_rest)) =
            extract_trailing_boundary_token(&input.next_text)
        else {
            return TestFieldEvalResultDto {
                text: input.next_text,
                buffered_chars: 0,
                applied_fix: None,
                suggestion: None,
                undo_notice: None,
                undone_word: None,
            };
        };

        // Ignore purely structural deletions/navigation that ended with an existing boundary.
        let prev_chars = input.previous_text.chars().count();
        let next_chars = input.next_text.chars().count();
        if next_chars <= prev_chars {
            return TestFieldEvalResultDto {
                text: input.next_text,
                buffered_chars: 0,
                applied_fix: None,
                suggestion: None,
                undo_notice: None,
                undone_word: None,
            };
        }

        self.feed_word_into_test_engine(prefix, word, &ctx);
        let boundary_key = match boundary_ch {
            ' ' => KeyCode::Space,
            '\n' => KeyCode::Enter,
            ch => KeyCode::Char(ch),
        };
        let decision = self.send_test_key(boundary_key, &ctx);
        let start_u16 = utf16_len(prefix);
        let word_u16 = utf16_len(word);
        let original_owned = word.to_string();

        match decision {
            EngineDecision::Suggest(candidate) => {
                let alts = self.engine.last_suggest_alternatives().to_vec();
                TestFieldEvalResultDto {
                    text: input.next_text,
                    buffered_chars: 0,
                    applied_fix: None,
                    suggestion: Some(TestFieldSuggestionDto {
                        original: original_owned,
                        candidate,
                        start_offset: start_u16,
                        end_offset: start_u16 + word_u16,
                        kind: Some(String::from("correction")),
                        append_space: Some(false),
                        alternatives: if alts.is_empty() { None } else { Some(alts) },
                    }),
                    undo_notice: None,
                    undone_word: None,
                }
            }
            EngineDecision::Replace(plan) => {
                let (replacement, kept_boundary) =
                    if let Some(stripped) = plan.insert_text.strip_suffix(boundary_ch) {
                        (stripped.to_string(), true)
                    } else {
                        (plan.insert_text.clone(), false)
                    };
                let extra = plan.delete_n.saturating_sub(word.chars().count() + 1);
                let effective_prefix = if extra > 0 {
                    let keep_chars = prefix.chars().count().saturating_sub(extra);
                    let cut_byte = prefix
                        .char_indices()
                        .nth(keep_chars)
                        .map_or(prefix.len(), |(idx, _)| idx);
                    &prefix[..cut_byte]
                } else {
                    prefix
                };
                let eff_start_u16 = utf16_len(effective_prefix);
                let updated_text = if kept_boundary {
                    format!("{effective_prefix}{replacement}{boundary_ch}{trailing_rest}")
                } else {
                    format!("{effective_prefix}{replacement}{trailing_rest}")
                };
                let replacement_u16 = utf16_len(&replacement);

                if self.ledger.is_enabled() {
                    let _ = self.ledger.record(
                        word.to_string(),
                        replacement.clone(),
                        String::from(TEST_APP_ID),
                        LedgerKind::Fixed,
                        String::from("just now"),
                    );
                }

                TestFieldEvalResultDto {
                    text: updated_text,
                    buffered_chars: 0,
                    applied_fix: Some(AppliedFixDto {
                        original: word.to_string(),
                        replacement,
                        app_id: String::from(TEST_APP_ID),
                        start_offset: eff_start_u16,
                        end_offset: eff_start_u16 + replacement_u16,
                    }),
                    suggestion: None,
                    undo_notice: None,
                    undone_word: None,
                }
            }
            EngineDecision::NoOp => {
                let next_sugg = if boundary_ch == ' ' {
                    self.engine.live_suggestion(&ctx).map(|offer| {
                        let cursor_u16 = utf16_len(&input.next_text);
                        TestFieldSuggestionDto {
                            original: String::new(),
                            candidate: offer.candidate,
                            start_offset: cursor_u16,
                            end_offset: cursor_u16,
                            kind: Some(String::from(match offer.kind {
                                SuggestionKind::Correction => "correction",
                                SuggestionKind::Completion => "completion",
                                SuggestionKind::NextWord => "nextWord",
                            })),
                            append_space: Some(offer.append_space),
                            alternatives: if offer.alternatives.is_empty() {
                                None
                            } else {
                                Some(offer.alternatives)
                            },
                        }
                    })
                } else {
                    None
                };
                TestFieldEvalResultDto {
                    text: input.next_text,
                    buffered_chars: 0,
                    applied_fix: None,
                    suggestion: next_sugg,
                    undo_notice: None,
                    undone_word: None,
                }
            }
        }
    }

    /// Accepts a Test field Pill suggestion using UTF-16 code unit offsets and records to RAM-only Ledger.
    pub fn accept_test_field_suggestion(
        &mut self,
        text: String,
        suggestion: TestFieldSuggestionDto,
    ) -> AcceptSuggestionResultDto {
        let next_text = match (
            utf16_offset_to_byte_index(&text, suggestion.start_offset),
            utf16_offset_to_byte_index(&text, suggestion.end_offset),
        ) {
            (Some(start_b), Some(end_b)) if start_b <= end_b && end_b <= text.len() => {
                let after = &text[end_b..];
                let needs_space = suggestion.append_space.unwrap_or(false)
                    && !after.starts_with(char::is_whitespace);
                if needs_space {
                    format!("{}{} {}", &text[..start_b], suggestion.candidate, after)
                } else {
                    format!("{}{}{}", &text[..start_b], suggestion.candidate, after)
                }
            }
            _ => text,
        };

        let ledger_enabled = self.ledger.is_enabled();
        if ledger_enabled && !suggestion.original.is_empty() {
            let _ = self.ledger.record(
                suggestion.original,
                suggestion.candidate,
                String::from("ligature-sandbox"),
                LedgerKind::Fixed,
                String::from("just now"),
            );
        }

        AcceptSuggestionResultDto {
            text: next_text,
            ledger_updated: ledger_enabled,
        }
    }

    fn reset_test_engine_buffer(&mut self) {
        let ctx = ContextSnapshot::default();
        let _ = self.send_test_key(KeyCode::FocusLost, &ctx);
        zeroize_string(&mut self.test_word);
    }

    fn send_test_key(&mut self, key: KeyCode, ctx: &ContextSnapshot) -> EngineDecision {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.engine.process_event(
            &KeyEvent {
                key,
                modifiers: Modifiers::default(),
                seq,
            },
            ctx,
        )
    }

    fn feed_word_into_test_engine(&mut self, prefix: &str, word: &str, ctx: &ContextSnapshot) {
        self.reset_test_engine_buffer();
        let trimmed_prefix = prefix.trim_end();
        let at_sentence_start = trimmed_prefix.is_empty()
            || trimmed_prefix.ends_with('.')
            || trimmed_prefix.ends_with('!')
            || trimmed_prefix.ends_with('?')
            || prefix.ends_with('\n');
        if at_sentence_start && self.options.sentence_capitalisation {
            let _ = self.send_test_key(KeyCode::Char('.'), ctx);
            let _ = self.send_test_key(KeyCode::Space, ctx);
        } else if prefix.ends_with(' ') {
            if let Some(prev_word) = trimmed_prefix
                .split_whitespace()
                .next_back()
                .filter(|w| !w.is_empty() && w.chars().all(char::is_alphabetic))
            {
                for ch in prev_word.chars() {
                    let _ = self.send_test_key(KeyCode::Char(ch), ctx);
                }
                let _ = self.send_test_key(KeyCode::Space, ctx);
            }
        }
        for ch in word.chars() {
            let _ = self.send_test_key(KeyCode::Char(ch), ctx);
        }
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
        enable_en_gb: setting_bool(store, "pack_en_gb", true),
        enable_en_ng: setting_bool(store, "pack_en_ng", true),
        enable_pcm: setting_bool(store, "pack_pcm", true),
        sentence_capitalisation: setting_bool(store, "sentence_capitalisation", true),
        capslock_fix: setting_bool(store, "capslock_fix", true),
        double_space_period: setting_bool(store, "double_space_period", false),
        smart_punctuation: setting_bool(store, "smart_punctuation", false),
        diacritics_helper: setting_bool(store, "diacritics_helper", true),
        word_suggestions: setting_bool(store, "word_suggestions", true),
        double_word_fix: setting_bool(store, "double_word_fix", true),
        typographic_symbols: setting_bool(store, "typographic_symbols", true),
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
        String::from("pack_en_gb"),
        String::from(bool_str(options.enable_en_gb)),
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
        String::from("smart_punctuation"),
        String::from(bool_str(options.smart_punctuation)),
    )?;
    store.set_setting(
        String::from("diacritics_helper"),
        String::from(bool_str(options.diacritics_helper)),
    )?;
    store.set_setting(
        String::from("word_suggestions"),
        String::from(bool_str(options.word_suggestions)),
    )?;
    store.set_setting(
        String::from("double_word_fix"),
        String::from(bool_str(options.double_word_fix)),
    )?;
    store.set_setting(
        String::from("typographic_symbols"),
        String::from(bool_str(options.typographic_symbols)),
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

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn utf16_offset_to_byte_index(s: &str, utf16_offset: usize) -> Option<usize> {
    if utf16_offset == 0 {
        return Some(0);
    }
    let mut acc = 0_usize;
    for (byte_idx, ch) in s.char_indices() {
        if acc == utf16_offset {
            return Some(byte_idx);
        }
        acc = acc.saturating_add(ch.len_utf16());
    }
    if acc == utf16_offset {
        Some(s.len())
    } else {
        None
    }
}

fn extract_trailing_word(text: &str) -> Option<&str> {
    if text.is_empty() {
        return None;
    }
    let mut start = text.len();
    for (idx, ch) in text.char_indices().rev() {
        if ch.is_whitespace()
            || matches!(
                ch,
                '.' | ',' | '!' | '?' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\''
            )
        {
            break;
        }
        start = idx;
    }
    if start < text.len() {
        Some(&text[start..])
    } else {
        None
    }
}

fn extract_trailing_boundary_token(text: &str) -> Option<(&str, &str, char, &str)> {
    // Strip any trailing whitespace/punctuation sequence except the first boundary delimiter after the word.
    let mut boundary_start = text.len();
    for (idx, ch) in text.char_indices().rev() {
        if ch.is_whitespace() || is_boundary_punct(ch) {
            boundary_start = idx;
        } else {
            break;
        }
    }
    if boundary_start == text.len() || boundary_start == 0 {
        return None;
    }

    let word_and_prefix = &text[..boundary_start];
    let boundaries = &text[boundary_start..];
    let mut boundary_chars = boundaries.char_indices();
    let (_, boundary_ch) = boundary_chars.next()?;
    let rest_start = boundary_chars
        .next()
        .map(|(i, _)| i)
        .unwrap_or(boundaries.len());
    let trailing_rest = &boundaries[rest_start..];

    let mut word_start = word_and_prefix.len();
    for (idx, ch) in word_and_prefix.char_indices().rev() {
        if ch.is_whitespace() {
            break;
        }
        word_start = idx;
    }
    if word_start >= word_and_prefix.len() {
        return None;
    }

    let prefix = &word_and_prefix[..word_start];
    let word = &word_and_prefix[word_start..];
    Some((prefix, word, boundary_ch, trailing_rest))
}

/// Returns the current local `(YYYY-MM-DD, HH:MM)` clock strings for snippet expansion.
#[cfg(windows)]
pub(crate) fn local_date_time_strings() -> (String, String) {
    // SAFETY: `GetLocalTime` writes the current local system time into a valid local `SYSTEMTIME`.
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay),
        format!("{:02}:{:02}", st.wHour, st.wMinute),
    )
}

/// Non-Windows fallback returning UTC `(YYYY-MM-DD, HH:MM)` via civil-from-days arithmetic.
#[cfg(not(windows))]
pub(crate) fn local_date_time_strings() -> (String, String) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0_i64, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;

    // Howard Hinnant civil-from-days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (
        format!("{year:04}-{m:02}-{d:02}"),
        format!("{hour:02}:{minute:02}"),
    )
}

fn build_engine(store: &dyn SettingsStore, options: &EngineOptionsDto) -> Engine {
    let mut engine = Engine::with_config(options.to_engine_config());
    let (date, time) = local_date_time_strings();
    engine.set_clock_context(date, time);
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
            fixes_applied: 5,
            chars_saved: 12,
            recent_apps: vec![String::from("notepad.exe")],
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
            enable_en_gb: false,
            enable_en_ng: false,
            enable_pcm: true,
            sentence_capitalisation: false,
            capslock_fix: false,
            double_space_period: true,
            smart_punctuation: true,
            diacritics_helper: true,
            word_suggestions: false,
            double_word_fix: false,
            typographic_symbols: false,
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

    #[test]
    fn diff_test_field_fixes_suggests_and_undoes_without_writing_store() {
        let mut ctrl = AppController::in_memory();
        assert!(!ctrl.is_onboarding_completed());
        assert!(ctrl.set_onboarding_completed(true).is_ok());
        assert!(ctrl.is_onboarding_completed());
        assert!(ctrl.set_ledger_enabled(true));

        let typing = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("te"),
            next_text: String::from("teh"),
            key_pressed: None,
            suggest_only_override: Some(false),
            last_applied_fix: None,
        });
        assert_eq!(typing.buffered_chars, 3);

        let fixed = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("ok teh"),
            next_text: String::from("ok teh "),
            key_pressed: None,
            suggest_only_override: Some(false),
            last_applied_fix: None,
        });
        assert_eq!(fixed.text, "ok the ");
        assert_eq!(fixed.buffered_chars, 0);
        let applied = match fixed.applied_fix.clone() {
            Some(v) => v,
            None => panic!("expected applied_fix"),
        };
        assert_eq!(applied.original, "teh");
        assert_eq!(applied.replacement, "the");

        let undone = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("ok the "),
            next_text: String::from("ok the"),
            key_pressed: Some(String::from("Backspace")),
            suggest_only_override: Some(false),
            last_applied_fix: Some(applied),
        });
        assert_eq!(undone.text, "ok teh ");
        assert!(undone.undo_notice.is_some());

        // Diacritic boundary replacement (`o.` -> `ọ`, consumes dot).
        let diacritic = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("ok o"),
            next_text: String::from("ok o."),
            key_pressed: None,
            suggest_only_override: Some(false),
            last_applied_fix: None,
        });
        assert_eq!(diacritic.text, "ok ọ");

        // SuggestOnly + accept UTF-16 offset round trip.
        let suggest = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("ok dont"),
            next_text: String::from("ok dont "),
            key_pressed: None,
            suggest_only_override: Some(true),
            last_applied_fix: None,
        });
        let sugg = match suggest.suggestion {
            Some(v) => v,
            None => panic!("expected Pill suggestion"),
        };
        assert_eq!(sugg.candidate, "don't");
        let accepted = ctrl.accept_test_field_suggestion(suggest.text, sugg);
        assert_eq!(accepted.text, "ok don't ");
        assert!(accepted.ledger_updated);
    }

    #[test]
    fn import_settings_json_round_trips_after_wipe() {
        let mut ctrl = AppController::in_memory();
        assert!(ctrl
            .set_mode(String::from("obsidian.exe"), AppModeDto::Autocorrect)
            .is_ok());
        assert!(ctrl
            .add_word(String::from("Ligature"), WordKindDto::Personal)
            .is_ok());
        assert!(ctrl
            .upsert_snippet(SnippetDto {
                trigger: String::from("/ty"),
                body: String::from("Thank you!"),
                allow_vars: false,
            })
            .is_ok());
        assert!(ctrl.set_strength(StrengthDto::Eager).is_ok());

        let exported = match ctrl.export_settings_json() {
            Ok(j) => j,
            Err(err) => panic!("export failed: {err}"),
        };

        assert!(ctrl.wipe_everything().is_ok());
        assert!(ctrl.list_apps().is_ok_and(|v| v.is_empty()));
        assert!(ctrl.list_words().is_ok_and(|v| v.is_empty()));
        assert!(ctrl.list_snippets().is_ok_and(|v| v.is_empty()));

        assert!(ctrl.import_settings_json(&exported).is_ok());
        assert_eq!(ctrl.get_options().strength, StrengthDto::Eager);
        assert_eq!(ctrl.list_apps().map(|v| v.len()), Ok(1));
        assert_eq!(ctrl.list_words().map(|v| v.len()), Ok(1));
        assert_eq!(ctrl.list_snippets().map(|v| v.len()), Ok(1));
    }

    #[test]
    fn batch_snippets_and_real_local_clock_work() {
        let (date, time) = local_date_time_strings();
        assert_eq!(date.len(), 10, "expected YYYY-MM-DD, got {date}");
        assert!(
            !date.starts_with("1970"),
            "clock should not be epoch: {date}"
        );
        assert_eq!(time.len(), 5, "expected HH:MM, got {time}");
        let year = &date[..4];

        let mut ctrl = AppController::in_memory();
        let added = ctrl.upsert_snippets_batch(vec![
            SnippetDto {
                trigger: String::from("abt"),
                body: String::from("about"),
                allow_vars: false,
            },
            SnippetDto {
                trigger: String::from("/stamp"),
                body: String::from("{isodate} {day} {year}"),
                allow_vars: true,
            },
        ]);
        assert_eq!(added, Ok(2));
        assert_eq!(ctrl.list_snippets().map(|v| v.len()), Ok(2));

        let eval = ctrl.eval_test_field(TestFieldInputDto {
            previous_text: String::from("/stamp"),
            next_text: String::from("/stamp "),
            key_pressed: Some(String::from(" ")),
            suggest_only_override: Some(false),
            last_applied_fix: None,
        });
        assert!(
            eval.text.contains(&date),
            "expected {date} in {}",
            eval.text
        );
        assert!(eval.text.contains(year), "expected {year} in {}", eval.text);
        assert!(
            eval.text.contains("Sunday")
                || eval.text.contains("Monday")
                || eval.text.contains("Tuesday")
                || eval.text.contains("Wednesday")
                || eval.text.contains("Thursday")
                || eval.text.contains("Friday")
                || eval.text.contains("Saturday"),
            "expected weekday name in {}",
            eval.text
        );

        let removed = ctrl.remove_snippets_batch(vec![String::from("abt"), String::from("/stamp")]);
        assert_eq!(removed, Ok(2));
        assert!(ctrl.list_snippets().is_ok_and(|v| v.is_empty()));
    }
}
