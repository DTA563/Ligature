//! Windows `InputBackend` implementation for Milestone M1 (Observe).

pub mod hook;
pub mod translate;
pub mod watchdog;

use std::sync::Arc;

use ke_core::{AppMode, ContextSnapshot, EditPlan, KeyCode, KeyEvent, Modifiers};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::queue::{HookSharedState, MetricsSnapshot};
use crate::{InputBackend, InputError};

use self::hook::HookHandle;
use self::translate::translate_raw_event;
use self::watchdog::{Watchdog, WatchdogHealth};

/// Windows keyboard observer backend (`WH_KEYBOARD_LL` + `ToUnicodeEx`).
///
/// In M1 this backend observes keystrokes and updates aggregate counters without
/// injecting edits (`inject()` is a no-op until M2).
#[derive(Debug)]
pub struct WindowsInputBackend {
    shared: Arc<HookSharedState>,
    hook: Option<HookHandle>,
    watchdog: Watchdog,
    last_hwnd: isize,
    ctx: ContextSnapshot,
}

impl WindowsInputBackend {
    /// Creates a new paused [`WindowsInputBackend`] sharing the given hook state.
    #[must_use]
    pub fn new(shared: Arc<HookSharedState>) -> Self {
        Self {
            shared,
            hook: None,
            watchdog: Watchdog::default(),
            last_hwnd: foreground_hwnd_raw(),
            ctx: ContextSnapshot {
                app_id: String::from("windows-observe"),
                mode: AppMode::SuggestOnly,
                ..ContextSnapshot::default()
            },
        }
    }

    /// Starts the `WH_KEYBOARD_LL` thread and begins observing keystrokes.
    pub fn start_observing(&mut self) -> Result<(), InputError> {
        if self.hook.is_some() {
            return Ok(());
        }
        self.shared.reset_for_start(0);
        self.last_hwnd = foreground_hwnd_raw();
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

        while let Some(raw) = self.shared.pop() {
            if let Some(event) = translate_raw_event(&raw) {
                return Some(event);
            }
        }
        None
    }

    fn inject(&mut self, _plan: &EditPlan) -> Result<(), InputError> {
        // M1 is strictly observe-only; M2 adds atomic SendInput batching.
        Ok(())
    }

    fn context(&self) -> ContextSnapshot {
        self.ctx.clone()
    }
}

fn foreground_hwnd_raw() -> isize {
    // SAFETY: `GetForegroundWindow` returns the current foreground HWND or null.
    unsafe { GetForegroundWindow() }.0 as isize
}
