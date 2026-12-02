//! Ligature desktop host entry point (Milestone M4 — Context).
//!
//! Runs the native Win32 tray, `Ctrl+Alt+P` global pause hotkey, count-only
//! observer/injector loop, off-hot-path UIA context policy, offline SymSpell
//! engine, and local SQLite store.

#[cfg(windows)]
mod tray;

use std::collections::HashMap;

use ke_core::{AppMode, Engine};
use ke_input::policy::{resolve_context, ElementKind, PauseReason, RawContextSignals};
use ke_input::queue::HookSharedState;
use ke_input::{InputBackend, MockInputBackend};
use ke_store::{AppRule, MemoryStore, SettingsStore};

fn run_smoke_check() {
    let mut store = MemoryStore::new();
    let _ = store.set_setting(String::from("engine_enabled"), String::from("false"));
    let _ = store.upsert_app_rule(AppRule {
        exe: String::from("windowsterminal.exe"),
        mode: AppMode::Off,
    });

    let rules_map: HashMap<String, AppMode> = store
        .list_app_rules()
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.exe, r.mode))
        .collect();

    let pw = resolve_context(
        &RawContextSignals {
            exe_name: Some(String::from("notepad.exe")),
            is_password: true,
            element_kind: ElementKind::Editable,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        },
        &rules_map,
    );
    assert_eq!(pw.pause_reason, Some(PauseReason::PasswordField));
    assert_eq!(pw.snapshot.mode, AppMode::Off);

    let elev = resolve_context(
        &RawContextSignals {
            exe_name: Some(String::from("notepad.exe")),
            is_elevated: true,
            element_kind: ElementKind::Editable,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        },
        &rules_map,
    );
    assert_eq!(elev.pause_reason, Some(PauseReason::ElevatedWindow));

    let denied = resolve_context(
        &RawContextSignals {
            exe_name: Some(String::from("code.exe")),
            element_kind: ElementKind::Editable,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        },
        &rules_map,
    );
    assert_eq!(denied.pause_reason, Some(PauseReason::DeniedApp));

    let unknown = resolve_context(
        &RawContextSignals {
            exe_name: Some(String::from("notepad.exe")),
            element_kind: ElementKind::Unknown,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        },
        &rules_map,
    );
    assert_eq!(unknown.snapshot.mode, AppMode::SuggestOnly);

    let editable = resolve_context(
        &RawContextSignals {
            exe_name: Some(String::from("notepad.exe")),
            element_kind: ElementKind::Editable,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        },
        &rules_map,
    );
    assert_eq!(editable.snapshot.mode, AppMode::Autocorrect);

    let backend = MockInputBackend::new(editable.snapshot);
    let engine = Engine::new();
    let shared = HookSharedState::new();
    let ctx = backend.context();
    let rules_count = rules_map.len();

    println!(
        "Ligature M4 smoke ok (mode={:?}, unknown_fallback={:?}, buffered_chars={}, dict_words={}, rules={}, {})",
        ctx.mode,
        unknown.snapshot.mode,
        engine.buffered_chars(),
        engine.dictionary_word_count(),
        rules_count,
        shared.snapshot()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--smoke") {
        run_smoke_check();
        return;
    }

    let autocorrect = args.iter().any(|arg| arg == "--autocorrect");
    #[cfg(not(windows))]
    let _ = autocorrect;

    #[cfg(windows)]
    {
        if let Err(err) = tray::run_tray_app(autocorrect) {
            eprintln!("[ligature] tray initialization failed: {err}");
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    {
        eprintln!("Ligature desktop tray requires Windows; pass --smoke for non-Windows check.");
    }
}
