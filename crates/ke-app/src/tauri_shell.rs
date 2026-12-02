//! Tauri 2 desktop host wiring all IPC commands, Settings/Pill windows, and Win32 tray loop.
//!
//! Strictly local-only: zero network plugins (`http`, `shell`, `updater`, `devtools` absent),
//! strict CSP, and zero keystroke persistence.

#[cfg(windows)]
use std::sync::Arc;
use std::sync::Mutex;
#[cfg(windows)]
use std::thread;

use tauri::{Manager, WindowEvent};

use crate::ipc::{
    open_local_store, AppController, AppModeDto, AppRuleDto, EngineOptionsDto, LedgerEntryDto,
    SnippetDto, StatusDto, StrengthDto, UserWordDto, WordKindDto,
};

#[cfg(windows)]
const PILL_LOGICAL_SIZE: (i32, i32) = (260, 52);

fn with_controller<T>(
    state: &tauri::State<'_, Mutex<AppController>>,
    f: impl FnOnce(&mut AppController) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = state
        .lock()
        .map_err(|_| String::from("application controller lock poisoned"))?;
    f(&mut guard)
}

#[tauri::command]
fn get_status(state: tauri::State<'_, Mutex<AppController>>) -> Result<StatusDto, String> {
    with_controller(&state, |ctrl| Ok(ctrl.get_status()))
}

#[tauri::command]
fn set_enabled(
    state: tauri::State<'_, Mutex<AppController>>,
    enabled: bool,
) -> Result<StatusDto, String> {
    with_controller(&state, |ctrl| ctrl.set_enabled(enabled))
}

#[tauri::command]
fn set_mode(
    state: tauri::State<'_, Mutex<AppController>>,
    exe: String,
    mode: AppModeDto,
) -> Result<Vec<AppRuleDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.set_mode(exe, mode)?;
        ctrl.list_apps()
    })
}

#[tauri::command]
fn remove_app_rule(
    state: tauri::State<'_, Mutex<AppController>>,
    exe: String,
) -> Result<Vec<AppRuleDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.remove_app_rule(&exe)?;
        ctrl.list_apps()
    })
}

#[tauri::command]
fn list_apps(state: tauri::State<'_, Mutex<AppController>>) -> Result<Vec<AppRuleDto>, String> {
    with_controller(&state, |ctrl| ctrl.list_apps())
}

#[tauri::command]
fn add_word(
    state: tauri::State<'_, Mutex<AppController>>,
    word: String,
    kind: Option<WordKindDto>,
) -> Result<Vec<UserWordDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.add_word(word, kind.unwrap_or(WordKindDto::Personal))?;
        ctrl.list_words()
    })
}

#[tauri::command]
fn remove_word(
    state: tauri::State<'_, Mutex<AppController>>,
    word: String,
) -> Result<Vec<UserWordDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.remove_word(&word)?;
        ctrl.list_words()
    })
}

#[tauri::command]
fn list_words(state: tauri::State<'_, Mutex<AppController>>) -> Result<Vec<UserWordDto>, String> {
    with_controller(&state, |ctrl| ctrl.list_words())
}

#[tauri::command]
fn upsert_snippet(
    state: tauri::State<'_, Mutex<AppController>>,
    snippet: SnippetDto,
) -> Result<Vec<SnippetDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.upsert_snippet(snippet)?;
        ctrl.list_snippets()
    })
}

#[tauri::command]
fn remove_snippet(
    state: tauri::State<'_, Mutex<AppController>>,
    trigger: String,
) -> Result<Vec<SnippetDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.remove_snippet(&trigger)?;
        ctrl.list_snippets()
    })
}

#[tauri::command]
fn list_snippets(state: tauri::State<'_, Mutex<AppController>>) -> Result<Vec<SnippetDto>, String> {
    with_controller(&state, |ctrl| ctrl.list_snippets())
}

#[tauri::command]
fn get_options(state: tauri::State<'_, Mutex<AppController>>) -> Result<EngineOptionsDto, String> {
    with_controller(&state, |ctrl| Ok(ctrl.get_options()))
}

#[tauri::command]
fn set_strength(
    state: tauri::State<'_, Mutex<AppController>>,
    strength: StrengthDto,
) -> Result<EngineOptionsDto, String> {
    with_controller(&state, |ctrl| {
        ctrl.set_strength(strength)?;
        Ok(ctrl.get_options())
    })
}

#[tauri::command]
fn set_engine_options(
    state: tauri::State<'_, Mutex<AppController>>,
    options: EngineOptionsDto,
) -> Result<EngineOptionsDto, String> {
    with_controller(&state, |ctrl| {
        ctrl.set_engine_options(options)?;
        Ok(ctrl.get_options())
    })
}

#[tauri::command]
fn get_ledger(
    state: tauri::State<'_, Mutex<AppController>>,
) -> Result<Vec<LedgerEntryDto>, String> {
    with_controller(&state, |ctrl| Ok(ctrl.get_ledger()))
}

#[tauri::command]
fn set_ledger_enabled(
    state: tauri::State<'_, Mutex<AppController>>,
    enabled: bool,
) -> Result<Vec<LedgerEntryDto>, String> {
    with_controller(&state, |ctrl| {
        ctrl.set_ledger_enabled(enabled);
        Ok(ctrl.get_ledger())
    })
}

#[tauri::command]
fn undo_ledger_entry(
    state: tauri::State<'_, Mutex<AppController>>,
    id: u64,
) -> Result<Vec<LedgerEntryDto>, String> {
    with_controller(&state, |ctrl| {
        let _ = ctrl.undo_ledger_entry(id)?;
        Ok(ctrl.get_ledger())
    })
}

#[tauri::command]
fn wipe_everything(state: tauri::State<'_, Mutex<AppController>>) -> Result<(), String> {
    with_controller(&state, AppController::wipe_everything)
}

#[tauri::command]
fn export_settings_json(state: tauri::State<'_, Mutex<AppController>>) -> Result<String, String> {
    with_controller(&state, |ctrl| ctrl.export_settings_json())
}

/// Positions the floating Pill overlay near the active Windows caret (or window fallback).
#[cfg(windows)]
pub fn position_pill_near_caret(
    pill: &tauri::WebviewWindow,
    fg_hwnd: isize,
    focus_hwnd: isize,
) -> bool {
    let Some(placement) =
        ke_input::windows::caret::resolve_pill_placement(fg_hwnd, focus_hwnd, PILL_LOGICAL_SIZE)
    else {
        return false;
    };
    pill.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
        placement.x,
        placement.y,
    )))
    .is_ok()
}

/// Non-Windows stub returning `false` so cross-platform workspace checks compile cleanly.
#[cfg(not(windows))]
pub fn position_pill_near_caret(
    _pill: &tauri::WebviewWindow,
    _fg_hwnd: isize,
    _focus_hwnd: isize,
) -> bool {
    false
}

fn show_settings_window(app: &tauri::AppHandle) {
    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.show();
        let _ = settings.unminimize();
        let _ = settings.set_focus();
    }
}

/// Launches the Tauri 2 Settings/Pill desktop shell alongside the Win32 tray and keyboard loop.
pub fn run(initial_autocorrect: bool) -> Result<(), String> {
    let controller = AppController::new(open_local_store());
    #[cfg(not(windows))]
    let _ = initial_autocorrect;

    #[cfg(windows)]
    let tray_thread: Arc<Mutex<Option<thread::JoinHandle<()>>>> = Arc::new(Mutex::new(None));
    #[cfg(windows)]
    let tray_thread_setup = Arc::clone(&tray_thread);

    let app = tauri::Builder::default()
        .manage(Mutex::new(controller))
        .invoke_handler(tauri::generate_handler![
            get_status,
            set_enabled,
            set_mode,
            remove_app_rule,
            list_apps,
            add_word,
            remove_word,
            list_words,
            upsert_snippet,
            remove_snippet,
            list_snippets,
            get_options,
            set_strength,
            set_engine_options,
            get_ledger,
            set_ledger_enabled,
            undo_ledger_entry,
            wipe_everything,
            export_settings_json,
        ])
        .setup(move |app| {
            if let Some(pill) = app.get_webview_window("pill") {
                let _ = pill.set_ignore_cursor_events(true);
            }

            #[cfg(windows)]
            {
                let open_handle = app.handle().clone();
                let quit_handle = app.handle().clone();
                let hooks = crate::tray::TrayHooks {
                    on_open_settings: Some(Arc::new(move || {
                        show_settings_window(&open_handle);
                    })),
                    on_quit: Some(Arc::new(move || {
                        quit_handle.exit(0);
                    })),
                };
                let handle = thread::Builder::new()
                    .name(String::from("ligature-tray"))
                    .spawn(move || {
                        if let Err(err) =
                            crate::tray::run_tray_app_with_hooks(initial_autocorrect, hooks)
                        {
                            eprintln!("[ligature] tray initialization failed: {err}");
                        }
                    })?;
                if let Ok(mut slot) = tray_thread_setup.lock() {
                    *slot = Some(handle);
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "settings" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .map_err(|err| format!("failed to build Tauri application: {err}"))?;

    app.run(move |_app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            #[cfg(windows)]
            {
                crate::tray::request_tray_shutdown();
                if let Ok(mut slot) = tray_thread.lock() {
                    if let Some(handle) = slot.take() {
                        let _ = handle.join();
                    }
                }
            }
        }
    });

    Ok(())
}
