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
    open_local_store, AcceptSuggestionResultDto, AppController, AppModeDto, AppRuleDto,
    EngineOptionsDto, LedgerEntryDto, SnippetDto, StatusDto, StrengthDto, TestFieldEvalResultDto,
    TestFieldInputDto, TestFieldSuggestionDto, UserWordDto, WordKindDto,
};
use crate::startup::StartupStateDto;

#[cfg(windows)]
const PILL_LOGICAL_SIZE: (i32, i32) = (480, 84);

#[cfg(windows)]
fn notify_observer_reload_if_windows() {
    crate::tray::notify_observer_reload();
}

#[cfg(not(windows))]
fn notify_observer_reload_if_windows() {}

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
    let status = with_controller(&state, |ctrl| ctrl.set_enabled(enabled))?;
    #[cfg(windows)]
    crate::tray::notify_observer_set_enabled(enabled);
    Ok(status)
}

#[tauri::command]
fn set_mode(
    state: tauri::State<'_, Mutex<AppController>>,
    exe: String,
    mode: AppModeDto,
) -> Result<Vec<AppRuleDto>, String> {
    let apps = with_controller(&state, |ctrl| {
        ctrl.set_mode(exe, mode)?;
        ctrl.list_apps()
    })?;
    notify_observer_reload_if_windows();
    Ok(apps)
}

#[tauri::command]
fn remove_app_rule(
    state: tauri::State<'_, Mutex<AppController>>,
    exe: String,
) -> Result<Vec<AppRuleDto>, String> {
    let apps = with_controller(&state, |ctrl| {
        ctrl.remove_app_rule(&exe)?;
        ctrl.list_apps()
    })?;
    notify_observer_reload_if_windows();
    Ok(apps)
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
    let words = with_controller(&state, |ctrl| {
        ctrl.add_word(word, kind.unwrap_or(WordKindDto::Personal))?;
        ctrl.list_words()
    })?;
    notify_observer_reload_if_windows();
    Ok(words)
}

#[tauri::command]
fn remove_word(
    state: tauri::State<'_, Mutex<AppController>>,
    word: String,
) -> Result<Vec<UserWordDto>, String> {
    let words = with_controller(&state, |ctrl| {
        ctrl.remove_word(&word)?;
        ctrl.list_words()
    })?;
    notify_observer_reload_if_windows();
    Ok(words)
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
    let snippets = with_controller(&state, |ctrl| {
        ctrl.upsert_snippet(snippet)?;
        ctrl.list_snippets()
    })?;
    notify_observer_reload_if_windows();
    Ok(snippets)
}

#[tauri::command]
fn remove_snippet(
    state: tauri::State<'_, Mutex<AppController>>,
    trigger: String,
) -> Result<Vec<SnippetDto>, String> {
    let snippets = with_controller(&state, |ctrl| {
        ctrl.remove_snippet(&trigger)?;
        ctrl.list_snippets()
    })?;
    notify_observer_reload_if_windows();
    Ok(snippets)
}

#[tauri::command]
fn upsert_snippets_batch(
    state: tauri::State<'_, Mutex<AppController>>,
    snippets: Vec<SnippetDto>,
) -> Result<usize, String> {
    let count = with_controller(&state, |ctrl| ctrl.upsert_snippets_batch(snippets))?;
    notify_observer_reload_if_windows();
    Ok(count)
}

#[tauri::command]
fn remove_snippets_batch(
    state: tauri::State<'_, Mutex<AppController>>,
    triggers: Vec<String>,
) -> Result<usize, String> {
    let count = with_controller(&state, |ctrl| ctrl.remove_snippets_batch(triggers))?;
    notify_observer_reload_if_windows();
    Ok(count)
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
    let options = with_controller(&state, |ctrl| {
        ctrl.set_strength(strength)?;
        Ok(ctrl.get_options())
    })?;
    notify_observer_reload_if_windows();
    Ok(options)
}

#[tauri::command]
fn set_engine_options(
    state: tauri::State<'_, Mutex<AppController>>,
    options: EngineOptionsDto,
) -> Result<EngineOptionsDto, String> {
    let updated = with_controller(&state, |ctrl| {
        ctrl.set_engine_options(options)?;
        Ok(ctrl.get_options())
    })?;
    notify_observer_reload_if_windows();
    #[cfg(windows)]
    crate::tray::notify_observer_set_autocorrect(!updated.suggest_only_global);
    Ok(updated)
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
    let ledger = with_controller(&state, |ctrl| {
        let _ = ctrl.undo_ledger_entry(id)?;
        Ok(ctrl.get_ledger())
    })?;
    notify_observer_reload_if_windows();
    Ok(ledger)
}

#[tauri::command]
fn wipe_everything(state: tauri::State<'_, Mutex<AppController>>) -> Result<(), String> {
    with_controller(&state, AppController::wipe_everything)?;
    notify_observer_reload_if_windows();
    #[cfg(windows)]
    crate::tray::notify_observer_set_enabled(false);
    Ok(())
}

#[tauri::command]
fn get_onboarding_completed(state: tauri::State<'_, Mutex<AppController>>) -> Result<bool, String> {
    with_controller(&state, |ctrl| Ok(ctrl.is_onboarding_completed()))
}

#[tauri::command]
fn complete_onboarding(
    state: tauri::State<'_, Mutex<AppController>>,
    completed: Option<bool>,
) -> Result<(), String> {
    with_controller(&state, |ctrl| {
        ctrl.set_onboarding_completed(completed.unwrap_or(true))
    })
}

#[tauri::command]
fn get_launch_at_startup() -> Result<StartupStateDto, String> {
    crate::startup::get_startup_state()
}

#[tauri::command]
fn set_launch_at_startup(enabled: bool) -> Result<StartupStateDto, String> {
    crate::startup::set_startup_enabled(enabled)
}

#[tauri::command]
fn eval_test_field(
    state: tauri::State<'_, Mutex<AppController>>,
    input: TestFieldInputDto,
) -> Result<TestFieldEvalResultDto, String> {
    with_controller(&state, |ctrl| Ok(ctrl.eval_test_field(input)))
}

#[tauri::command]
fn accept_test_field_suggestion(
    state: tauri::State<'_, Mutex<AppController>>,
    text: String,
    suggestion: TestFieldSuggestionDto,
) -> Result<AcceptSuggestionResultDto, String> {
    with_controller(&state, |ctrl| {
        Ok(ctrl.accept_test_field_suggestion(text, suggestion))
    })
}

#[tauri::command]
fn export_settings_json(state: tauri::State<'_, Mutex<AppController>>) -> Result<String, String> {
    with_controller(&state, |ctrl| ctrl.export_settings_json())
}

#[tauri::command]
fn import_settings_json(
    state: tauri::State<'_, Mutex<AppController>>,
    json: String,
) -> Result<(), String> {
    with_controller(&state, |ctrl| ctrl.import_settings_json(&json))?;
    notify_observer_reload_if_windows();
    Ok(())
}

/// Positions the floating Pill overlay near the active Windows caret (or window fallback).
#[cfg(windows)]
pub fn position_pill_near_caret(
    pill: &tauri::WebviewWindow,
    fg_hwnd: isize,
    focus_hwnd: isize,
) -> Option<ke_input::caret::PillPlacement> {
    let placement =
        ke_input::windows::caret::resolve_pill_placement(fg_hwnd, focus_hwnd, PILL_LOGICAL_SIZE)?;
    let _ = pill.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
        placement.x,
        placement.y,
    )));
    Some(placement)
}

/// Non-Windows stub returning `None` so cross-platform workspace checks compile cleanly.
#[cfg(not(windows))]
pub fn position_pill_near_caret(
    _pill: &tauri::WebviewWindow,
    _fg_hwnd: isize,
    _focus_hwnd: isize,
) -> Option<()> {
    None
}

fn show_settings_window(app: &tauri::AppHandle) {
    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.unminimize();
        let _ = settings.show();
        let _ = settings.set_focus();
    }
    notify_settings_webview_status(app);
}

fn notify_settings_webview_status(app: &tauri::AppHandle) {
    if let Some(settings) = app.get_webview_window("settings") {
        if settings.is_visible().unwrap_or(false) {
            let _ = settings.eval("window.dispatchEvent(new CustomEvent('ligature:status'));");
        }
    }
}

/// Launches the Tauri 2 Settings/Pill desktop shell alongside the Win32 tray and keyboard loop.
pub fn run(initial_autocorrect_override: Option<bool>, silent_startup: bool) -> Result<(), String> {
    let controller = AppController::new(open_local_store());
    let should_show_on_launch = !silent_startup;
    #[cfg(not(windows))]
    let _ = initial_autocorrect_override;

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
            upsert_snippets_batch,
            remove_snippets_batch,
            list_snippets,
            get_options,
            set_strength,
            set_engine_options,
            get_ledger,
            set_ledger_enabled,
            undo_ledger_entry,
            wipe_everything,
            export_settings_json,
            import_settings_json,
            get_onboarding_completed,
            complete_onboarding,
            get_launch_at_startup,
            set_launch_at_startup,
            eval_test_field,
            accept_test_field_suggestion,
        ])
        .setup(move |app| {
            if let Some(pill) = app.get_webview_window("pill") {
                let _ = pill.set_focusable(false);
                let _ = pill.set_ignore_cursor_events(true);
            }

            if should_show_on_launch {
                show_settings_window(app.handle());
            }

            #[cfg(windows)]
            {
                let open_handle = app.handle().clone();
                let quit_handle = app.handle().clone();
                let status_handle = app.handle().clone();
                let fix_handle = app.handle().clone();
                let pill_handle = app.handle().clone();

                let hooks = crate::tray::TrayHooks {
                    on_open_settings: Some(Arc::new(move || {
                        show_settings_window(&open_handle);
                    })),
                    on_quit: Some(Arc::new(move || {
                        quit_handle.exit(0);
                    })),
                    on_status_changed: Some(Arc::new(move |ev| {
                        let ctrl_state = status_handle.state::<Mutex<AppController>>();
                        if let Ok(mut ctrl) = ctrl_state.lock() {
                            ctrl.sync_enabled_from_runtime(ev.enabled);
                            ctrl.sync_mode_from_runtime(ev.suggest_only_global);
                            ctrl.set_runtime_context(ev.current_app, ev.pause_reason);
                        }
                        notify_settings_webview_status(&status_handle);
                    })),
                    on_live_fix: Some(Arc::new(move |original, replacement, app_id, kept| {
                        let ctrl_state = fix_handle.state::<Mutex<AppController>>();
                        if let Ok(mut ctrl) = ctrl_state.lock() {
                            ctrl.record_live_fix(original, replacement, app_id, kept);
                        }
                        notify_settings_webview_status(&fix_handle);
                    })),
                    on_pill_update: Some(Arc::new(move |payload| {
                        if let Some(pill) = pill_handle.get_webview_window("pill") {
                            let _ = pill.set_focusable(false);
                            let _ = pill.set_ignore_cursor_events(true);
                            if payload.visible {
                                let placement_str = match position_pill_near_caret(
                                    &pill,
                                    payload.fg_hwnd,
                                    payload.focus_hwnd,
                                ) {
                                    Some(p) if p.placed_above => "above",
                                    _ => "below",
                                };
                                let detail = serde_json::json!({
                                    "visible": true,
                                    "candidate": payload.candidate,
                                    "alternatives": payload.alternatives,
                                    "placement": placement_str,
                                    "suggestMode": payload.suggest_mode,
                                    "kind": payload.kind,
                                });
                                if let Ok(json) = serde_json::to_string(&detail) {
                                    let script = format!(
                                        "window.dispatchEvent(new CustomEvent('ligature:pill', {{ detail: {json} }}));"
                                    );
                                    let _ = pill.eval(&script);
                                }
                                let _ = pill.show();
                            } else {
                                let _ = pill.eval(
                                    "window.dispatchEvent(new CustomEvent('ligature:pill', { detail: { visible: false } }));",
                                );
                                let _ = pill.hide();
                            }
                        }
                    })),
                };
                let handle = thread::Builder::new()
                    .name(String::from("ligature-tray"))
                    .spawn(move || {
                        if let Err(err) = crate::tray::run_tray_app_with_hooks(
                            initial_autocorrect_override,
                            hooks,
                        ) {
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
