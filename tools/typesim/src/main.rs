//! Deterministic key-sequence replay tool for `ke-core`.

use std::process::ExitCode;

use ke_core::{
    AppMode, ContextSnapshot, EditPlan, Engine, EngineDecision, KeyCode, KeyEvent, Modifiers,
};

struct Fixture {
    name: &'static str,
    ctx: ContextSnapshot,
    events: Vec<KeyEvent>,
    expected_final_text: &'static str,
}

fn key(code: KeyCode, seq: u64) -> KeyEvent {
    KeyEvent {
        key: code,
        modifiers: Modifiers::default(),
        seq,
    }
}

fn ctrl_key(ch: char, seq: u64) -> KeyEvent {
    KeyEvent {
        key: KeyCode::Char(ch),
        modifiers: Modifiers {
            ctrl: true,
            alt: false,
            win: false,
        },
        seq,
    }
}

fn apply_plan(doc: &mut String, plan: &EditPlan) {
    for _ in 0..plan.delete_n {
        doc.pop();
    }
    doc.push_str(&plan.insert_text);
}

fn replay(fixture: &Fixture) -> Result<String, String> {
    let mut engine = Engine::new();
    let mut doc = String::new();

    for event in &fixture.events {
        if !event.modifiers.any_shortcut() {
            match event.key {
                KeyCode::Char(ch) => doc.push(ch),
                KeyCode::Space => doc.push(' '),
                KeyCode::Backspace => {
                    doc.pop();
                }
                KeyCode::Enter => doc.push('\n'),
                KeyCode::Tab | KeyCode::Escape | KeyCode::Navigation | KeyCode::FocusLost => {}
            }
        }

        if let EngineDecision::Replace(plan) = engine.process_event(event, &fixture.ctx) {
            if plan.delete_n > doc.chars().count() {
                return Err(format!(
                    "{}: delete_n ({}) exceeded document length ({})",
                    fixture.name,
                    plan.delete_n,
                    doc.chars().count()
                ));
            }
            apply_plan(&mut doc, &plan);
        }
    }

    if doc != fixture.expected_final_text {
        return Err(format!(
            "{}: expected {:?}, got {:?}",
            fixture.name, fixture.expected_final_text, doc
        ));
    }

    Ok(doc)
}

fn word_events(word: &str, start_seq: &mut u64) -> Vec<KeyEvent> {
    let mut events = Vec::with_capacity(word.len() + 1);
    for ch in word.chars() {
        *start_seq += 1;
        events.push(key(KeyCode::Char(ch), *start_seq));
    }
    *start_seq += 1;
    events.push(key(KeyCode::Space, *start_seq));
    events
}

fn m0_and_m2_fixtures() -> Vec<Fixture> {
    let notepad = ContextSnapshot {
        app_id: String::from("notepad.exe"),
        mode: AppMode::Autocorrect,
        ..ContextSnapshot::default()
    };
    let password = ContextSnapshot {
        app_id: String::from("chrome.exe"),
        is_password: true,
        mode: AppMode::Autocorrect,
        ..ContextSnapshot::default()
    };

    let mut undo_learn_events = Vec::new();
    let mut seq = 0_u64;
    undo_learn_events.extend(word_events("teh", &mut seq));
    seq += 1;
    undo_learn_events.push(key(KeyCode::Backspace, seq));
    undo_learn_events.extend(word_events("teh", &mut seq));

    let mut pidgin_events = Vec::new();
    let mut pidgin_seq = 0_u64;
    pidgin_events.extend(word_events("abeg", &mut pidgin_seq));
    pidgin_events.extend(word_events("wahala", &mut pidgin_seq));

    vec![
        Fixture {
            name: "standalone_i_autocorrect",
            ctx: notepad.clone(),
            events: vec![
                key(KeyCode::Char('i'), 1),
                key(KeyCode::Space, 2),
                key(KeyCode::Char('a'), 3),
                key(KeyCode::Char('m'), 4),
                key(KeyCode::Space, 5),
            ],
            expected_final_text: "I am ",
        },
        Fixture {
            name: "standalone_i_backspace_undo",
            ctx: notepad.clone(),
            events: vec![
                key(KeyCode::Char('i'), 1),
                key(KeyCode::Space, 2),
                key(KeyCode::Backspace, 3),
            ],
            expected_final_text: "i ",
        },
        Fixture {
            name: "password_field_untouched",
            ctx: password,
            events: vec![key(KeyCode::Char('i'), 1), key(KeyCode::Space, 2)],
            expected_final_text: "i ",
        },
        Fixture {
            name: "shortcut_clears_buffer",
            ctx: notepad.clone(),
            events: vec![
                key(KeyCode::Char('i'), 1),
                ctrl_key('a', 2),
                key(KeyCode::Space, 3),
            ],
            expected_final_text: "i ",
        },
        Fixture {
            name: "teh_autocorrect",
            ctx: notepad.clone(),
            events: {
                let mut s = 0;
                word_events("teh", &mut s)
            },
            expected_final_text: "the ",
        },
        Fixture {
            name: "dont_autocorrect",
            ctx: notepad.clone(),
            events: {
                let mut s = 0;
                word_events("dont", &mut s)
            },
            expected_final_text: "don't ",
        },
        Fixture {
            name: "undo_teaches_session_never_correct",
            ctx: notepad.clone(),
            events: undo_learn_events,
            expected_final_text: "teh teh ",
        },
        Fixture {
            name: "nigerian_pidgin_untouched",
            ctx: notepad,
            events: pidgin_events,
            expected_final_text: "abeg wahala ",
        },
    ]
}

fn run_all() -> Result<usize, Vec<String>> {
    let fixtures = m0_and_m2_fixtures();
    let total = fixtures.len();
    let mut errors = Vec::new();

    for fixture in &fixtures {
        if let Err(err) = replay(fixture) {
            errors.push(err);
        }
    }

    if errors.is_empty() {
        Ok(total)
    } else {
        Err(errors)
    }
}

fn main() -> ExitCode {
    match run_all() {
        Ok(count) => {
            println!("typesim: all {count} fixtures passed");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for err in errors {
                eprintln!("typesim FAIL: {err}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_m0_fixtures_pass() {
        let result = run_all();
        assert!(result.is_ok(), "typesim failures: {:?}", result.err());
    }
}
