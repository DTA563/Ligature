//! Opt-in, strictly RAM-only session Ledger for Ligature.
//!
//! Off by default (`enabled = false`), bounded to [`MAX_LEDGER_ENTRIES`] (50)
//! items, never written to disk, SQLite, or log output, and immediately
//! cleared and zeroised when disabled or dropped.

use std::collections::VecDeque;
use std::sync::atomic::{compiler_fence, Ordering};

/// Maximum number of recent word-level decisions held in RAM.
pub const MAX_LEDGER_ENTRIES: usize = 50;

/// Kind of decision recorded in the RAM-only [`Ledger`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerKind {
    Fixed,
    Kept,
}

/// A single word-level decision summary held in RAM while the Ledger is enabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub id: u64,
    pub original: String,
    pub replacement: String,
    pub app_id: String,
    pub kind: LedgerKind,
    pub timestamp_label: String,
}

/// Opt-in RAM-only session Ledger (off by default, max 50 items).
#[derive(Debug)]
pub struct Ledger {
    enabled: bool,
    next_id: u64,
    entries: VecDeque<LedgerEntry>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self::new()
    }
}

impl Ledger {
    /// Creates a new disabled [`Ledger`] with zero entries.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            enabled: false,
            next_id: 1,
            entries: VecDeque::new(),
        }
    }

    /// Returns `true` when the user has opted into the RAM-only Ledger.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the Ledger. Disabling clears and overwrites all entries immediately.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.clear();
        }
    }

    /// Records a word-level summary if enabled; otherwise discards and overwrites inputs.
    pub fn record(
        &mut self,
        mut original: String,
        mut replacement: String,
        mut app_id: String,
        kind: LedgerKind,
        mut timestamp_label: String,
    ) -> Option<u64> {
        if !self.enabled {
            zeroize_string(&mut original);
            zeroize_string(&mut replacement);
            zeroize_string(&mut app_id);
            zeroize_string(&mut timestamp_label);
            return None;
        }

        if self.entries.len() >= MAX_LEDGER_ENTRIES {
            if let Some(mut evicted) = self.entries.pop_front() {
                clear_entry(&mut evicted);
            }
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push_back(LedgerEntry {
            id,
            original,
            replacement,
            app_id,
            kind,
            timestamp_label,
        });
        Some(id)
    }

    /// Returns recorded entries newest-first.
    #[must_use]
    pub fn entries(&self) -> Vec<LedgerEntry> {
        self.entries.iter().rev().cloned().collect()
    }

    /// Removes and returns an entry by `id`, if present.
    pub fn remove(&mut self, id: u64) -> Option<LedgerEntry> {
        let pos = self.entries.iter().position(|entry| entry.id == id)?;
        self.entries.remove(pos)
    }

    /// Clears and overwrites all strings held in the Ledger.
    pub fn clear(&mut self) {
        for mut entry in self.entries.drain(..) {
            clear_entry(&mut entry);
        }
    }
}

impl Drop for Ledger {
    fn drop(&mut self) {
        self.clear();
    }
}

fn clear_entry(entry: &mut LedgerEntry) {
    zeroize_string(&mut entry.original);
    zeroize_string(&mut entry.replacement);
    zeroize_string(&mut entry.app_id);
    zeroize_string(&mut entry.timestamp_label);
}

/// Overwrites an owned `String`'s UTF-8 buffer in-place using volatile writes before clearing its length.
pub(crate) fn zeroize_string(s: &mut String) {
    // SAFETY: `s.as_bytes_mut()` exposes valid initialized bytes; writing `0` maintains valid ASCII UTF-8
    // until `s.clear()` sets length to 0, and `write_volatile` prevents dead-store elimination.
    unsafe {
        let bytes = s.as_bytes_mut();
        for byte in bytes {
            std::ptr::write_volatile(byte, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
    s.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledger_is_disabled_by_default_and_ignores_records_until_enabled() {
        let mut ledger = Ledger::new();
        assert!(!ledger.is_enabled());
        assert_eq!(
            ledger.record(
                String::from("teh"),
                String::from("the"),
                String::from("notepad.exe"),
                LedgerKind::Fixed,
                String::from("just now"),
            ),
            None
        );
        assert!(ledger.entries().is_empty());
    }

    #[test]
    fn ledger_caps_at_50_and_clears_immediately_when_disabled() {
        let mut ledger = Ledger::new();
        ledger.set_enabled(true);
        for idx in 0..60_u64 {
            let id = ledger.record(
                format!("word{idx}"),
                format!("Word{idx}"),
                String::from("notepad.exe"),
                LedgerKind::Fixed,
                String::from("just now"),
            );
            assert!(id.is_some());
        }

        let entries = ledger.entries();
        assert_eq!(entries.len(), MAX_LEDGER_ENTRIES);
        assert_eq!(entries[0].original, "word59");
        assert_eq!(entries[MAX_LEDGER_ENTRIES - 1].original, "word10");

        ledger.set_enabled(false);
        assert!(!ledger.is_enabled());
        assert!(ledger.entries().is_empty());
    }
}
