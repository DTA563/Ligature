//! Native Win32 tray icon, `Ctrl+Alt+P` global pause hotkey, and observer loop.
//!
//! Logs and displays **only** aggregate counts and callback latency metrics—never
//! keystrokes, characters, words, or window titles.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use ke_core::Engine;
use ke_input::queue::{HookSharedState, MetricsSnapshot};
use ke_input::windows::watchdog::WatchdogHealth;
use ke_input::windows::WindowsInputBackend;
use ke_input::InputBackend;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, KillTimer, LoadIconW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, TrackPopupMenu,
    TranslateMessage, HMENU, IDI_APPLICATION, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_SYNC_TRAY: u32 = WM_APP + 2;
const TRAY_ICON_ID: u32 = 1;
const HOTKEY_PAUSE_ID: i32 = 1;
const TIMER_TOOLTIP_ID: usize = 1;

const MENU_TOGGLE_PAUSE: usize = 1001;
const MENU_QUIT: usize = 1002;

const STATE_ACTIVE: u8 = 0;
const STATE_PAUSED: u8 = 1;
const STATE_FAIL_OPEN: u8 = 2;

static TRAY_STATE: AtomicU8 = AtomicU8::new(STATE_PAUSED);
static SHARED_METRICS: std::sync::OnceLock<Arc<HookSharedState>> = std::sync::OnceLock::new();
static CMD_TX: std::sync::OnceLock<mpsc::Sender<ObserverCommand>> = std::sync::OnceLock::new();

#[derive(Debug, Clone, Copy)]
enum ObserverCommand {
    TogglePause,
    Quit,
}

struct TrayIconGuard {
    hwnd: HWND,
    hotkey_registered: bool,
    tray_added: bool,
}

impl Drop for TrayIconGuard {
    fn drop(&mut self) {
        if self.hotkey_registered {
            // SAFETY: `self.hwnd` is valid while `TrayIconGuard` is alive.
            let _ = unsafe { UnregisterHotKey(self.hwnd, HOTKEY_PAUSE_ID) };
        }
        if self.tray_added {
            let nid = NOTIFYICONDATAW {
                cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
                hWnd: self.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            // SAFETY: `nid` identifies the tray icon previously added with `NIM_ADD`.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
        }
    }
}

fn encode_tooltip(text: &str) -> [u16; 128] {
    let mut buf = [0_u16; 128];
    for (dst, unit) in buf.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = unit;
    }
    buf
}

fn build_tooltip_text(state: u8, snap: MetricsSnapshot) -> String {
    match state {
        STATE_ACTIVE => format!("Ligature — Active ({} keys)", snap.observed),
        STATE_FAIL_OPEN => String::from("Ligature — Paused (Fail-Open)"),
        _ => String::from("Ligature — Paused (Ctrl+Alt+P)"),
    }
}

fn update_tray_tooltip(hwnd: HWND) {
    let state = TRAY_STATE.load(Ordering::Acquire);
    let snap = SHARED_METRICS
        .get()
        .map(|s| s.snapshot())
        .unwrap_or(MetricsSnapshot {
            observed: 0,
            injected_skipped: 0,
            dropped: 0,
            p99_us: 0,
            max_us: 0,
            fail_open: false,
        });

    let nid = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_TIP,
        szTip: encode_tooltip(&build_tooltip_text(state, snap)),
        ..Default::default()
    };

    // SAFETY: `nid` points to a valid stack-allocated `NOTIFYICONDATAW`.
    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) };
}

fn show_context_menu(hwnd: HWND) {
    // SAFETY: Creating and populating a temporary popup menu on the UI thread.
    unsafe {
        let Ok(hmenu) = CreatePopupMenu() else {
            return;
        };

        let toggle_label = if TRAY_STATE.load(Ordering::Acquire) == STATE_ACTIVE {
            w!("Pause Ligature\tCtrl+Alt+P")
        } else {
            w!("Resume Ligature\tCtrl+Alt+P")
        };

        let _ = AppendMenuW(hmenu, MF_STRING, MENU_TOGGLE_PAUSE, toggle_label);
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
    if let Some(tx) = CMD_TX.get() {
        let _ = tx.send(cmd);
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
            } else if event == WM_LBUTTONDBLCLK {
                send_command(ObserverCommand::TogglePause);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd_id = w_param.0 & 0xFFFF;
            if cmd_id == MENU_TOGGLE_PAUSE {
                send_command(ObserverCommand::TogglePause);
            } else if cmd_id == MENU_QUIT {
                send_command(ObserverCommand::Quit);
                // SAFETY: `hwnd` is our owned message window.
                let _ = unsafe { DestroyWindow(hwnd) };
            }
            LRESULT(0)
        }
        WM_TIMER | WM_SYNC_TRAY => {
            update_tray_tooltip(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: Cleaning up timer and exiting UI message loop cleanly.
            unsafe {
                let _ = KillTimer(hwnd, TIMER_TOOLTIP_ID);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        // SAFETY: Standard Win32 default window procedure forwarding.
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn state_label(state: u8) -> &'static str {
    match state {
        STATE_ACTIVE => "active",
        STATE_FAIL_OPEN => "fail_open",
        _ => "paused",
    }
}

fn print_metrics(state: u8, snap: MetricsSnapshot) {
    println!("[ligature] state={} {snap}", state_label(state));
}

/// Runs the M1 Windows tray + `Ctrl+Alt+P` hotkey + count-only observer loop.
pub fn run_tray_app() -> Result<(), String> {
    let shared = Arc::new(HookSharedState::new());
    let _ = SHARED_METRICS.set(Arc::clone(&shared));

    let (cmd_tx, cmd_rx) = mpsc::channel::<ObserverCommand>();
    let _ = CMD_TX.set(cmd_tx);

    // SAFETY: `GetModuleHandleW(None)` retrieves the current process module.
    let hinstance = unsafe { GetModuleHandleW(None) }
        .map(windows::Win32::Foundation::HINSTANCE::from)
        .unwrap_or_default();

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

    // SAFETY: `LoadIconW(None, IDI_APPLICATION)` loads a stock application icon.
    let hicon = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    let nid = NOTIFYICONDATAW {
        cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: hicon,
        szTip: encode_tooltip("Ligature — Active (0 keys)"),
        ..Default::default()
    };

    // SAFETY: Registers the tray icon for `hwnd`.
    let tray_added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
    let _guard = TrayIconGuard {
        hwnd,
        hotkey_registered: hotkey_ok,
        tray_added,
    };

    // SAFETY: Periodic tooltip refresh timer (1 s).
    let _ = unsafe { SetTimer(hwnd, TIMER_TOOLTIP_ID, 1_000, None) };

    let hwnd_raw = hwnd.0 as usize;
    let running = Arc::new(AtomicBool::new(true));
    let observer_running = Arc::clone(&running);

    let observer = thread::Builder::new()
        .name(String::from("ligature-observer"))
        .spawn(move || {
            let mut backend = WindowsInputBackend::new(Arc::clone(&shared));
            let mut engine = Engine::new();
            let mut last_logged = shared.snapshot();
            let mut last_log_time = Instant::now();
            let mut watchdog_ticks = 0_u32;

            if backend.start_observing().is_ok() {
                TRAY_STATE.store(STATE_ACTIVE, Ordering::Release);
            } else {
                TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
            }
            print_metrics(TRAY_STATE.load(Ordering::Acquire), shared.snapshot());
            notify_tray(hwnd_raw);

            while observer_running.load(Ordering::Acquire) {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        ObserverCommand::TogglePause => {
                            if backend.is_observing() {
                                backend.stop_observing();
                                TRAY_STATE.store(STATE_PAUSED, Ordering::Release);
                            } else if backend.start_observing().is_ok() {
                                TRAY_STATE.store(STATE_ACTIVE, Ordering::Release);
                            } else {
                                TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                            }
                            print_metrics(TRAY_STATE.load(Ordering::Acquire), backend.metrics());
                            notify_tray(hwnd_raw);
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
                    let ctx = backend.context();
                    while let Some(ev) = backend.next_event() {
                        let _ = engine.process_event(&ev, &ctx);
                    }

                    watchdog_ticks = watchdog_ticks.wrapping_add(1);
                    if watchdog_ticks.is_multiple_of(100)
                        && !matches!(backend.check_watchdog(), WatchdogHealth::Healthy)
                    {
                        TRAY_STATE.store(STATE_FAIL_OPEN, Ordering::Release);
                        print_metrics(STATE_FAIL_OPEN, backend.metrics());
                        notify_tray(hwnd_raw);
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

    running.store(false, Ordering::Release);
    send_command(ObserverCommand::Quit);
    let _ = observer.join();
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
    fn tooltip_contains_counts_only() {
        let snap = MetricsSnapshot {
            observed: 128,
            injected_skipped: 2,
            dropped: 0,
            p99_us: 12,
            max_us: 40,
            fail_open: false,
        };
        assert_eq!(
            build_tooltip_text(STATE_ACTIVE, snap),
            "Ligature — Active (128 keys)"
        );
        assert_eq!(
            build_tooltip_text(STATE_PAUSED, snap),
            "Ligature — Paused (Ctrl+Alt+P)"
        );
        assert_eq!(
            build_tooltip_text(STATE_FAIL_OPEN, snap),
            "Ligature — Paused (Fail-Open)"
        );
    }
}
