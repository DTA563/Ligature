//! Deterministic key-sequence replay tool and M3 precision gate for `ke-core`.

use std::process::ExitCode;

use ke_core::{
    AppMode, ContextSnapshot, EditPlan, Engine, EngineConfig, EngineDecision, KeyCode, KeyEvent,
    Modifiers, SnippetDef,
};

struct Fixture {
    name: &'static str,
    config: EngineConfig,
    snippets: Vec<SnippetDef>,
    clipboard: Option<&'static str>,
    ctx: ContextSnapshot,
    events: Vec<KeyEvent>,
    expected_final_text: &'static str,
    is_false_positive_guard: bool,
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

fn text_events(text: &str) -> Vec<KeyEvent> {
    text.chars()
        .enumerate()
        .map(|(idx, ch)| {
            let code = match ch {
                ' ' => KeyCode::Space,
                '\n' => KeyCode::Enter,
                other => KeyCode::Char(other),
            };
            key(code, idx as u64 + 1)
        })
        .collect()
}

fn apply_plan(doc: &mut String, plan: &EditPlan) {
    for _ in 0..plan.delete_n {
        doc.pop();
    }
    doc.push_str(&plan.insert_text);
}

fn replay(fixture: &Fixture) -> Result<String, String> {
    let mut engine = Engine::with_config(fixture.config);
    engine.set_clock_context(String::from("2026-12-02"), String::from("00:50"));
    engine.set_clipboard_for_trigger(fixture.clipboard.map(str::to_string));
    for snippet in &fixture.snippets {
        engine.upsert_snippet(snippet.clone());
    }

    let mut doc = String::new();
    let mut edits_count = 0_usize;

    for event in &fixture.events {
        if !event.modifiers.any_shortcut() {
            match event.key {
                KeyCode::Char(ch) => doc.push(ch),
                KeyCode::Space => doc.push(' '),
                KeyCode::Backspace => {
                    doc.pop();
                }
                KeyCode::Enter => doc.push('\n'),
                KeyCode::Tab
                | KeyCode::Escape
                | KeyCode::Navigation
                | KeyCode::PickSuggestion(_)
                | KeyCode::FocusLost => {}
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
            edits_count += 1;
            apply_plan(&mut doc, &plan);
        }
    }

    if fixture.is_false_positive_guard && edits_count > 0 {
        return Err(format!(
            "{}: false positive triggered ({edits_count} unexpected edits), got {:?}",
            fixture.name, doc
        ));
    }

    if doc != fixture.expected_final_text {
        return Err(format!(
            "{}: expected {:?}, got {:?}",
            fixture.name, fixture.expected_final_text, doc
        ));
    }

    Ok(doc)
}

fn default_fixture(
    name: &'static str,
    ctx: ContextSnapshot,
    events: Vec<KeyEvent>,
    expected_final_text: &'static str,
) -> Fixture {
    Fixture {
        name,
        config: EngineConfig::default(),
        snippets: Vec::new(),
        clipboard: None,
        ctx,
        events,
        expected_final_text,
        is_false_positive_guard: false,
    }
}

fn all_fixtures() -> Vec<Fixture> {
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

    let mut undo_learn_events = text_events("teh ");
    let next_seq = undo_learn_events.len() as u64 + 1;
    undo_learn_events.push(key(KeyCode::Backspace, next_seq));
    for (idx, mut ev) in text_events("teh ").into_iter().enumerate() {
        ev.seq = next_seq + idx as u64 + 1;
        undo_learn_events.push(ev);
    }

    let mut fixtures = vec![
        default_fixture(
            "standalone_i_autocorrect",
            notepad.clone(),
            text_events("i am "),
            "I am ",
        ),
        default_fixture(
            "standalone_i_backspace_undo",
            notepad.clone(),
            vec![
                key(KeyCode::Char('i'), 1),
                key(KeyCode::Space, 2),
                key(KeyCode::Backspace, 3),
            ],
            "i ",
        ),
        default_fixture(
            "password_field_untouched",
            password.clone(),
            text_events("i "),
            "i ",
        ),
        default_fixture(
            "shortcut_clears_buffer",
            notepad.clone(),
            vec![
                key(KeyCode::Char('i'), 1),
                ctrl_key('a', 2),
                key(KeyCode::Space, 3),
            ],
            "i ",
        ),
        default_fixture(
            "teh_autocorrect",
            notepad.clone(),
            text_events("teh "),
            "the ",
        ),
        default_fixture(
            "dont_autocorrect",
            notepad.clone(),
            text_events("dont "),
            "don't ",
        ),
        default_fixture(
            "undo_teaches_session_never_correct",
            notepad.clone(),
            undo_learn_events,
            "teh teh ",
        ),
        Fixture {
            is_false_positive_guard: true,
            ..default_fixture(
                "nigerian_pidgin_untouched",
                notepad.clone(),
                text_events("abeg wahala "),
                "abeg wahala ",
            )
        },
    ];

    // M3 SymSpell 15-typo recall corpus.
    let typo_pairs = [
        ("typo_teh", "teh ", "the "),
        ("typo_taht", "taht ", "that "),
        ("typo_recieve", "recieve ", "receive "),
        ("typo_definately", "definately ", "definitely "),
        ("typo_seperate", "seperate ", "separate "),
        ("typo_occured", "occured ", "occurred "),
        ("typo_becuase", "becuase ", "because "),
        ("typo_wiht", "wiht ", "with "),
        ("typo_adn", "adn ", "and "),
        ("typo_thier", "thier ", "their "),
        ("typo_freind", "freind ", "friend "),
        ("typo_untill", "untill ", "until "),
        ("typo_woudl", "woudl ", "would "),
        ("typo_beleive", "beleive ", "believe "),
        ("typo_tommorrow", "tommorrow ", "tomorrow "),
    ];
    for (name, input, expected) in typo_pairs {
        fixtures.push(default_fixture(
            name,
            notepad.clone(),
            text_events(input),
            expected,
        ));
    }

    // M3 casing, contractions, snippets, diacritics, and double-space-period.
    fixtures.push(default_fixture(
        "sentence_start_capitalisation",
        notepad.clone(),
        text_events("hello. world "),
        "hello. World ",
    ));
    fixtures.push(default_fixture(
        "capslock_accident_fix",
        notepad.clone(),
        text_events("tODAY "),
        "Today ",
    ));
    fixtures.push(default_fixture(
        "contractions_corpus",
        notepad.clone(),
        text_events("dont cant im "),
        "don't can't I'm ",
    ));
    fixtures.push(Fixture {
        name: "snippet_expansion",
        config: EngineConfig::default(),
        snippets: vec![SnippetDef {
            trigger: String::from("omw"),
            body: String::from("On my way!"),
            allow_vars: false,
        }],
        clipboard: None,
        ctx: notepad.clone(),
        events: text_events("omw "),
        expected_final_text: "On my way! ",
        is_false_positive_guard: false,
    });
    fixtures.push(Fixture {
        name: "snippet_clipboard_blocked_in_password",
        config: EngineConfig::default(),
        snippets: vec![SnippetDef {
            trigger: String::from("tok"),
            body: String::from("{clipboard}"),
            allow_vars: true,
        }],
        clipboard: Some("super-secret"),
        ctx: password,
        events: text_events("tok "),
        expected_final_text: "tok ",
        is_false_positive_guard: true,
    });
    fixtures.push(Fixture {
        name: "yoruba_diacritics_helper",
        config: EngineConfig {
            diacritics_helper: true,
            ..EngineConfig::default()
        },
        snippets: Vec::new(),
        clipboard: None,
        ctx: notepad.clone(),
        events: text_events("o. s. "),
        expected_final_text: "ọ ṣ ",
        is_false_positive_guard: false,
    });

    // False-positive precision gate: Nigerian English, Pidgin, names, code, URLs, paths.
    let fp_inputs = [
        (
            "fp_nigerian_english_and_pidgin",
            "abeg wahala oga sha sef wetin jollof danfo Adebayo Chinedu Lagos ",
        ),
        (
            "fp_code_urls_emails_paths",
            "camelCase snake_case v2 https://ligature.app david@example.com C:\\Users\\david ",
        ),
        (
            "fp_valid_english_inflections",
            "honestly currently areas improved complaints disappointing spelling punctuation suggesting ",
        ),
        (
            "fp_ambiguous_nouns_and_semicolon_clause",
            "may march august windows it; then ",
        ),
    ];
    for (name, input) in fp_inputs {
        fixtures.push(Fixture {
            is_false_positive_guard: true,
            ..default_fixture(name, notepad.clone(), text_events(input), input)
        });
    }

    // Phase 1+2+3 real-world typo, punctuation, contraction, and capitalisation fixtures.
    fixtures.push(default_fixture(
        "typo_tryong_context",
        notepad.clone(),
        text_events("i am tryong "),
        "I am trying ",
    ));
    fixtures.push(default_fixture(
        "typo_ine_context",
        notepad.clone(),
        text_events("just ine of "),
        "just one of ",
    ));
    fixtures.push(default_fixture(
        "typo_spelllings_bounce",
        notepad.clone(),
        text_events("bad spelllings "),
        "bad spellings ",
    ));
    fixtures.push(default_fixture(
        "typo_disapointing_double",
        notepad.clone(),
        text_events("still disapointing "),
        "still disappointing ",
    ));
    fixtures.push(Fixture {
        config: EngineConfig {
            diacritics_helper: true,
            ..EngineConfig::default()
        },
        ..default_fixture(
            "singular_i_and_periods_with_diacritics",
            notepad.clone(),
            text_events("yes i. next i, i? i! i'm i've i'll i'd complaints. chrome. "),
            "yes I. Next I, I? I! I'm I've I'll I'd complaints. Chrome. ",
        )
    });
    fixtures.push(default_fixture(
        "semicolon_contractions",
        notepad.clone(),
        text_events("don;t it;s i;m can;t let;s "),
        "don't it's I'm can't let's ",
    ));
    fixtures.push(default_fixture(
        "expanded_contractions",
        notepad.clone(),
        text_events("thats whats heres theres wheres whos hows youve theyve hadnt wouldve "),
        "that's what's here's there's where's who's how's you've they've hadn't would've ",
    ));
    fixtures.push(default_fixture(
        "contextual_lets",
        notepad.clone(),
        text_events("so lets go and he lets me "),
        "so let's go and he lets me ",
    ));
    fixtures.push(default_fixture(
        "sentence_cap_after_autocorrect",
        notepad.clone(),
        text_events("i dont. hello "),
        "I don't. Hello ",
    ));
    fixtures.push(default_fixture(
        "newline_capitalisation",
        notepad.clone(),
        text_events("first line\nsecond line "),
        "first line\nSecond line ",
    ));
    fixtures.push(default_fixture(
        "canonical_proper_nouns",
        notepad.clone(),
        text_events("monday january nigeria lagos english "),
        "Monday January Nigeria Lagos English ",
    ));
    fixtures.push(default_fixture(
        "double_word_collapse",
        notepad.clone(),
        text_events("the the and and that that "),
        "the and that that ",
    ));
    fixtures.push(default_fixture(
        "typographic_symbols_and_cli_flag_guard",
        notepad.clone(),
        text_events("a -- b -> c <- d <-> e => f --help "),
        "a — b → c ← d ↔ e ⇒ f --help ",
    ));
    fixtures.push(Fixture {
        is_false_positive_guard: true,
        ..default_fixture(
            "en_gb_commonwealth_spellings",
            notepad.clone(),
            text_events("colour behaviour organise centre "),
            "colour behaviour organise centre ",
        )
    });
    fixtures.push(default_fixture(
        "unambiguous_split_words",
        notepad.clone(),
        text_events("alot thankyou atleast incase "),
        "a lot thank you at least in case ",
    ));
    fixtures.push(default_fixture(
        "contextual_word_fixes_and_guards",
        notepad.clone(),
        text_events("better then should of away form better, then a different form "),
        "better than should have away from better, then a different form ",
    ));
    fixtures.push(default_fixture(
        "ellipsis_and_smart_punctuation",
        notepad.clone(),
        text_events("wait... ok.. "),
        "wait… Ok.. ",
    ));

    fixtures
}

struct Summary {
    total: usize,
    typo_total: usize,
    typo_passed: usize,
    false_positives: usize,
}

fn run_all() -> Result<Summary, Vec<String>> {
    let fixtures = all_fixtures();
    let total = fixtures.len();
    let mut typo_total = 0_usize;
    let mut typo_passed = 0_usize;
    let mut false_positives = 0_usize;
    let mut errors = Vec::new();

    for fixture in &fixtures {
        let is_typo = fixture.name.starts_with("typo_");
        if is_typo {
            typo_total += 1;
        }
        match replay(fixture) {
            Ok(_) => {
                if is_typo {
                    typo_passed += 1;
                }
            }
            Err(err) => {
                if fixture.is_false_positive_guard {
                    false_positives += 1;
                }
                errors.push(err);
            }
        }
    }

    if errors.is_empty() {
        Ok(Summary {
            total,
            typo_total,
            typo_passed,
            false_positives,
        })
    } else {
        Err(errors)
    }
}

fn main() -> ExitCode {
    match run_all() {
        Ok(summary) => {
            let recall_pct = (summary.typo_passed * 100)
                .checked_div(summary.typo_total)
                .unwrap_or(100);
            println!(
                "typesim: all {} fixtures passed (typo_recall={recall_pct}%, false_positives={})",
                summary.total, summary.false_positives
            );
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
    fn all_m0_m2_m3_fixtures_pass() {
        let result = run_all();
        assert!(result.is_ok(), "typesim failures: {:?}", result.err());
    }
}
