//! Ligature desktop host entry point (Milestone M3 — Brain).
//!
//! Runs the native Win32 tray, `Ctrl+Alt+P` global pause hotkey, count-only
//! observer/injector loop, offline SymSpell engine, and local SQLite store.

#[cfg(windows)]
mod tray;

use ke_core::{AppMode, ContextSnapshot, Engine};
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

    let backend = MockInputBackend::new(ContextSnapshot::default());
    let engine = Engine::new();
    let shared = HookSharedState::new();
    let ctx = backend.context();
    let rules_count = store.list_app_rules().map(|r| r.len()).unwrap_or(0);

    println!(
        "Ligature M3 smoke ok (mode={:?}, buffered_chars={}, dict_words={}, rules={}, {})",
        ctx.mode,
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
