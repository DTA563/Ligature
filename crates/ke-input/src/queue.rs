//! Lock-free hook event queue, callback latency histogram, and fail-open state.
//!
//! All types in this module avoid heap allocations and blocking locks on the
//! callback path so `WH_KEYBOARD_LL` stays well under the 1 ms typical budget.

use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::time::Instant;

use crossbeam_queue::ArrayQueue;

/// Fixed capacity of the lock-free ring buffer between hook and engine threads.
pub const HOOK_QUEUE_CAPACITY: usize = 4096;

/// Win32 `LLKHF_INJECTED` bit (`0x10`) in `KBDLLHOOKSTRUCT.flags`.
pub const LLKHF_INJECTED_FLAG: u32 = 0x10;

/// Magic `dwExtraInfo` tag (`"LIGA"`) attached to Ligature `SendInput` batches.
pub const LIGATURE_EXTRA_INFO: usize = 0x4C49_4741;

/// Hard cap (5 ms) for a single `WH_KEYBOARD_LL` callback invocation.
pub const CALLBACK_HARD_CAP_NS: u64 = 5_000_000;

const HIST_BUCKETS: usize = 64;
const BUCKET_STEP_US: u64 = 25;
const FINE_BUCKETS: usize = 62; // 0..1550 us in 25 us steps

/// Snapshot modifier bitflags captured synchronously inside the hook callback.
pub const MOD_FLAG_SHIFT: u8 = 1 << 0;
pub const MOD_FLAG_LCTRL: u8 = 1 << 1;
pub const MOD_FLAG_RCTRL: u8 = 1 << 2;
pub const MOD_FLAG_LALT: u8 = 1 << 3;
pub const MOD_FLAG_RALT: u8 = 1 << 4;
pub const MOD_FLAG_WIN: u8 = 1 << 5;
pub const MOD_FLAG_CAPS: u8 = 1 << 6;
pub const MOD_FLAG_SNAPSHOTTED: u8 = 1 << 7;

/// Raw keyboard event copied out of `KBDLLHOOKSTRUCT` inside the hook callback.
///
/// Only transient key/scan metadata is copied into the lock-free queue; raw
/// events are never logged or persisted to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawKeyEvent {
    pub vk_code: u32,
    pub scan_code: u32,
    pub flags: u32,
    pub time_ms: u32,
    pub seq: u64,
    pub is_key_down: bool,
    pub mod_flags: u8,
}

/// Lock-free fixed-bucket latency histogram for hook callback timings.
#[derive(Debug)]
pub struct LatencyHistogram {
    buckets: [AtomicU64; HIST_BUCKETS],
    max_ns: AtomicU64,
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyHistogram {
    /// Creates a zeroed latency histogram without heap allocation.
    #[must_use]
    pub const fn new() -> Self {
        #[allow(clippy::declare_interior_mutable_const)]
        const ZERO: AtomicU64 = AtomicU64::new(0);
        Self {
            buckets: [ZERO; HIST_BUCKETS],
            max_ns: AtomicU64::new(0),
        }
    }

    /// Records a single callback duration in nanoseconds.
    pub fn record_ns(&self, ns: u64) {
        let us = ns / 1_000;
        let idx = if us < (FINE_BUCKETS as u64) * BUCKET_STEP_US {
            (us / BUCKET_STEP_US) as usize
        } else if ns < CALLBACK_HARD_CAP_NS {
            FINE_BUCKETS
        } else {
            HIST_BUCKETS - 1
        };

        self.buckets[idx].fetch_add(1, Ordering::Relaxed);
        self.max_ns.fetch_max(ns, Ordering::Relaxed);
    }

    /// Computes the approximate 99th-percentile latency in microseconds.
    #[must_use]
    pub fn p99_us(&self) -> u64 {
        let mut counts = [0_u64; HIST_BUCKETS];
        let mut total = 0_u64;
        for (slot, bucket) in counts.iter_mut().zip(&self.buckets) {
            let count = bucket.load(Ordering::Relaxed);
            *slot = count;
            total = total.saturating_add(count);
        }

        if total == 0 {
            return 0;
        }

        let target = total.saturating_mul(99).div_ceil(100).max(1);
        let max_us = self.max_us();
        let mut running = 0_u64;

        for (idx, count) in counts.iter().enumerate() {
            running = running.saturating_add(*count);
            if running >= target {
                let upper = if idx < FINE_BUCKETS {
                    ((idx as u64) + 1) * BUCKET_STEP_US
                } else if idx == FINE_BUCKETS {
                    CALLBACK_HARD_CAP_NS / 1_000
                } else {
                    max_us.max(CALLBACK_HARD_CAP_NS / 1_000)
                };
                return if max_us > 0 { upper.min(max_us) } else { upper };
            }
        }

        max_us
    }

    /// Returns the maximum observed callback duration in microseconds.
    #[must_use]
    pub fn max_us(&self) -> u64 {
        self.max_ns.load(Ordering::Relaxed) / 1_000
    }

    /// Resets all bucket counters and `max_ns` back to zero.
    pub fn reset(&self) {
        for bucket in &self.buckets {
            bucket.store(0, Ordering::Relaxed);
        }
        self.max_ns.store(0, Ordering::Relaxed);
    }
}

/// Aggregate-only telemetry snapshot; never carries characters, keys, or titles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MetricsSnapshot {
    pub observed: u64,
    pub injected_skipped: u64,
    pub dropped: u64,
    pub fixes_applied: u64,
    pub stale_aborted: u64,
    pub inject_failed: u64,
    pub p99_us: u64,
    pub max_us: u64,
    pub fail_open: bool,
}

impl fmt::Display for MetricsSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "observed={} injected_skipped={} dropped={} fixes_applied={} stale_aborted={} inject_failed={} p99_us={} max_us={} fail_open={}",
            self.observed,
            self.injected_skipped,
            self.dropped,
            self.fixes_applied,
            self.stale_aborted,
            self.inject_failed,
            self.p99_us,
            self.max_us,
            self.fail_open
        )
    }
}

/// Lock-free state shared between the Win32 hook thread, engine thread, and tray.
#[derive(Debug)]
pub struct HookSharedState {
    queue: ArrayQueue<RawKeyEvent>,
    fail_open: AtomicBool,
    pill_intercept_armed: AtomicBool,
    pill_alt_count: AtomicU8,
    swallow_tab_up: AtomicBool,
    swallow_esc_up: AtomicBool,
    swallow_digit_up: AtomicU32,
    next_seq: AtomicU64,
    observed: AtomicU64,
    injected_skipped: AtomicU64,
    dropped: AtomicU64,
    fixes_applied: AtomicU64,
    stale_aborted: AtomicU64,
    inject_failed: AtomicU64,
    last_event_tick_ms: AtomicU32,
    latency: LatencyHistogram,
}

impl Default for HookSharedState {
    fn default() -> Self {
        Self::new()
    }
}

impl HookSharedState {
    /// Allocates the bounded lock-free queue once up front.
    #[must_use]
    pub fn new() -> Self {
        Self {
            queue: ArrayQueue::new(HOOK_QUEUE_CAPACITY),
            fail_open: AtomicBool::new(false),
            pill_intercept_armed: AtomicBool::new(false),
            pill_alt_count: AtomicU8::new(0),
            swallow_tab_up: AtomicBool::new(false),
            swallow_esc_up: AtomicBool::new(false),
            swallow_digit_up: AtomicU32::new(0),
            next_seq: AtomicU64::new(0),
            observed: AtomicU64::new(0),
            injected_skipped: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            fixes_applied: AtomicU64::new(0),
            stale_aborted: AtomicU64::new(0),
            inject_failed: AtomicU64::new(0),
            last_event_tick_ms: AtomicU32::new(0),
            latency: LatencyHistogram::new(),
        }
    }

    /// Clears transient queue/fail-open/latency state before (re)starting the hook.
    pub fn reset_for_start(&self, now_tick_ms: u32) {
        while self.queue.pop().is_some() {}
        self.fail_open.store(false, Ordering::Release);
        self.pill_intercept_armed.store(false, Ordering::Release);
        self.pill_alt_count.store(0, Ordering::Release);
        self.swallow_tab_up.store(false, Ordering::Release);
        self.swallow_esc_up.store(false, Ordering::Release);
        self.swallow_digit_up.store(0, Ordering::Release);
        self.last_event_tick_ms
            .store(now_tick_ms, Ordering::Relaxed);
        self.latency.reset();
    }

    /// Returns `true` when fail-open has been triggered.
    #[must_use]
    pub fn is_fail_open(&self) -> bool {
        self.fail_open.load(Ordering::Acquire)
    }

    /// Trips fail-open so future callbacks exit immediately without intervention.
    pub fn trip_fail_open(&self) {
        self.fail_open.store(true, Ordering::Release);
        self.pill_intercept_armed.store(false, Ordering::Release);
        self.pill_alt_count.store(0, Ordering::Release);
        self.swallow_tab_up.store(false, Ordering::Release);
        self.swallow_esc_up.store(false, Ordering::Release);
        self.swallow_digit_up.store(0, Ordering::Release);
    }

    /// Sets how many alternative chips (0..=2) are available for `Ctrl+2`/`Ctrl+3`.
    pub fn set_pill_alt_count(&self, count: u8) {
        self.pill_alt_count.store(count, Ordering::Release);
    }

    /// Returns how many alternative chips (0..=2) are currently available.
    #[must_use]
    pub fn pill_alt_count(&self) -> u8 {
        self.pill_alt_count.load(Ordering::Acquire)
    }

    /// Stores the VK code (`0x32`/`0x33`) whose matching key-up should be swallowed.
    pub fn arm_swallow_digit_up(&self, vk: u32) {
        self.swallow_digit_up.store(vk, Ordering::Release);
    }

    /// Returns `true` and clears the flag if `vk` matches the pending swallowed digit key-up.
    #[must_use]
    pub fn consume_swallow_digit_up(&self, vk: u32) -> bool {
        let prev = self.swallow_digit_up.load(Ordering::Acquire);
        if prev != 0 && prev == vk {
            self.swallow_digit_up
                .compare_exchange(prev, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        } else {
            false
        }
    }

    /// Arms or disarms single-shot `Tab`/`Esc` interception while the Pill is visible.
    pub fn set_pill_intercept_armed(&self, armed: bool) {
        self.pill_intercept_armed.store(armed, Ordering::Release);
    }

    /// Returns `true` when a visible Pill wants to intercept unmodified `Tab` or `Esc`.
    #[must_use]
    pub fn is_pill_intercept_armed(&self) -> bool {
        self.pill_intercept_armed.load(Ordering::Acquire)
    }

    /// Atomically attempts to claim the armed Pill intercept on the hook thread.
    #[must_use]
    pub fn take_pill_intercept_armed(&self) -> bool {
        self.pill_intercept_armed.swap(false, Ordering::AcqRel)
    }

    /// Marks the matching `VK_TAB` key-up to be swallowed.
    pub fn arm_swallow_tab_up(&self) {
        self.swallow_tab_up.store(true, Ordering::Release);
    }

    /// Returns `true` and clears the flag if a swallowed `VK_TAB` key-up is pending.
    #[must_use]
    pub fn consume_swallow_tab_up(&self) -> bool {
        self.swallow_tab_up.swap(false, Ordering::AcqRel)
    }

    /// Marks the matching `VK_ESCAPE` key-up to be swallowed.
    pub fn arm_swallow_esc_up(&self) {
        self.swallow_esc_up.store(true, Ordering::Release);
    }

    /// Returns `true` and clears the flag if a swallowed `VK_ESCAPE` key-up is pending.
    #[must_use]
    pub fn consume_swallow_esc_up(&self) -> bool {
        self.swallow_esc_up.swap(false, Ordering::AcqRel)
    }

    /// Pops the next queued raw key event on the engine thread.
    #[must_use]
    pub fn pop(&self) -> Option<RawKeyEvent> {
        self.queue.pop()
    }

    /// Returns the latest sequence number assigned by the hook callback.
    #[must_use]
    pub fn latest_seq(&self) -> u64 {
        self.next_seq.load(Ordering::Acquire)
    }

    /// Records a successfully injected replacement batch.
    pub fn record_fix_applied(&self) {
        self.fixes_applied.fetch_add(1, Ordering::Relaxed);
    }

    /// Records an edit aborted due to a newer keystroke or focus change.
    pub fn record_stale_aborted(&self) {
        self.stale_aborted.fetch_add(1, Ordering::Relaxed);
    }

    /// Records a failed or partial `SendInput` batch.
    pub fn record_inject_failed(&self) {
        self.inject_failed.fetch_add(1, Ordering::Relaxed);
    }

    /// Returns the Win32 tick count (`ms`) of the most recent physical key event.
    #[must_use]
    pub fn last_event_tick_ms(&self) -> u32 {
        self.last_event_tick_ms.load(Ordering::Relaxed)
    }

    /// Returns an aggregate-only snapshot of hook counters and callback latency.
    #[must_use]
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            observed: self.observed.load(Ordering::Relaxed),
            injected_skipped: self.injected_skipped.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
            fixes_applied: self.fixes_applied.load(Ordering::Relaxed),
            stale_aborted: self.stale_aborted.load(Ordering::Relaxed),
            inject_failed: self.inject_failed.load(Ordering::Relaxed),
            p99_us: self.latency.p99_us(),
            max_us: self.latency.max_us(),
            fail_open: self.is_fail_open(),
        }
    }
}

/// Processes one `WH_KEYBOARD_LL` event without allocating, blocking, or unwinding.
pub fn handle_raw_hook_event(
    shared: &HookSharedState,
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time_ms: u32,
    is_key_down: bool,
) {
    handle_raw_hook_event_with(
        shared,
        vk_code,
        scan_code,
        flags,
        time_ms,
        is_key_down,
        0,
        || {},
    );
}

/// Processes one `WH_KEYBOARD_LL` event along with hook-time modifier snapshot bits.
pub fn handle_raw_hook_event_with_mods(
    shared: &HookSharedState,
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time_ms: u32,
    is_key_down: bool,
    mod_flags: u8,
) {
    handle_raw_hook_event_with(
        shared,
        vk_code,
        scan_code,
        flags,
        time_ms,
        is_key_down,
        mod_flags,
        || {},
    );
}

#[allow(clippy::too_many_arguments)]
fn handle_raw_hook_event_with<F>(
    shared: &HookSharedState,
    vk_code: u32,
    scan_code: u32,
    flags: u32,
    time_ms: u32,
    is_key_down: bool,
    mod_flags: u8,
    hook_probe: F,
) where
    F: FnOnce(),
{
    let result = catch_unwind(AssertUnwindSafe(|| {
        let start = Instant::now();

        if shared.is_fail_open() {
            return;
        }

        hook_probe();

        if (flags & LLKHF_INJECTED_FLAG) != 0 {
            shared.injected_skipped.fetch_add(1, Ordering::Relaxed);
            return;
        }

        shared.last_event_tick_ms.store(time_ms, Ordering::Relaxed);

        if !is_key_down {
            return;
        }

        let seq = shared.next_seq.fetch_add(1, Ordering::Relaxed) + 1;
        let raw = RawKeyEvent {
            vk_code,
            scan_code,
            flags,
            time_ms,
            seq,
            is_key_down,
            mod_flags,
        };

        if shared.queue.push(raw).is_ok() {
            shared.observed.fetch_add(1, Ordering::Relaxed);
        } else {
            shared.dropped.fetch_add(1, Ordering::Relaxed);
            shared.trip_fail_open();
        }

        let elapsed_ns = u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        shared.latency.record_ns(elapsed_ns);
    }));

    if result.is_err() {
        shared.trip_fail_open();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn stress_10k_events_p99_under_1ms() {
        let shared = Arc::new(HookSharedState::new());
        let consumer_state = Arc::clone(&shared);
        let ready = Arc::new(AtomicBool::new(false));
        let consumer_ready = Arc::clone(&ready);
        let done = Arc::new(AtomicBool::new(false));
        let consumer_done = Arc::clone(&done);

        let consumer = thread::spawn(move || {
            consumer_ready.store(true, Ordering::Release);
            let mut drained = 0_u64;
            loop {
                if consumer_state.pop().is_some() {
                    drained += 1;
                } else if consumer_done.load(Ordering::Acquire) {
                    while consumer_state.pop().is_some() {
                        drained += 1;
                    }
                    break;
                } else {
                    thread::yield_now();
                }
            }
            drained
        });

        while !ready.load(Ordering::Acquire) {
            thread::yield_now();
        }

        for idx in 0_u32..10_000 {
            while shared.queue.len() >= HOOK_QUEUE_CAPACITY / 2 {
                thread::yield_now();
            }
            handle_raw_hook_event(&shared, 0x41 + (idx % 26), 0x1E, 0, idx, true);
        }

        done.store(true, Ordering::Release);
        let drained = consumer.join().unwrap_or(0);
        let snap = shared.snapshot();

        assert_eq!(snap.observed, 10_000);
        assert_eq!(drained, 10_000);
        assert_eq!(snap.dropped, 0);
        assert!(!snap.fail_open);
        assert!(
            snap.p99_us < 1_000,
            "expected callback p99 < 1000 us, got {} us",
            snap.p99_us
        );
    }

    #[test]
    fn queue_overflow_records_drops_and_trips_fail_open() {
        let shared = HookSharedState::new();
        for idx in 0..=(HOOK_QUEUE_CAPACITY + 16) {
            handle_raw_hook_event(&shared, 0x41, 0x1E, 0, idx as u32, true);
        }

        let snap = shared.snapshot();
        assert_eq!(snap.observed as usize, HOOK_QUEUE_CAPACITY);
        assert_eq!(snap.dropped, 1);
        assert!(snap.fail_open);
    }

    #[test]
    fn injected_events_are_skipped() {
        let shared = HookSharedState::new();
        for idx in 0..10_u32 {
            handle_raw_hook_event(&shared, 0x41, 0x1E, LLKHF_INJECTED_FLAG, idx, true);
        }

        let snap = shared.snapshot();
        assert_eq!(snap.observed, 0);
        assert_eq!(snap.injected_skipped, 10);
        assert!(shared.pop().is_none());
    }

    #[test]
    fn reset_for_start_clears_latency_breach_state() {
        let shared = HookSharedState::new();
        shared.latency.record_ns(CALLBACK_HARD_CAP_NS + 100_000);
        shared.trip_fail_open();
        assert!(shared.snapshot().max_us >= CALLBACK_HARD_CAP_NS / 1_000);

        shared.reset_for_start(42);
        let snap = shared.snapshot();
        assert!(!snap.fail_open);
        assert_eq!(snap.max_us, 0);
        assert_eq!(snap.p99_us, 0);
    }

    #[test]
    fn panic_in_callback_is_caught_and_trips_fail_open() {
        let shared = HookSharedState::new();
        handle_raw_hook_event_with(&shared, 0x41, 0x1E, 0, 1, true, 0, || {
            panic!("simulated hook fault");
        });

        assert!(shared.is_fail_open());
        assert_eq!(shared.snapshot().observed, 0);
    }

    #[test]
    fn pill_intercept_atomics_reset_on_fail_open_and_restart() {
        let shared = HookSharedState::new();
        shared.set_pill_intercept_armed(true);
        shared.set_pill_alt_count(2);
        shared.arm_swallow_tab_up();
        shared.arm_swallow_esc_up();
        shared.arm_swallow_digit_up(0x32);
        assert!(shared.is_pill_intercept_armed());
        assert_eq!(shared.pill_alt_count(), 2);

        shared.trip_fail_open();
        assert!(!shared.is_pill_intercept_armed());
        assert_eq!(shared.pill_alt_count(), 0);
        assert!(!shared.consume_swallow_tab_up());
        assert!(!shared.consume_swallow_esc_up());
        assert!(!shared.consume_swallow_digit_up(0x32));

        shared.reset_for_start(10);
        shared.set_pill_intercept_armed(true);
        assert!(shared.take_pill_intercept_armed());
        assert!(!shared.take_pill_intercept_armed());
        shared.arm_swallow_digit_up(0x33);
        assert!(!shared.consume_swallow_digit_up(0x32));
        assert!(shared.consume_swallow_digit_up(0x33));
        assert!(!shared.consume_swallow_digit_up(0x33));
    }

    #[test]
    fn metrics_display_contains_counts_only() {
        let snap = MetricsSnapshot {
            observed: 42,
            injected_skipped: 3,
            dropped: 0,
            fixes_applied: 5,
            stale_aborted: 1,
            inject_failed: 0,
            p99_us: 15,
            max_us: 80,
            fail_open: false,
        };
        let rendered = snap.to_string();
        assert_eq!(
            rendered,
            "observed=42 injected_skipped=3 dropped=0 fixes_applied=5 stale_aborted=1 inject_failed=0 p99_us=15 max_us=80 fail_open=false"
        );
    }
}
