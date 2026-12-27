//! Native Win32 tray icon, `Ctrl+Alt+P` global pause hotkey, and M4 context-aware loop.
//!
//! Logs and displays **only** aggregate counts, executable basenames, and pause
//! reasons—never keystrokes, characters, words, or window titles.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ke_core::{
    AppMode, EditPlan, Engine, EngineConfig, EngineDecision, KeyCode, SnippetDef, Strength,
    SuggestionKind, SuggestionOffer, MAX_BUFFER_CHARS,
};
use ke_input::policy::PauseReason;
use ke_input::queue::{HookSharedState, MetricsSnapshot};
use ke_input::windows::watchdog::WatchdogHealth;
use ke_input::windows::WindowsInputBackend;
use ke_input::InputBackend;
use ke_store::{AppRule, SettingsStore};

use crate::ipc::open_local_store;
use crate::ledger::zeroize_string;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, GetSystemMetrics, KillTimer, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, TrackPopupMenu,
    TranslateMessage, HICON, HMENU, IDI_APPLICATION, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, MSG,
    SM_CXSMICON, SM_CYSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_SYNC_TRAY: u32 = WM_APP + 2;
const WM_SHUTDOWN_TRAY: u32 = WM_APP + 3;
const WM_WAKE_SETTINGS: u32 = WM_APP + 4;
const TRAY_ICON_ID: u32 = 1;
const HOTKEY_PAUSE_ID: i32 = 1;
const TIMER_TOOLTIP_ID: usize = 1;
const TRAY_ICON_ICO: &[u8] = include_bytes!("../icons/icon.ico");

const MENU_TOGGLE_PAUSE: usize = 1001;
const MENU_QUIT: usize = 1002;
const MENU_TOGGLE_AUTOCORRECT: usize = 1003;
const MENU_APP_SET_OFF: usize = 1004;
const MENU_APP_SET_AUTOCORRECT: usize = 1005;
const MENU_APP_SET_SUGGEST: usize = 1006;
const MENU_OPEN_SETTINGS: usize = 1007;

/// Runtime status delta emitted from the tray/observer thread to the Tauri host controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncEvent {
    pub enabled: bool,
    pub autocorrect_enabled: bool,
    pub suggest_only_global: bool,
    pub current_app: Option<String>,
    pub pause_reason: Option<String>,
}

/// Live suggestion pill update emitted from the observer thread to the floating Pill window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PillEventPayload {
    pub visible: bool,
    pub candidate: String,
    pub alternatives: Vec<String>,
    pub fg_hwnd: isize,
    pub focus_hwnd: isize,
    pub suggest_mode: bool,
    pub kind: String,
}

/// Callback type notified when a live external-app fix or undo occurs.
pub type LiveFixCallback = Arc<dyn Fn(String, String, String, bool) + Send + Sync>;

/// Optional host callbacks invoked by the Win32 tray and observer threads.
#[derive(Default, Clone)]
pub struct TrayHooks {
    pub on_open_settings: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_quit: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_status_changed: Option<Arc<dyn Fn(RuntimeSyncEvent) + Send + Sync>>,
    pub on_live_fix: Option<LiveFixCallback>,
    pub on_pill_update: Option<Arc<dyn Fn(PillEventPayload) + Send + Sync>>,
}

const STATE_ACTIVE_OBSERVE: u8 = 0;
const STATE_ACTIVE_AUTOCORRECT: u8 = 1;
const STATE_PAUSED: u8 = 2;
const STATE_FAIL_OPEN: u8 = 3;

#[derive(Debug, Clone)]
struct TrayContextInfo {
    last_external_exe: Option<String>,
    last_external_mode: AppMode,
    pause_reason: Option<PauseReason>,
}

impl Default for TrayContextInfo {
    fn default() -> Self {
        Self {
            last_external_exe: None,
            last_external_mode: AppMode::SuggestOnly,
            pause_reason: None,
        }
    }
}

static TRAY_STATE: AtomicU8 = AtomicU8::new(STATE_PAUSED);
static AUTOCORRECT_ENABLED: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
static TRAY_ADDED: AtomicBool = AtomicBool::new(false);
static TRAY_HICON: AtomicUsize = AtomicUsize::new(0);
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
static TRAY_SHUTDOWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static SHARED_METRICS: std::sync::OnceLock<Arc<HookSharedState>> = std::sync::OnceLock::new();
static CMD_TX: std::sync::OnceLock<Mutex<Option<mpsc::Sender<ObserverCommand>>>> =
    std::sync::OnceLock::new();
static TRAY_CTX: std::sync::OnceLock<Mutex<TrayContextInfo>> = std::sync::OnceLock::new();
static TRAY_HOOKS: std::sync::OnceLock<Mutex<Option<TrayHooks>>> = std::sync::OnceLock::new();

#[derive(Debug, Clone)]
enum ObserverCommand {
    TogglePause,
    ToggleAutocorrect,
    SetEnabled(bool),
    SetAutocorrect(bool),
    ReloadFromStore,
    SetAppRule { exe: String, mode: AppMode },
    Quit,
}

struct TrayIconGuard {
    hwnd: HWND,
    hotkey_registered: bool,
    owned_icon: Option<HICON>,
}

impl Drop for TrayIconGuard {
    fn drop(&mut self) {
        if self.hotkey_registered {
            // SAFETY: `self.hwnd` is valid while `TrayIconGuard` is alive.
            let _ = unsafe { UnregisterHotKey(self.hwnd, HOTKEY_PAUSE_ID) };
        }
        if TRAY_ADDED.swap(false, Ordering::AcqRel) {
            let nid = NOTIFYICONDATAW {
                cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
                hWnd: self.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            // SAFETY: `nid` identifies the tray icon previously added with `NIM_ADD`.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
        }
        TRAY_HICON.store(0, Ordering::Release);
        if let Some(icon) = self.owned_icon.take() {
            if !icon.is_invalid() {
                // SAFETY: `icon` was created via `CreateIconFromResourceEx` and is destroyed once.
                let _ = unsafe { DestroyIcon(icon) };
            }
        }
    }
}

fn select_ico_entry(ico_bytes: &[u8], target_size: u16) -> Option<&[u8]> {
    let header = ico_bytes.get(0..6)?;
    let reserved = u16::from_le_bytes([*header.first()?, *header.get(1)?]);
    let ico_type = u16::from_le_bytes([*header.get(2)?, *header.get(3)?]);
    let count = usize::from(u16::from_le_bytes([*header.get(4)?, *header.get(5)?]));
    if reserved != 0 || ico_type != 1 || count == 0 {
        return None;
    }

    let mut best_ge: Option<(u16, u16, &[u8])> = None;
    let mut best_lt: Option<(u16, u16, &[u8])> = None;

    for i in 0..count {
        let entry_start = 6_usize.checked_add(i.checked_mul(16)?)?;
        let entry_end = entry_start.checked_add(16)?;
        let entry = ico_bytes.get(entry_start..entry_end)?;

        let raw_w = *entry.first()?;
        let raw_h = *entry.get(1)?;
        let width = if raw_w == 0 { 256 } else { u16::from(raw_w) };
        let height = if raw_h == 0 { 256 } else { u16::from(raw_h) };
        let dim = width.max(height);
        let bpp = u16::from_le_bytes([*entry.get(6)?, *entry.get(7)?]);
        let size = u32::from_le_bytes([
            *entry.get(8)?,
            *entry.get(9)?,
            *entry.get(10)?,
            *entry.get(11)?,
        ]) as usize;
        let offset = u32::from_le_bytes([
            *entry.get(12)?,
            *entry.get(13)?,
            *entry.get(14)?,
            *entry.get(15)?,
        ]) as usize;
        let img_end = offset.checked_add(size)?;
        let slice = ico_bytes.get(offset..img_end)?;

        if dim >= target_size {
            let replace = match best_ge {
                None => true,
                Some((best_dim, best_bpp, _)) => {
                    dim < best_dim || (dim == best_dim && bpp > best_bpp)
                }
            };
            if replace {
                best_ge = Some((dim, bpp, slice));
            }
        } else {
            let replace = match best_lt {
                None => true,
                Some((best_dim, best_bpp, _)) => {
                    dim > best_dim || (dim == best_dim && bpp > best_bpp)
                }
            };
            if replace {
                best_lt = Some((dim, bpp, slice));
            }
        }
    }

    best_ge.or(best_lt).map(|(_, _, slice)| slice)
}

fn load_tray_icon(hinstance: HINSTANCE) -> (HICON, bool) {
    // SAFETY: Queries standard small-icon pixel dimensions for the notification area.
    let cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    // SAFETY: Queries standard small-icon pixel dimensions for the notification area.
    let cy = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
    let target = u16::try_from(cx.max(cy)).unwrap_or(32);

    if let Some(bytes) = select_ico_entry(TRAY_ICON_ICO, target) {
        // SAFETY: `bytes` is a bounded PNG/BMP slice from the embedded Concept A `.ico`.
        if let Ok(icon) =
            unsafe { CreateIconFromResourceEx(bytes, true, 0x0003_0000, cx, cy, LR_DEFAULTCOLOR) }
        {
            if !icon.is_invalid() {
                return (icon, true);
            }
        }
    }

    // SAFETY: Fallback to the icon resource embedded into the executable by `tauri-build`.
    if let Ok(icon) = unsafe { LoadIconW(hinstance, IDI_APPLICATION) } {
        if !icon.is_invalid() {
            return (icon, false);
        }
    }

    // SAFETY: Final fallback to the stock Windows application icon.
    let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    (icon, false)
}

fn add_tray_icon(hwnd: HWND, hicon: HICON, tooltip: &str) -> bool {
    let nid = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: hicon,
        szTip: encode_tooltip(tooltip),
        ..Default::default()
    };

    // SAFETY: Registers the tray icon for `hwnd`.
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
    TRAY_ADDED.store(added, Ordering::Release);
    added
}

fn encode_tooltip(text: &str) -> [u16; 128] {
    let mut buf = [0_u16; 128];
    for (dst, unit) in buf.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = unit;
    }
    buf
}

fn to_wide_null(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn current_tray_context() -> TrayContextInfo {
    TRAY_CTX
        .get()
        .and_then(|lock| lock.lock().ok().map(|guard| guard.clone()))
        .unwrap_or_default()
}

fn build_tooltip_text(
    state: u8,
    pause_reason: Option<PauseReason>,
    snap: MetricsSnapshot,
) -> String {
    match state {
        STATE_FAIL_OPEN => String::from("Ligature — Paused (Fail-Open)"),
        STATE_PAUSED => String::from("Ligature — Paused (Ctrl+Alt+P)"),
        STATE_ACTIVE_AUTOCORRECT | STATE_ACTIVE_OBSERVE => {
            if let Some(reason) = pause_reason {
                return format!("Ligature — Paused ({})", reason.label());
            }
            if state == STATE_ACTIVE_AUTOCORRECT {
                format!("Ligature — Autocorrect ({} fixes)", snap.fixes_applied)
            } else {
                format!("Ligature — Observe ({} keys)", snap.observed)
            }
        }
        _ => String::from("Ligature — Paused (Ctrl+Alt+P)"),
    }
}

fn update_tray_tooltip(hwnd: HWND) {
    let state = TRAY_STATE.load(Ordering::Acquire);
    let snap = SHARED_METRICS
        .get()
        .map(|s| s.snapshot())
        .unwrap_or_default();
    let ctx_info = current_tray_context();

    let nid = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_TIP,
        szTip: encode_tooltip(&build_tooltip_text(state, ctx_info.pause_reason, snap)),
        ..Default::default()
    };

    // SAFETY: `nid` points to a valid stack-allocated `NOTIFYICONDATAW`.
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
}

fn has_open_settings_hook() -> bool {
    TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .is_some_and(|guard| guard.as_ref().is_some_and(|h| h.on_open_settings.is_some()))
}

fn invoke_open_settings_hook() {
    let cb = TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|h| h.on_open_settings.clone()));
    if let Some(cb) = cb {
        cb();
    }
}

fn invoke_quit_hook() {
    let cb = TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|h| h.on_quit.clone()));
    if let Some(cb) = cb {
        cb();
    }
}

fn invoke_status_hook(event: RuntimeSyncEvent) {
    let cb = TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|h| h.on_status_changed.clone()));
    if let Some(cb) = cb {
        cb(event);
    }
}

fn invoke_live_fix_hook(original: String, replacement: String, app_id: String, kept: bool) {
    let cb = TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|h| h.on_live_fix.clone()));
    if let Some(cb) = cb {
        cb(original, replacement, app_id, kept);
    }
}

fn invoke_pill_hook(payload: PillEventPayload) {
    let cb = TRAY_HOOKS
        .get()
        .and_then(|lock| lock.lock().ok())
        .and_then(|guard| guard.as_ref().and_then(|h| h.on_pill_update.clone()));
    if let Some(cb) = cb {
        cb(payload);
    }
}

/// Signals the running observer loop to reload options, dictionary, snippets, and app rules from disk.
pub fn notify_observer_reload() {
    send_command(ObserverCommand::ReloadFromStore);
}

/// Synchronizes global pause/enable state from Settings to the running observer loop.
pub fn notify_observer_set_enabled(enabled: bool) {
    send_command(ObserverCommand::SetEnabled(enabled));
}

/// Synchronizes autocorrect vs suggest-only mode from Settings to the running observer loop.
pub fn notify_observer_set_autocorrect(autocorrect: bool) {
    send_command(ObserverCommand::SetAutocorrect(autocorrect));
}

/// Signals an already-running Ligature instance to show and focus its Settings window.
pub fn wake_existing_settings_window() {
    // SAFETY: Searches for our own tray message window class created in this user session.
    let Ok(hwnd) = (unsafe { FindWindowW(w!("LigatureTrayWindowClass"), PCWSTR::null()) }) else {
        return;
    };
    if !hwnd.0.is_null() {
        // SAFETY: Posts custom wake notification asynchronously to the running instance's tray HWND.
        let _ = unsafe { PostMessageW(hwnd, WM_WAKE_SETTINGS, WPARAM(0), LPARAM(0)) };
    }
}

/// Signals an active Win32 tray loop (e.g. during Tauri shell shutdown) to exit cleanly.
pub fn request_tray_shutdown() {
    TRAY_SHUTDOWN_REQUESTED.store(true, Ordering::Release);
    let hwnd_raw = TRAY_HWND.load(Ordering::Acquire);
    if hwnd_raw != 0 {
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        // SAFETY: `WM_SHUTDOWN_TRAY` is posted asynchronously to our owned tray HWND.
        let _ = unsafe { PostMessageW(hwnd, WM_SHUTDOWN_TRAY, WPARAM(0), LPARAM(0)) };
    }
}

fn show_context_menu(hwnd: HWND) {
    // SAFETY: Creating and populating a temporary popup menu on the UI thread.
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };

        if has_open_settings_hook() {
            let _ = AppendMenuW(hmenu, MF_STRING, MENU_OPEN_SETTINGS, w!("Open Settings"));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        }

        let is_active = matches!(
            TRAY_STATE.load(Ordering::Acquire),
            STATE_ACTIVE_OBSERVE | STATE_ACTIVE_AUTOCORRECT
        );
        let toggle_label = if is_active {
            w!("Pause Ligature\tCtrl+Alt+P")
        } else {
            w!("Resume Ligature\tCtrl+Alt+P")
        };

        let autocorrect_label = if AUTOCORRECT_ENABLED.load(Ordering::Acquire) {
            w!("Disable Autocorrect (Observe Only)")
        } else {
            w!("Enable Autocorrect")
        };

        let _ = AppendMenuW(hmenu, MF_STRING, MENU_TOGGLE_PAUSE, toggle_label);
        let _ = AppendMenuW(hmenu, MF_STRING, MENU_TOGGLE_AUTOCORRECT, autocorrect_label);

        let ctx_info = current_tray_context();
        if let Some(exe) = ctx_info.last_external_exe.as_deref() {
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            if ctx_info.last_external_mode != AppMode::Off {
                let off_w = to_wide_null(&format!("Turn off for {exe}"));
                let _ = AppendMenuW(hmenu, MF_STRING, MENU_APP_SET_OFF, PCWSTR(off_w.as_ptr()));
            }
            if ctx_info.last_external_mode != AppMode::SuggestOnly {
                let suggest_w = to_wide_null(&format!("Suggest-only for {exe}"));
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    MENU_APP_SET_SUGGEST,
                    PCWSTR(suggest_w.as_ptr()),
                );
            }
            if ctx_info.last_external_mode != AppMode::Autocorrect {
                let auto_w = to_wide_null(&format!("Enable Autocorrect for {exe}"));
                let _ = AppendMenuW(
                    hmenu,
                    MF_STRING,
                    MENU_APP_SET_AUTOCORRECT,
                    PCWSTR(auto_w.as_ptr()),
                );
            }
        }

        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(hmenu, MF_STRING, MENU_QUIT, w!("Quit"));

        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
        }
        let _ = DestroyMenu(hmenu);
    }
}

fn send_command(cmd: ObserverCommand) {
    if let Some(lock) = CMD_TX.get() {
        if let Ok(guard) = lock.lock() {
            if let Some(tx) = guard.as_ref() {
                let _ = tx.send(cmd);
            }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if i32::try_from(w_param.0).unwrap_or(-1) == HOTKEY_PAUSE_ID {
                send_command(ObserverCommand::TogglePause);
            }
            LRESULT(0)
        }
        WM_TRAY_CALLBACK => {
            let event = u32::try_from(l_param.0 & 0xFFFF).unwrap_or(0);
            if event == WM_RBUTTONUP {
                show_context_menu(hwnd);
            } else if event == WM_LBUTTONUP {
                if has_open_settings_hook() {
                    invoke_open_settings_hook();
                }
            } else if event == WM_LBUTTONDBLCLK {
                if has_open_settings_hook() {
                    invoke_open_settings_hook();
                } else {
                    send_command(ObserverCommand::TogglePause);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd_id = w_param.0 & 0xFFFF;
            if cmd_id == MENU_OPEN_SETTINGS {
                invoke_open_settings_hook();
            } else if cmd_id == MENU_TOGGLE_PAUSE {
                send_command(ObserverCommand::TogglePause);
            } else if cmd_id == MENU_TOGGLE_AUTOCORRECT {
                send_command(ObserverCommand::ToggleAutocorrect);
            } else if matches!(
                cmd_id,
                MENU_APP_SET_OFF | MENU_APP_SET_SUGGEST | MENU_APP_SET_AUTOCORRECT
            ) {
                if let Some(exe) = current_tray_context().last_external_exe {
                    let mode = match cmd_id {
                        MENU_APP_SET_OFF => AppMode::Off,
                        MENU_APP_SET_SUGGEST => AppMode::SuggestOnly,
                        _ => AppMode::Autocorrect,
                    };
                    send_command(ObserverCommand::SetAppRule { exe, mode });
                }
            } else if cmd_id == MENU_QUIT {
                send_command(ObserverCommand::Quit);
                // SAFETY: `hwnd` is our owned message window.
                let _ = unsafe { DestroyWindow(hwnd) };
                invoke_quit_hook();
            }
            LRESULT(0)
        }
        WM_WAKE_SETTINGS => {
            invoke_open_settings_hook();
            LRESULT(0)
        }
        WM_SHUTDOWN_TRAY => {
            send_command(ObserverCommand::Quit);
            // SAFETY: `hwnd` is our owned message window.
            let _ = unsafe { DestroyWindow(hwnd) };
            LRESULT(0)
        }
        WM_TIMER | WM_SYNC_TRAY => {
            update_tray_tooltip(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            TRAY_HWND.store(0, Ordering::Release);
            // SAFETY: Cleaning up timer and exiting UI message loop cleanly.
            unsafe {
                let _ = KillTimer(hwnd, TIMER_TOOLTIP_ID);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => {
            let tc = TASKBAR_CREATED_MSG.load(Ordering::Acquire);
            if tc != 0 && msg == tc {
                let icon_raw = TRAY_HICON.load(Ordering::Acquire);
                if icon_raw != 0 {
                    let hicon = HICON(icon_raw as *mut core::ffi::c_void);
                    let state = TRAY_STATE.load(Ordering::Acquire);
                    let snap = SHARED_METRICS
                        .get()
                        .map(|s| s.snapshot())
                        .unwrap_or_default();
                    let ctx_info = current_tray_context();
                    let tip = build_tooltip_text(state, ctx_info.pause_reason, snap);
                    let _ = add_tray_icon(hwnd, hicon, &tip);
                }
                return LRESULT(0);
            }
            // SAFETY: Standard Win32 default window procedure forwarding.
            unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
        }
    }
}

fn active_state(autocorrect: bool) -> u8 {
    if autocorrect {
        STATE_ACTIVE_AUTOCORRECT
    } else {
        STATE_ACTIVE_OBSERVE
    }
}

fn state_label(state: u8) -> &'static str {
    match state {
        STATE_ACTIVE_AUTOCORRECT => "autocorrect",
        STATE_ACTIVE_OBSERVE => "observe",
        STATE_FAIL_OPEN => "fail_open",
        _ => "paused",
    }
}

fn print_metrics(state: u8, snap: MetricsSnapshot) {
    println!("[ligature] state={} {snap}", state_label(state));
}

fn setting_bool(store: &dyn SettingsStore, key: &str, default: bool) -> bool {
    match store.get_setting(key).ok().flatten().as_deref() {
        Some("true" | "1") => true,
        Some("false" | "0") => false,
        _ => default,
    }
}

fn build_engine_from_store(store: &dyn SettingsStore) -> Engine {
    let strength = match store.get_setting("strength").ok().flatten().as_deref() {
        Some("gentle") => Strength::Gentle,
        Some("eager") => Strength::Eager,
        _ => Strength::Standard,
    };

    let config = EngineConfig {
        strength,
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
    };

    let mut engine = Engine::with_config(config);
    let (date, time) = crate::ipc::local_date_time_strings();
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

fn load_app_rules_map(store: &dyn SettingsStore) -> HashMap<String, AppMode> {
    store
        .list_app_rules()
        .unwrap_or_default()
        .into_iter()
        .map(|rule| (rule.exe, rule.mode))
        .collect()
}

fn is_self_executable(exe: &str) -> bool {
    matches!(exe, "ke-app.exe" | "ligature.exe")
}

/// Runs the Windows tray + `Ctrl+Alt+P` hotkey + context-aware engine loop without WebView2.
pub fn run_tray_app(initial_autocorrect_override: Option<bool>) -> Result<(), String> {
    run_tray_app_with_hooks(initial_autocorrect_override, TrayHooks::default())
}

/// Runs the Windows tray + `Ctrl+Alt+P` hotkey + context-aware engine loop with optional host callbacks.
pub fn run_tray_app_with_hooks(
    initial_autocorrect_override: Option<bool>,
    hooks: TrayHooks,
) -> Result<(), String> {
    TRAY_SHUTDOWN_REQUESTED.store(false, Ordering::Release);
    let hooks_lock = TRAY_HOOKS.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = hooks_lock.lock() {
        *guard = Some(hooks);
    }

    let shared = Arc::new(HookSharedState::new());
    let _ = SHARED_METRICS.set(Arc::clone(&shared));
    let _ = TRAY_CTX.set(Mutex::new(TrayContextInfo::default()));

    let (cmd_tx, cmd_rx) = mpsc::channel::<ObserverCommand>();
    let cmd_slot = CMD_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cmd_slot.lock() {
        *guard = Some(cmd_tx);
    }

    // SAFETY: `GetModuleHandleW(None)` retrieves the current process module.
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map(HINSTANCE::from)
        .unwrap_or_default();

    // SAFETY: Registers the standard Explorer restart broadcast message.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    TASKBAR_CREATED_MSG.store(taskbar_created, Ordering::Release);

    let class_name = w!("LigatureTrayWindowClass");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };

    // SAFETY: `wc` is properly initialized for registering our tray message window class.
    let atom = unsafe { RegisterClassW(&wc) };
    if atom == 0 {
        return Err(String::from("RegisterClassW failed"));
    }

    // SAFETY: Creates a hidden tool window to receive tray notifications and `WM_HOTKEY`.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class_name,
            w!("Ligature"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            HMENU::default(),
            hinstance,
            None,
        )
    }
    .map_err(|err| format!("CreateWindowExW failed: {err}"))?;

    // SAFETY: Registers global `Ctrl+Alt+P` pause hotkey independently of the keyboard hook.
    let hotkey_ok = unsafe {
        RegisterHotKey(
            hwnd,
            HOTKEY_PAUSE_ID,
            MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
            u32::from(b'P'),
        )
    }
    .is_ok();

    let initial_tip = if initial_autocorrect_override.unwrap_or(true) {
        "Ligature — Autocorrect (0 fixes)"
    } else {
        "Ligature — Observe (0 keys)"
    };

    let (hicon, icon_owned) = load_tray_icon(hinstance);
    TRAY_HICON.store(hicon.0 as usize, Ordering::Release);
    let _ = add_tray_icon(hwnd, hicon, initial_tip);
    let _guard = TrayIconGuard {
        hwnd,
        hotkey_registered: hotkey_ok,
        owned_icon: icon_owned.then_some(hicon),
    };

    // SAFETY: Periodic tooltip refresh timer (1 s).
    let _ = unsafe { SetTimer(hwnd, TIMER_TOOLTIP_ID, 1_000, None) };

    let hwnd_raw = hwnd.0 as usize;
    TRAY_HWND.store(hwnd_raw, Ordering::Release);
    let running = Arc::new(AtomicBool::new(true));
    let observer_running = Arc::clone(&running);

    if TRAY_SHUTDOWN_REQUESTED.load(Ordering::Acquire) {
        TRAY_HWND.store(0, Ordering::Release);
        return Ok(());
    }

    let observer = thread::Builder::new()
        .name(String::from("ligature-observer"))
        .spawn(move || {
            let mut store = open_local_store();
            let start_enabled = setting_bool(store.as_ref(), "engine_enabled", true);
            let mut suggest_only_global =
                setting_bool(store.as_ref(), "suggest_only_global", false);
            let start_autocorrect = initial_autocorrect_override.unwrap_or(!suggest_only_global);
            AUTOCORRECT_ENABLED.store(start_autocorrect, Ordering::Release);

            let mut backend = WindowsInputBackend::new(Arc::clone(&shared));
            backend.set_autocorrect_enabled(start_autocorrect);
            backend.set_app_rules(load_app_rules_map(store.as_ref()));
            let mut engine = build_engine_from_store(store.as_ref());
            let mut last_logged = shared.snapshot();
            let mut last_log_time = Instant::now();
            let mut last_activity = Instant::now();
            let mut last_pause_reason = None;
            let mut last_external_exe: Option<String> = None;
            let mut watchdog_ticks = 0_u32;
            let mut recent_word = String::with_capacity(MAX_BUFFER_CHARS * 4);
            let mut last_live_fix: Option<(String, String, String)> = None;
            struct ActivePillState {
                offer: SuggestionOffer,
                fg_hwnd: isize,
                shown_at: Instant,
                original_word: String,
                app_id: String,
            }
            let mut active_pill: Option<ActivePillState> = None;

            if start_enabled {
                if backend.start_observing().is_ok() {
                    TRAY_STATE.store(
                        active_state(backend.is_autocorrect_enabled()),
                        Ordering::Release,
                    );
                } else {
                    TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                }
            } else {
                TRAY_STATE.store(STATE_PAUSED, Ordering::Release);
            }
            print_metrics(TRAY_STATE.load(Ordering::Acquire), shared.snapshot());
            notify_tray(hwnd_raw);
            invoke_status_hook(RuntimeSyncEvent {
                enabled: backend.is_observing(),
                autocorrect_enabled: backend.is_autocorrect_enabled(),
                suggest_only_global,
                current_app: None,
                pause_reason: None,
            });

            let emit_status = |backend_ref: &WindowsInputBackend, suggest_only: bool| {
                let ctx_info = current_tray_context();
                invoke_status_hook(RuntimeSyncEvent {
                    enabled: backend_ref.is_observing(),
                    autocorrect_enabled: backend_ref.is_autocorrect_enabled(),
                    suggest_only_global: suggest_only,
                    current_app: ctx_info.last_external_exe,
                    pause_reason: ctx_info.pause_reason.map(|r| r.label().to_string()),
                });
            };

            let dismiss_pill = |slot: &mut Option<ActivePillState>,
                                backend_ref: &WindowsInputBackend| {
                backend_ref.set_pill_intercept_armed(false);
                backend_ref.set_pill_alt_count(0);
                if slot.take().is_some() {
                    invoke_pill_hook(PillEventPayload {
                        visible: false,
                        candidate: String::new(),
                        alternatives: Vec::new(),
                        fg_hwnd: 0,
                        focus_hwnd: 0,
                        suggest_mode: false,
                        kind: String::new(),
                    });
                }
            };

            let show_pill = |slot: &mut Option<ActivePillState>,
                             backend_ref: &WindowsInputBackend,
                             offer: SuggestionOffer,
                             original_word: String,
                             app_id: String| {
                let (fg_hwnd, focus_hwnd) = backend_ref.active_hwnds();
                let kind_str = match offer.kind {
                    SuggestionKind::Correction => "correction",
                    SuggestionKind::Completion => "completion",
                    SuggestionKind::NextWord => "nextWord",
                };
                let suggest_mode = matches!(offer.kind, SuggestionKind::Correction);
                let alt_count = u8::try_from(offer.alternatives.len().min(2)).unwrap_or(0);
                backend_ref.set_pill_alt_count(alt_count);
                backend_ref.set_pill_intercept_armed(true);
                invoke_pill_hook(PillEventPayload {
                    visible: true,
                    candidate: offer.candidate.clone(),
                    alternatives: offer.alternatives.clone(),
                    fg_hwnd,
                    focus_hwnd,
                    suggest_mode,
                    kind: String::from(kind_str),
                });
                *slot = Some(ActivePillState {
                    offer,
                    fg_hwnd,
                    shown_at: Instant::now(),
                    original_word,
                    app_id,
                });
            };

            while observer_running.load(Ordering::Acquire) {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        ObserverCommand::TogglePause => {
                            if backend.is_observing() {
                                backend.stop_observing();
                                TRAY_STATE.store(STATE_PAUSED, Ordering::Release);
                                dismiss_pill(&mut active_pill, &backend);
                            } else if backend.start_observing().is_ok() {
                                TRAY_STATE.store(
                                    active_state(backend.is_autocorrect_enabled()),
                                    Ordering::Release,
                                );
                            } else {
                                TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                            }
                            let _ = store.set_setting(
                                String::from("engine_enabled"),
                                String::from(if backend.is_observing() {
                                    "true"
                                } else {
                                    "false"
                                }),
                            );
                            print_metrics(TRAY_STATE.load(Ordering::Acquire), backend.metrics());
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::SetEnabled(enabled) => {
                            if enabled && !backend.is_observing() {
                                if backend.start_observing().is_ok() {
                                    TRAY_STATE.store(
                                        active_state(backend.is_autocorrect_enabled()),
                                        Ordering::Release,
                                    );
                                } else {
                                    TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                                }
                            } else if !enabled && backend.is_observing() {
                                backend.stop_observing();
                                TRAY_STATE.store(STATE_PAUSED, Ordering::Release);
                                dismiss_pill(&mut active_pill, &backend);
                                zeroize_string(&mut recent_word);
                                last_live_fix = None;
                            }
                            print_metrics(TRAY_STATE.load(Ordering::Acquire), backend.metrics());
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::ToggleAutocorrect => {
                            let next = !backend.is_autocorrect_enabled();
                            suggest_only_global = !next;
                            let _ = store.set_setting(
                                String::from("suggest_only_global"),
                                String::from(if suggest_only_global { "true" } else { "false" }),
                            );
                            backend.set_autocorrect_enabled(next);
                            AUTOCORRECT_ENABLED.store(next, Ordering::Release);
                            if backend.is_observing() {
                                TRAY_STATE.store(active_state(next), Ordering::Release);
                            }
                            print_metrics(TRAY_STATE.load(Ordering::Acquire), backend.metrics());
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::SetAutocorrect(next) => {
                            suggest_only_global = !next;
                            backend.set_autocorrect_enabled(next);
                            AUTOCORRECT_ENABLED.store(next, Ordering::Release);
                            if backend.is_observing() {
                                TRAY_STATE.store(active_state(next), Ordering::Release);
                            }
                            print_metrics(TRAY_STATE.load(Ordering::Acquire), backend.metrics());
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::ReloadFromStore => {
                            backend.set_app_rules(load_app_rules_map(store.as_ref()));
                            suggest_only_global =
                                setting_bool(store.as_ref(), "suggest_only_global", false);
                            let next_auto = !suggest_only_global;
                            backend.set_autocorrect_enabled(next_auto);
                            AUTOCORRECT_ENABLED.store(next_auto, Ordering::Release);
                            if backend.is_observing() {
                                TRAY_STATE.store(active_state(next_auto), Ordering::Release);
                            }
                            engine = build_engine_from_store(store.as_ref());
                            zeroize_string(&mut recent_word);
                            last_live_fix = None;
                            dismiss_pill(&mut active_pill, &backend);
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::SetAppRule { exe, mode } => {
                            let _ = store.upsert_app_rule(AppRule {
                                exe: exe.clone(),
                                mode,
                            });
                            backend.set_app_rule(exe, mode);
                            notify_tray(hwnd_raw);
                            emit_status(&backend, suggest_only_global);
                        }
                        ObserverCommand::Quit => {
                            observer_running.store(false, Ordering::Release);
                            break;
                        }
                    }
                }

                if !observer_running.load(Ordering::Acquire) {
                    break;
                }

                if backend.is_observing() {
                    while let Some(ev) = backend.next_event() {
                        last_activity = Instant::now();
                        let ctx = backend.context();
                        let is_backspace = matches!(ev.key, KeyCode::Backspace);

                        // Safe unmodified `Tab` acceptance, `Ctrl+2`/`Ctrl+3` alt pick, & `Esc` dismissal.
                        if matches!(ev.key, KeyCode::Tab) && !ev.modifiers.any_shortcut() {
                            if let Some(pill) = active_pill.take() {
                                backend.set_pill_intercept_armed(false);
                                backend.set_pill_alt_count(0);
                                invoke_pill_hook(PillEventPayload {
                                    visible: false,
                                    candidate: String::new(),
                                    alternatives: Vec::new(),
                                    fg_hwnd: 0,
                                    focus_hwnd: 0,
                                    suggest_mode: false,
                                    kind: String::new(),
                                });
                                let (cur_fg, _) = backend.active_hwnds();
                                if cur_fg == pill.fg_hwnd {
                                    let chosen = pill.offer.candidate.clone();
                                    let plan = match pill.offer.kind {
                                        SuggestionKind::Correction => EditPlan {
                                            delete_n: pill.offer.replace_len,
                                            insert_text: match pill.offer.boundary {
                                                Some(b) => format!("{chosen}{b}"),
                                                None => chosen.clone(),
                                            },
                                        },
                                        SuggestionKind::Completion => EditPlan {
                                            delete_n: pill.offer.replace_len,
                                            insert_text: format!("{chosen} "),
                                        },
                                        SuggestionKind::NextWord => EditPlan {
                                            delete_n: 0,
                                            insert_text: format!("{chosen} "),
                                        },
                                    };
                                    if backend.inject_suggestion(&plan).is_ok() {
                                        engine
                                            .notify_suggestion_accepted(&pill.offer, &pill.app_id);
                                        let orig = if matches!(
                                            pill.offer.kind,
                                            SuggestionKind::Correction | SuggestionKind::Completion
                                        ) {
                                            pill.original_word
                                        } else {
                                            String::new()
                                        };
                                        invoke_live_fix_hook(orig, chosen, pill.app_id, false);
                                        zeroize_string(&mut recent_word);
                                        last_live_fix = None;
                                    }
                                }
                                continue;
                            }
                        } else if let KeyCode::PickSuggestion(idx) = ev.key {
                            let alt_idx = usize::from(idx.saturating_sub(2));
                            if let Some(pill) = active_pill.take() {
                                backend.set_pill_intercept_armed(false);
                                backend.set_pill_alt_count(0);
                                invoke_pill_hook(PillEventPayload {
                                    visible: false,
                                    candidate: String::new(),
                                    alternatives: Vec::new(),
                                    fg_hwnd: 0,
                                    focus_hwnd: 0,
                                    suggest_mode: false,
                                    kind: String::new(),
                                });
                                let (cur_fg, _) = backend.active_hwnds();
                                if cur_fg == pill.fg_hwnd {
                                    if let Some(chosen) =
                                        pill.offer.alternatives.get(alt_idx).cloned()
                                    {
                                        let mut accepted_offer = pill.offer.clone();
                                        accepted_offer.candidate = chosen.clone();
                                        let plan = match accepted_offer.kind {
                                            SuggestionKind::Correction => EditPlan {
                                                delete_n: accepted_offer.replace_len,
                                                insert_text: match accepted_offer.boundary {
                                                    Some(b) => format!("{chosen}{b}"),
                                                    None => chosen.clone(),
                                                },
                                            },
                                            SuggestionKind::Completion => EditPlan {
                                                delete_n: accepted_offer.replace_len,
                                                insert_text: format!("{chosen} "),
                                            },
                                            SuggestionKind::NextWord => EditPlan {
                                                delete_n: 0,
                                                insert_text: format!("{chosen} "),
                                            },
                                        };
                                        if backend.inject_suggestion(&plan).is_ok() {
                                            engine.notify_suggestion_accepted(
                                                &accepted_offer,
                                                &pill.app_id,
                                            );
                                            let orig = if matches!(
                                                accepted_offer.kind,
                                                SuggestionKind::Correction
                                                    | SuggestionKind::Completion
                                            ) {
                                                pill.original_word
                                            } else {
                                                String::new()
                                            };
                                            invoke_live_fix_hook(orig, chosen, pill.app_id, false);
                                            zeroize_string(&mut recent_word);
                                            last_live_fix = None;
                                        }
                                        continue;
                                    }
                                }
                            }
                        } else if matches!(ev.key, KeyCode::Escape)
                            && !ev.modifiers.any_shortcut()
                            && active_pill.is_some()
                        {
                            dismiss_pill(&mut active_pill, &backend);
                            continue;
                        }

                        let mut boundary_ch: Option<char> = None;
                        match &ev.key {
                            KeyCode::Char(ch)
                                if !matches!(*ch, '.' | ',' | ';' | ':' | '!' | '?' | ')') =>
                            {
                                last_live_fix = None;
                                if recent_word.chars().count() < MAX_BUFFER_CHARS {
                                    recent_word.push(*ch);
                                } else {
                                    zeroize_string(&mut recent_word);
                                }
                            }
                            KeyCode::Char(ch) => {
                                boundary_ch = Some(*ch);
                            }
                            KeyCode::Space => {
                                boundary_ch = Some(' ');
                            }
                            KeyCode::Enter => {
                                boundary_ch = Some('\n');
                            }
                            KeyCode::Escape
                            | KeyCode::Tab
                            | KeyCode::Navigation
                            | KeyCode::PickSuggestion(_)
                            | KeyCode::FocusLost => {
                                zeroize_string(&mut recent_word);
                                last_live_fix = None;
                                dismiss_pill(&mut active_pill, &backend);
                            }
                            KeyCode::Backspace => {}
                        }

                        if boundary_ch.is_some() {
                            let (date, time) = crate::ipc::local_date_time_strings();
                            engine.set_clock_context(date, time);
                        }

                        match engine.process_event(&ev, &ctx) {
                            EngineDecision::Replace(plan) => {
                                if backend.inject(&plan).is_err() {
                                    engine.abandon_last_fix();
                                    zeroize_string(&mut recent_word);
                                    last_live_fix = None;
                                } else if is_backspace {
                                    if let Some((orig, repl, app)) = last_live_fix.take() {
                                        invoke_live_fix_hook(orig, repl, app, true);
                                    }
                                    zeroize_string(&mut recent_word);
                                    dismiss_pill(&mut active_pill, &backend);
                                } else {
                                    let original = std::mem::take(&mut recent_word);
                                    if !original.is_empty() {
                                        let replacement = match boundary_ch {
                                            Some(b) => plan
                                                .insert_text
                                                .strip_suffix(b)
                                                .unwrap_or(&plan.insert_text)
                                                .to_string(),
                                            None => plan.insert_text.clone(),
                                        };
                                        last_live_fix = Some((
                                            original.clone(),
                                            replacement.clone(),
                                            ctx.app_id.clone(),
                                        ));
                                        invoke_live_fix_hook(
                                            original,
                                            replacement,
                                            ctx.app_id,
                                            false,
                                        );
                                    }
                                    dismiss_pill(&mut active_pill, &backend);
                                }
                            }
                            EngineDecision::Suggest(candidate) => {
                                let original = std::mem::take(&mut recent_word);
                                last_live_fix = None;
                                let replace_len = engine
                                    .last_suggest_replace_len()
                                    .unwrap_or_else(|| original.chars().count() + 1);
                                let offer = SuggestionOffer {
                                    kind: SuggestionKind::Correction,
                                    candidate,
                                    alternatives: engine.last_suggest_alternatives().to_vec(),
                                    replace_len,
                                    append_space: false,
                                    boundary: boundary_ch,
                                };
                                show_pill(&mut active_pill, &backend, offer, original, ctx.app_id);
                            }
                            EngineDecision::NoOp => {
                                if boundary_ch.is_some() {
                                    zeroize_string(&mut recent_word);
                                } else if is_backspace {
                                    last_live_fix = None;
                                    let _ = recent_word.pop();
                                }

                                if !is_backspace
                                    && !matches!(
                                        ev.key,
                                        KeyCode::Escape
                                            | KeyCode::Tab
                                            | KeyCode::Navigation
                                            | KeyCode::PickSuggestion(_)
                                            | KeyCode::FocusLost
                                    )
                                {
                                    if let Some(offer) = engine.live_suggestion(&ctx) {
                                        let orig =
                                            if matches!(offer.kind, SuggestionKind::Completion) {
                                                recent_word.clone()
                                            } else {
                                                String::new()
                                            };
                                        show_pill(
                                            &mut active_pill,
                                            &backend,
                                            offer,
                                            orig,
                                            ctx.app_id,
                                        );
                                    } else {
                                        dismiss_pill(&mut active_pill, &backend);
                                    }
                                } else {
                                    dismiss_pill(&mut active_pill, &backend);
                                }
                            }
                        }
                    }

                    let resolved = backend.resolved_context();
                    let (cur_fg, _) = backend.active_hwnds();
                    if let Some(ref pill) = active_pill {
                        if pill.shown_at.elapsed() >= Duration::from_millis(3_500)
                            || cur_fg != pill.fg_hwnd
                        {
                            dismiss_pill(&mut active_pill, &backend);
                        }
                    }

                    let mut context_changed = false;
                    if let Some(lock) = TRAY_CTX.get() {
                        if let Ok(mut guard) = lock.lock() {
                            guard.pause_reason = resolved.pause_reason;
                            if let Some(exe) = resolved.exe_name {
                                if !is_self_executable(&exe) {
                                    if last_external_exe.as_deref() != Some(exe.as_str()) {
                                        last_external_exe = Some(exe.clone());
                                        context_changed = true;
                                    }
                                    guard.last_external_exe = Some(exe);
                                    guard.last_external_mode = resolved.snapshot.mode;
                                }
                            }
                        }
                    }
                    if resolved.pause_reason != last_pause_reason {
                        last_pause_reason = resolved.pause_reason;
                        notify_tray(hwnd_raw);
                        context_changed = true;
                    }
                    if context_changed {
                        emit_status(&backend, suggest_only_global);
                    }

                    if engine.buffered_chars() > 0
                        && last_activity.elapsed() >= Duration::from_secs(5)
                    {
                        engine.on_idle_timeout();
                        zeroize_string(&mut recent_word);
                    }

                    watchdog_ticks = watchdog_ticks.wrapping_add(1);
                    if watchdog_ticks.is_multiple_of(100)
                        && !matches!(backend.check_watchdog(), WatchdogHealth::Healthy)
                    {
                        TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                        print_metrics(STATE_FAIL_OPEN, backend.metrics());
                        notify_tray(hwnd_raw);
                        dismiss_pill(&mut active_pill, &backend);
                        emit_status(&backend, suggest_only_global);
                    }
                }

                let snap = backend.metrics();
                if snap != last_logged && last_log_time.elapsed() >= Duration::from_secs(2) {
                    print_metrics(TRAY_STATE.load(Ordering::Acquire), snap);
                    last_logged = snap;
                    last_log_time = Instant::now();
                }

                thread::sleep(Duration::from_millis(10));
            }

            zeroize_string(&mut recent_word);
            dismiss_pill(&mut active_pill, &backend);
            backend.stop_observing();
        })
        .map_err(|err| format!("failed to spawn observer thread: {err}"))?;

    let mut msg = MSG::default();
    loop {
        // SAFETY: Standard Win32 UI message loop for the tray window.
        let ret = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
        if ret.0 <= 0 {
            break;
        }
        // SAFETY: `msg` was populated by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    TRAY_HWND.store(0, Ordering::Release);
    running.store(false, Ordering::Release);
    send_command(ObserverCommand::Quit);
    let _ = observer.join();
    if let Some(lock) = TRAY_HOOKS.get() {
        if let Ok(mut guard) = lock.lock() {
            *guard = None;
        }
    }
    Ok(())
}

fn notify_tray(hwnd_raw: usize) {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    // SAFETY: `WM_SYNC_TRAY` is a custom message posted asynchronously to our tray window.
    let _ = unsafe { PostMessageW(hwnd, WM_SYNC_TRAY, WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_contains_counts_and_pause_reason_only() {
        let snap = MetricsSnapshot {
            observed: 128,
            injected_skipped: 2,
            dropped: 0,
            fixes_applied: 7,
            stale_aborted: 1,
            inject_failed: 0,
            p99_us: 12,
            max_us: 40,
            fail_open: false,
        };
        assert_eq!(
            build_tooltip_text(STATE_ACTIVE_OBSERVE, None, snap),
            "Ligature — Observe (128 keys)"
        );
        assert_eq!(
            build_tooltip_text(STATE_ACTIVE_AUTOCORRECT, None, snap),
            "Ligature — Autocorrect (7 fixes)"
        );
        assert_eq!(
            build_tooltip_text(
                STATE_ACTIVE_AUTOCORRECT,
                Some(PauseReason::PasswordField),
                snap
            ),
            "Ligature — Paused (Password field)"
        );
        assert_eq!(
            build_tooltip_text(
                STATE_ACTIVE_AUTOCORRECT,
                Some(PauseReason::ElevatedWindow),
                snap
            ),
            "Ligature — Paused (Elevated window)"
        );
        assert_eq!(
            build_tooltip_text(STATE_ACTIVE_AUTOCORRECT, Some(PauseReason::ActiveIme), snap),
            "Ligature — Paused (IME active)"
        );
        assert_eq!(
            build_tooltip_text(
                STATE_ACTIVE_AUTOCORRECT,
                Some(PauseReason::FullscreenApp),
                snap
            ),
            "Ligature — Paused (Fullscreen)"
        );
        assert_eq!(
            build_tooltip_text(STATE_PAUSED, Some(PauseReason::ElevatedWindow), snap),
            "Ligature — Paused (Ctrl+Alt+P)"
        );
        assert_eq!(
            build_tooltip_text(STATE_FAIL_OPEN, None, snap),
            "Ligature — Paused (Fail-Open)"
        );
    }

    #[test]
    fn embedded_ico_selects_expected_sizes() {
        let icon_16 = match select_ico_entry(TRAY_ICON_ICO, 16) {
            Some(bytes) => bytes,
            None => panic!("expected 16x16 frame in icon.ico"),
        };
        assert_eq!(icon_16.len(), 646);
        assert_eq!(icon_16.get(0..4), Some(b"\x89PNG".as_slice()));

        let icon_24 = match select_ico_entry(TRAY_ICON_ICO, 24) {
            Some(bytes) => bytes,
            None => panic!("expected >=24 frame in icon.ico"),
        };
        assert_eq!(icon_24.len(), 1459);
        assert_eq!(icon_24.get(0..4), Some(b"\x89PNG".as_slice()));

        let icon_32 = match select_ico_entry(TRAY_ICON_ICO, 32) {
            Some(bytes) => bytes,
            None => panic!("expected 32x32 frame in icon.ico"),
        };
        assert_eq!(icon_32.len(), 1459);
        assert_eq!(icon_32.get(0..4), Some(b"\x89PNG".as_slice()));

        assert!(select_ico_entry(&[], 16).is_none());
        assert!(select_ico_entry(&[0, 0, 2, 0, 1, 0], 16).is_none());
        assert!(select_ico_entry(&[0, 0, 1, 0, 0, 0], 16).is_none());
        assert!(select_ico_entry(&[0, 0, 1, 0, 1, 0, 16, 16], 16).is_none());
    }

    #[test]
    fn load_tray_icon_creates_valid_custom_handle() {
        let (icon, owned) = load_tray_icon(HINSTANCE::default());
        assert!(owned, "expected custom Concept A icon handle from icon.ico");
        assert!(!icon.is_invalid(), "expected valid HICON handle");
        // SAFETY: `icon` is an owned handle returned by `load_tray_icon`.
        let _ = unsafe { DestroyIcon(icon) };
    }
}
