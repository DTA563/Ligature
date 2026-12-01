//! Windows `InputBackend` implementation for Milestones M1 (Observe) and M2 (Inject).

pub mod hook;
pub mod inject;
pub mod translate;
pub mod watchdog;

use std::collections::HashSet;
use std::sync::Arc;

use ke_core::{AppMode, ContextSnapshot, EditPlan, KeyCode, KeyEvent, Modifiers};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

use crate::queue::{HookSharedState, MetricsSnapshot};
use crate::{InputBackend, InputError};

use self::hook::HookHandle;
use self::translate::translate_raw_event;
use self::watchdog::{Watchdog, WatchdogHealth};

/// Windows keyboard backend (`WH_KEYBOARD_LL` + `ToUnicodeEx` + atomic `SendInput`).
#[derive(Debug)]
pub struct WindowsInputBackend {
    shared: Arc<HookSharedState>,
    hook: Option<HookHandle>,
    watchdog: Watchdog,
    last_hwnd: isize,
    last_dispatched_seq: u64,
    unreliable_hwnds: HashSet<isize>,
    autocorrect_enabled: bool,
}

impl WindowsInputBackend {
    /// Creates a new paused [`WindowsInputBackend`] sharing the given hook state.
    ///
    /// Autocorrect injection starts disabled (observe-only) until enabled.
    #[must_use]
    pub fn new(shared: Arc<HookSharedState>) -> Self {
        clear_pending_mouse_click();
        Self {
            shared,
            hook: None,
            watchdog: Watchdog::default(),
            last_hwnd: foreground_hwnd_raw(),
            last_dispatched_seq: 0,
            unreliable_hwnds: HashSet::new(),
            autocorrect_enabled: false,
        }
    }

    /// Enables or disables `SendInput` autocorrection (versus observe/suggest-only).
    pub fn set_autocorrect_enabled(&mut self, enabled: bool) {
        self.autocorrect_enabled = enabled;
    }

    /// Returns `true` when `SendInput` autocorrect injection is enabled.
    #[must_use]
    pub const fn is_autocorrect_enabled(&self) -> bool {
        self.autocorrect_enabled
    }

    /// Starts the `WH_KEYBOARD_LL` thread and begins observing keystrokes.
    pub fn start_observing(&mut self) -> Result<(), InputError> {
        if self.hook.is_some() {
            return Ok(());
        }
        self.shared.reset_for_start(0);
        self.last_hwnd = foreground_hwnd_raw();
        self.last_dispatched_seq = self.shared.latest_seq();
        clear_pending_mouse_click();
        let handle = HookHandle::start(Arc::clone(&self.shared))?;
        self.hook = Some(handle);
        Ok(())
    }

    /// Unhooks `WH_KEYBOARD_LL` and joins the hook thread.
    pub fn stop_observing(&mut self) {
        if let Some(handle) = self.hook.take() {
            handle.stop();
        }
    }

    /// Returns `true` when the hook thread is actively installed.
    #[must_use]
    pub const fn is_observing(&self) -> bool {
        self.hook.is_some()
    }

    /// Returns aggregate-only hook metrics.
    #[must_use]
    pub fn metrics(&self) -> MetricsSnapshot {
        self.shared.snapshot()
    }

    /// Evaluates watchdog health; trips fail-open and unhooks on stall or breach.
    pub fn check_watchdog(&mut self) -> WatchdogHealth {
        if !self.is_observing() {
            return WatchdogHealth::Healthy;
        }
        let health = self.watchdog.check_system(&self.shared);
        if !matches!(health, WatchdogHealth::Healthy) {
            self.shared.trip_fail_open();
            self.stop_observing();
        }
        health
    }
}

impl InputBackend for WindowsInputBackend {
    fn next_event(&mut self) -> Option<KeyEvent> {
        let current_hwnd = foreground_hwnd_raw();
        if current_hwnd != self.last_hwnd {
            self.last_hwnd = current_hwnd;
            return Some(KeyEvent {
                key: KeyCode::FocusLost,
                modifiers: Modifiers::default(),
                seq: 0,
            });
        }

        if poll_mouse_click() {
            return Some(KeyEvent {
                key: KeyCode::FocusLost,
                modifiers: Modifiers::default(),
                seq: 0,
            });
        }

        while let Some(raw) = self.shared.pop() {
            if let Some(event) = translate_raw_event(&raw) {
                self.last_dispatched_seq = raw.seq;
                return Some(event);
            }
        }
        None
    }

    fn inject(&mut self, plan: &EditPlan) -> Result<(), InputError> {
        if self.shared.is_fail_open() {
            return Err(InputError::BackendUnavailable(String::from(
                "fail-open active",
            )));
        }

        let latest = self.shared.latest_seq();
        if self.last_dispatched_seq != 0 && latest != self.last_dispatched_seq {
            self.shared.record_stale_aborted();
            return Err(InputError::StaleSequence {
                expected: self.last_dispatched_seq,
                latest,
            });
        }

        if foreground_hwnd_raw() != self.last_hwnd {
            self.shared.record_stale_aborted();
            return Err(InputError::FocusChanged);
        }

        match inject::send_edit_batch(plan) {
            Ok(_) => {
                self.shared.record_fix_applied();
                Ok(())
            }
            Err(err @ InputError::PartialInjection { .. }) => {
                self.unreliable_hwnds.insert(self.last_hwnd);
                self.shared.record_inject_failed();
                Err(err)
            }
            Err(err) => {
                self.shared.record_inject_failed();
                Err(err)
            }
        }
    }

    fn context(&self) -> ContextSnapshot {
        let mode = if is_console_window(self.last_hwnd) {
            AppMode::Off
        } else if self.unreliable_hwnds.contains(&self.last_hwnd) || !self.autocorrect_enabled {
            AppMode::SuggestOnly
        } else {
            AppMode::Autocorrect
        };

        ContextSnapshot {
            // Opaque handle identifier only — never read or store window titles.
            app_id: format!("hwnd:{:#x}", self.last_hwnd),
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode,
        }
    }
}

fn foreground_hwnd_raw() -> isize {
    // SAFETY: `GetForegroundWindow` returns the current foreground HWND or null.
    unsafe { GetForegroundWindow() }.0 as isize
}

fn clear_pending_mouse_click() {
    let _ = poll_mouse_click();
}

fn poll_mouse_click() -> bool {
    // SAFETY: `GetAsyncKeyState` is thread-safe; bit 0 indicates a click since the previous poll.
    (unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } & 1) != 0
}

fn is_console_window(hwnd_raw: isize) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let mut class_buf = [0_u16; 64];
    // SAFETY: `class_buf` is a writable UTF-16 buffer for `GetClassNameW`.
    let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
    if len <= 0 {
        return false;
    }
    let slice_len = usize::try_from(len).unwrap_or(0).min(class_buf.len());
    let class_name = String::from_utf16_lossy(&class_buf[..slice_len]);
    matches!(
        class_name.as_str(),
        "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS"
    )
}
