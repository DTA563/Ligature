//! Windows `InputBackend` implementation covering Observe (M1), Inject (M2), and Context (M4).

pub mod caret;
pub mod context;
pub mod hook;
pub mod inject;
pub mod translate;
pub mod watchdog;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ke_core::{AppMode, ContextSnapshot, EditPlan, KeyCode, KeyEvent, Modifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::policy::{self, RawContextSignals, ResolvedContext};
use crate::queue::{HookSharedState, MetricsSnapshot};
use crate::{InputBackend, InputError};

use self::context::ContextMonitor;
use self::hook::HookHandle;
use self::translate::translate_raw_event;
use self::watchdog::{Watchdog, WatchdogHealth};

/// Windows keyboard backend (`WH_KEYBOARD_LL` + `ToUnicodeEx` + atomic `SendInput` + UIA context).
#[derive(Debug)]
pub struct WindowsInputBackend {
    shared: Arc<HookSharedState>,
    hook: Option<HookHandle>,
    context_monitor: Option<ContextMonitor>,
    watchdog: Watchdog,
    last_hwnd: isize,
    last_focus_hwnd: isize,
    last_dispatched_seq: u64,
    unreliable_hwnds: HashSet<isize>,
    app_rules: HashMap<String, AppMode>,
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
            context_monitor: None,
            watchdog: Watchdog::default(),
            last_hwnd: foreground_hwnd_raw(),
            last_focus_hwnd: 0,
            last_dispatched_seq: 0,
            unreliable_hwnds: HashSet::new(),
            app_rules: HashMap::new(),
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

    /// Replaces the in-memory per-app mode rules, normalizing executable names.
    pub fn set_app_rules(&mut self, rules: HashMap<String, AppMode>) {
        self.app_rules = rules
            .into_iter()
            .filter_map(|(exe, mode)| policy::normalize_exe_name(&exe).map(|norm| (norm, mode)))
            .collect();
    }

    /// Inserts or updates a single normalized per-app mode rule.
    pub fn set_app_rule(&mut self, exe: String, mode: AppMode) {
        if let Some(norm) = policy::normalize_exe_name(&exe) {
            self.app_rules.insert(norm, mode);
        }
    }

    /// Removes a per-app mode rule by executable name.
    pub fn remove_app_rule(&mut self, exe: &str) {
        if let Some(norm) = policy::normalize_exe_name(exe) {
            self.app_rules.remove(&norm);
        }
    }

    /// Resolves the current off-hot-path foreground probe + per-app rules into a context decision.
    #[must_use]
    pub fn resolved_context(&self) -> ResolvedContext {
        let probe = self
            .context_monitor
            .as_ref()
            .map(ContextMonitor::snapshot)
            .unwrap_or_default();

        // Fail closed while `ContextMonitor` catches up after a foreground HWND transition so
        // typing immediately after switching to a password box/terminal never uses stale policy.
        if self.last_hwnd == 0 || probe.fg_hwnd != self.last_hwnd {
            return ResolvedContext {
                exe_name: None,
                snapshot: ContextSnapshot {
                    app_id: String::from("pending-context"),
                    is_password: false,
                    is_elevated: false,
                    is_ime_composing: false,
                    mode: AppMode::Off,
                },
                pause_reason: None,
            };
        }

        let signals = RawContextSignals {
            is_unreliable: self.unreliable_hwnds.contains(&self.last_hwnd),
            autocorrect_enabled: self.autocorrect_enabled,
            ..probe.signals
        };

        policy::resolve_context(&signals, &self.app_rules)
    }

    /// Starts the off-hot-path UIA context monitor and the `WH_KEYBOARD_LL` hook thread.
    pub fn start_observing(&mut self) -> Result<(), InputError> {
        if self.hook.is_some() {
            return Ok(());
        }
        self.shared.reset_for_start(0);
        clear_pending_mouse_click();

        if self.context_monitor.is_none() {
            // Keep fail-closed (`ElementKind::Unknown`) if context thread fails to initialize.
            self.context_monitor = ContextMonitor::start().ok();
        }

        if let Some(monitor) = self.context_monitor.as_ref() {
            let snap = monitor.snapshot();
            self.last_hwnd = if snap.fg_hwnd != 0 {
                snap.fg_hwnd
            } else {
                foreground_hwnd_raw()
            };
            self.last_focus_hwnd = snap.focus_hwnd;
        } else {
            self.last_hwnd = foreground_hwnd_raw();
            self.last_focus_hwnd = 0;
        }

        self.last_dispatched_seq = self.shared.latest_seq();
        match HookHandle::start(Arc::clone(&self.shared)) {
            Ok(handle) => {
                self.hook = Some(handle);
                Ok(())
            }
            Err(err) => {
                if let Some(monitor) = self.context_monitor.take() {
                    monitor.stop();
                }
                Err(err)
            }
        }
    }

    /// Arms or disarms single-shot unmodified `Tab`/`Esc` interception for a visible Pill.
    pub fn set_pill_intercept_armed(&self, armed: bool) {
        self.shared.set_pill_intercept_armed(armed);
        if !armed {
            self.shared.set_pill_alt_count(0);
        }
    }

    /// Sets how many alternative chips (0..=2) are available for `Ctrl+2`/`Ctrl+3`.
    pub fn set_pill_alt_count(&self, count: u8) {
        self.shared.set_pill_alt_count(count);
    }

    /// Injects an explicitly accepted Pill suggestion (`Tab`) in either `SuggestOnly` or
    /// `Autocorrect` mode while still strictly blocking passwords, elevated windows, IME,
    /// fullscreen apps, and `AppMode::Off`.
    pub fn inject_suggestion(&mut self, plan: &EditPlan) -> Result<(), InputError> {
        if self.shared.is_fail_open() {
            return Err(InputError::BackendUnavailable(String::from(
                "fail-open active",
            )));
        }

        let resolved = self.resolved_context();
        if resolved.snapshot.is_blocked() || matches!(resolved.snapshot.mode, AppMode::Off) {
            self.shared.record_stale_aborted();
            return Err(InputError::FocusChanged);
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

    /// Unhooks `WH_KEYBOARD_LL`, stops the context monitor, and joins worker threads.
    pub fn stop_observing(&mut self) {
        self.shared.set_pill_intercept_armed(false);
        self.shared.set_pill_alt_count(0);
        if let Some(handle) = self.hook.take() {
            handle.stop();
        }
        if let Some(monitor) = self.context_monitor.take() {
            monitor.stop();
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

    /// Returns the most recently observed foreground and focus HWNDs for Pill caret placement.
    #[must_use]
    pub const fn active_hwnds(&self) -> (isize, isize) {
        (self.last_hwnd, self.last_focus_hwnd)
    }

    /// Evaluates watchdog health; trips fail-open and unhooks on stall or breach.
    pub fn check_watchdog(&mut self) -> WatchdogHealth {
        if !self.is_observing() {
            return WatchdogHealth::Healthy;
        }
        let skip_stall = matches!(
            self.resolved_context().pause_reason,
            Some(policy::PauseReason::ElevatedWindow)
        );
        let health = self.watchdog.check_system(&self.shared, skip_stall);
        if !matches!(health, WatchdogHealth::Healthy) {
            self.shared.trip_fail_open();
            self.stop_observing();
        }
        health
    }
}

impl Drop for WindowsInputBackend {
    fn drop(&mut self) {
        self.stop_observing();
    }
}

impl InputBackend for WindowsInputBackend {
    fn next_event(&mut self) -> Option<KeyEvent> {
        let current_hwnd = foreground_hwnd_raw();
        let current_focus = self
            .context_monitor
            .as_ref()
            .map(|monitor| monitor.snapshot().focus_hwnd)
            .unwrap_or(0);

        let fg_changed = current_hwnd != self.last_hwnd;
        let focus_changed = current_focus != 0 && current_focus != self.last_focus_hwnd;
        if fg_changed || focus_changed {
            self.shared.set_pill_intercept_armed(false);
            self.shared.set_pill_alt_count(0);
            self.last_hwnd = current_hwnd;
            if current_focus != 0 || fg_changed {
                self.last_focus_hwnd = current_focus;
            }
            return Some(KeyEvent {
                key: KeyCode::FocusLost,
                modifiers: Modifiers::default(),
                seq: 0,
            });
        }

        if poll_mouse_click() {
            self.shared.set_pill_intercept_armed(false);
            self.shared.set_pill_alt_count(0);
            return Some(KeyEvent {
                key: KeyCode::FocusLost,
                modifiers: Modifiers::default(),
                seq: 0,
            });
        }

        while let Some(raw) = self.shared.pop() {
            self.last_dispatched_seq = raw.seq;
            if let Some(event) = translate_raw_event(&raw) {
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

        let resolved = self.resolved_context();
        if resolved.snapshot.is_blocked() || !matches!(resolved.snapshot.mode, AppMode::Autocorrect)
        {
            self.shared.record_stale_aborted();
            return Err(InputError::FocusChanged);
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
        self.resolved_context().snapshot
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
