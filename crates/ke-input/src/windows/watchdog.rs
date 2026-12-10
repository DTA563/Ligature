//! Watchdog monitoring hook callback latency and liveness.

use crate::queue::{HookSharedState, MetricsSnapshot, CALLBACK_HARD_CAP_NS};

/// Default stall threshold (in ms) before treating a silent hook as unhooked.
pub const DEFAULT_STALL_THRESHOLD_MS: u32 = 3_000;

/// Result of a watchdog health evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogHealth {
    Healthy,
    Stalled { idle_delta_ms: u32 },
    LatencyBreach { max_us: u64 },
    FailOpen,
}

/// Evaluates hook liveness and callback latency invariants.
#[derive(Debug, Clone, Copy)]
pub struct Watchdog {
    stall_threshold_ms: u32,
}

impl Default for Watchdog {
    fn default() -> Self {
        Self::new(DEFAULT_STALL_THRESHOLD_MS)
    }
}

impl Watchdog {
    /// Creates a watchdog with the given stall threshold in milliseconds.
    #[must_use]
    pub const fn new(stall_threshold_ms: u32) -> Self {
        Self { stall_threshold_ms }
    }

    /// Pure health evaluation suitable for unit testing without OS calls.
    #[must_use]
    pub const fn evaluate(
        &self,
        last_input_tick_ms: u32,
        last_hook_tick_ms: u32,
        snapshot: &MetricsSnapshot,
    ) -> WatchdogHealth {
        if snapshot.fail_open {
            return WatchdogHealth::FailOpen;
        }

        let hard_cap_us = CALLBACK_HARD_CAP_NS / 1_000;
        if snapshot.max_us >= hard_cap_us {
            return WatchdogHealth::LatencyBreach {
                max_us: snapshot.max_us,
            };
        }

        if last_hook_tick_ms != 0 {
            let delta = last_input_tick_ms.wrapping_sub(last_hook_tick_ms);
            // Ignore wraparound/stale deltas larger than 1 hour.
            if delta > self.stall_threshold_ms && delta < 3_600_000 {
                return WatchdogHealth::Stalled {
                    idle_delta_ms: delta,
                };
            }
        }

        WatchdogHealth::Healthy
    }

    /// Queries Windows `GetLastInputInfo` and active key state to verify hook health.
    #[cfg(windows)]
    #[must_use]
    pub fn check_system(&self, shared: &HookSharedState, skip_stall_check: bool) -> WatchdogHealth {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO,
        };

        let snapshot = shared.snapshot();
        if snapshot.fail_open {
            return WatchdogHealth::FailOpen;
        }

        let hard_cap_us = CALLBACK_HARD_CAP_NS / 1_000;
        if snapshot.max_us >= hard_cap_us {
            return WatchdogHealth::LatencyBreach {
                max_us: snapshot.max_us,
            };
        }

        if skip_stall_check {
            return WatchdogHealth::Healthy;
        }

        let mut lii = LASTINPUTINFO {
            cbSize: u32::try_from(std::mem::size_of::<LASTINPUTINFO>()).unwrap_or(8),
            dwTime: 0,
        };

        // SAFETY: `lii` is stack-allocated with `cbSize` set to `size_of::<LASTINPUTINFO>()`.
        let got_input_info = unsafe { GetLastInputInfo(&mut lii) }.as_bool();
        if !got_input_info {
            return WatchdogHealth::Healthy;
        }

        // Only treat an input-vs-hook delta as a hook stall when a physical alphanumeric
        // or space key is currently held down (mouse movement alone updates GetLastInputInfo).
        let key_held = (0x30..=0x5A).chain(std::iter::once(0x20)).any(|vk| {
            // SAFETY: `GetAsyncKeyState` is thread-safe and reads OS async key state.
            (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
        });

        if !key_held {
            return WatchdogHealth::Healthy;
        }

        self.evaluate(lii.dwTime, shared.last_event_tick_ms(), &snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_snapshot() -> MetricsSnapshot {
        MetricsSnapshot {
            observed: 100,
            injected_skipped: 0,
            dropped: 0,
            fixes_applied: 0,
            stale_aborted: 0,
            inject_failed: 0,
            p99_us: 25,
            max_us: 120,
            fail_open: false,
        }
    }

    #[test]
    fn watchdog_detects_stall_and_latency_breach() {
        let wd = Watchdog::default();

        assert_eq!(
            wd.evaluate(10_500, 10_000, &healthy_snapshot()),
            WatchdogHealth::Healthy
        );

        assert_eq!(
            wd.evaluate(15_000, 10_000, &healthy_snapshot()),
            WatchdogHealth::Stalled {
                idle_delta_ms: 5_000
            }
        );

        let mut slow = healthy_snapshot();
        slow.max_us = 5_200;
        assert_eq!(
            wd.evaluate(10_000, 10_000, &slow),
            WatchdogHealth::LatencyBreach { max_us: 5_200 }
        );

        let mut failed = healthy_snapshot();
        failed.fail_open = true;
        assert_eq!(
            wd.evaluate(10_000, 10_000, &failed),
            WatchdogHealth::FailOpen
        );
    }
}
