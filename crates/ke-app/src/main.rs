//! Ligature desktop host entry point (M0 skeleton).
//!
//! M1/M5 wire Tauri 2 tray, Settings WebView2 window, and non-focusable Pill
//! overlay on top of these crates while keeping zero network activity in v1.

use ke_core::{AppMode, ContextSnapshot, Engine};
use ke_input::{InputBackend, MockInputBackend};
use ke_store::{AppRule, MemoryStore, SettingsStore};

fn main() {
    let mut store = MemoryStore::new();
    store.set_setting(String::from("engine_enabled"), String::from("false"));
    store.upsert_app_rule(AppRule {
        exe: String::from("windowsterminal.exe"),
        mode: AppMode::Off,
    });

    let backend = MockInputBackend::new(ContextSnapshot::default());
    let engine = Engine::new();
    let ctx = backend.context();

    println!(
        "Ligature M0 host initialized (mode={:?}, buffered_chars={}, rules={})",
        ctx.mode,
        engine.buffered_chars(),
        store.list_app_rules().len()
    );
}
