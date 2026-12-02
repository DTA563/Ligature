//! Input backend traits and platform boundary for Ligature.
//!
//! M0 defines the OS-agnostic [`InputBackend`] trait and [`MockInputBackend`]
//! test double. M1/M2 populate the [`windows`] module with the dedicated
//! `WH_KEYBOARD_LL` hook thread, lock-free queue, `SendInput` batch injector,
//! and off-hot-path UI Automation context thread.

pub mod caret;
pub mod inject;
pub mod policy;
pub mod queue;

#[cfg(windows)]
pub mod windows;

use std::collections::VecDeque;
use std::fmt;

use ke_core::{ContextSnapshot, EditPlan, KeyEvent};

/// Errors returned by an [`InputBackend`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    /// Injection sent fewer input events than requested; caller should fail open.
    PartialInjection { expected: usize, sent: usize },
    /// A newer physical key arrived before the edit could be injected.
    StaleSequence { expected: u64, latest: u64 },
    /// Foreground window focus changed before injection.
    FocusChanged,
    /// Underlying backend is unavailable or unhooked.
    BackendUnavailable(String),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PartialInjection { expected, sent } => {
                write!(
                    f,
                    "partial SendInput injection: sent {sent} of {expected} events"
                )
            }
            Self::StaleSequence { expected, latest } => {
                write!(
                    f,
                    "aborted stale injection (expected seq {expected}, latest seq {latest})"
                )
            }
            Self::FocusChanged => write!(f, "aborted injection due to foreground focus change"),
            Self::BackendUnavailable(reason) => write!(f, "input backend unavailable: {reason}"),
        }
    }
}

impl std::error::Error for InputError {}

/// Abstraction over OS keyboard observation, edit injection, and context queries.
pub trait InputBackend {
    /// Pops the next queued keyboard event, if any.
    fn next_event(&mut self) -> Option<KeyEvent>;

    /// Injects an atomic replacement batch into the focused application.
    fn inject(&mut self, plan: &EditPlan) -> Result<(), InputError>;

    /// Returns the latest foreground application/control context snapshot.
    fn context(&self) -> ContextSnapshot;
}

/// Deterministic in-memory [`InputBackend`] used in unit and integration tests.
#[derive(Debug, Default)]
pub struct MockInputBackend {
    events: VecDeque<KeyEvent>,
    injected: Vec<EditPlan>,
    ctx: ContextSnapshot,
}

impl MockInputBackend {
    /// Creates a mock backend with an initial [`ContextSnapshot`].
    #[must_use]
    pub fn new(ctx: ContextSnapshot) -> Self {
        Self {
            events: VecDeque::new(),
            injected: Vec::new(),
            ctx,
        }
    }

    /// Enqueues a synthetic key event.
    pub fn push_event(&mut self, event: KeyEvent) {
        self.events.push_back(event);
    }

    /// Returns all edit plans injected so far.
    #[must_use]
    pub fn injected_plans(&self) -> &[EditPlan] {
        &self.injected
    }
}

impl InputBackend for MockInputBackend {
    fn next_event(&mut self) -> Option<KeyEvent> {
        self.events.pop_front()
    }

    fn inject(&mut self, plan: &EditPlan) -> Result<(), InputError> {
        self.injected.push(plan.clone());
        Ok(())
    }

    fn context(&self) -> ContextSnapshot {
        self.ctx.clone()
    }
}

/// Non-Windows placeholder module.
#[cfg(not(windows))]
pub mod windows {}

#[cfg(test)]
mod tests {
    use super::*;
    use ke_core::{AppMode, Engine, EngineDecision, KeyCode, Modifiers};

    #[test]
    fn mock_backend_round_trip() {
        let ctx = ContextSnapshot {
            app_id: String::from("notepad.exe"),
            mode: AppMode::Autocorrect,
            ..ContextSnapshot::default()
        };
        let mut backend = MockInputBackend::new(ctx);
        backend.push_event(KeyEvent {
            key: KeyCode::Char('i'),
            modifiers: Modifiers::default(),
            seq: 1,
        });
        backend.push_event(KeyEvent {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
            seq: 2,
        });

        let mut engine = Engine::new();
        while let Some(ev) = backend.next_event() {
            let current_ctx = backend.context();
            if let EngineDecision::Replace(plan) = engine.process_event(&ev, &current_ctx) {
                let res = backend.inject(&plan);
                assert!(res.is_ok());
            }
        }

        assert_eq!(
            backend.injected_plans(),
            &[EditPlan {
                delete_n: 2,
                insert_text: String::from("I "),
            }]
        );
    }
}
