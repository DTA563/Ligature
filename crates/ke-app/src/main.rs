#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ligature desktop host entry point (Milestone M6 — Release & Packaging).
//!
//! Launches the Tauri 2 Settings/Pill desktop shell by default, or runs in
//! `--tray-only` (native Win32 tray + hook loop without WebView2) or `--smoke`
//! (headless verification) mode.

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
    let ctrl = ke_app::ipc::AppController::in_memory();
    assert!(!ctrl.get_status().network_activity);
    let ctx = backend.context();
    let rules_count = rules_map.len();

    println!(
        "Ligature M6 smoke ok (mode={:?}, unknown_fallback={:?}, buffered_chars={}, dict_words={}, rules={}, {})",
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

    let autocorrect_override = if args.iter().any(|arg| arg == "--autocorrect") {
        Some(true)
    } else {
        None
    };
    let tray_only = args.iter().any(|arg| arg == "--tray-only");
    let silent_startup = args
        .iter()
        .any(|arg| arg == "--startup" || arg == "--minimized")
        || ke_app::startup::is_msix_startup_task_activation();

    let _instance_guard =
        match ke_app::startup::acquire_single_instance(!silent_startup && !tray_only) {
            Some(guard) => guard,
            None => return,
        };

    if tray_only {
        #[cfg(windows)]
        {
            if let Err(err) = ke_app::tray::run_tray_app(autocorrect_override) {
                eprintln!("[ligature] tray initialization failed: {err}");
                std::process::exit(1);
            }
            return;
        }
        #[cfg(not(windows))]
        {
            eprintln!("Ligature --tray-only requires Windows; pass --smoke for non-Windows check.");
            return;
        }
    }

    if let Err(err) = ke_app::tauri_shell::run(autocorrect_override, silent_startup) {
        eprintln!("[ligature] desktop shell failed: {err}");
        std::process::exit(1);
    }
}
