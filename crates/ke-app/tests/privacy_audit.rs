//! Automated privacy, offline, and release-trust audit for Ligature (`ke-app`).
//!
//! Verifies zero disk writes while typing, RAM-only buffer/Ledger invariants,
//! static security guardrails across manifests/configs/input code, and
//! consistency of user-facing trust documentation.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ke_app::ipc::{AppController, AppModeDto};
use ke_core::{
    AppMode, ContextSnapshot, Engine, EngineDecision, KeyCode, KeyEvent, Modifiers, SnippetDef,
    MAX_BUFFER_CHARS,
};
use ke_store::SqliteStore;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn create(prefix: &str) -> Self {
        let nanos = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_nanos(),
            Err(err) => panic!("system clock before UNIX_EPOCH: {err}"),
        };
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        if let Err(err) = fs::create_dir_all(&path) {
            panic!("failed to create temp dir {}: {err}", path.display());
        }
        Self { path }
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn read_text(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => panic!("failed to read {}: {err}", path.display()),
    }
}

fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest_dir.parent().and_then(Path::parent) {
        Some(root) => root.to_path_buf(),
        None => panic!(
            "failed to resolve workspace root from {}",
            manifest_dir.display()
        ),
    }
}

fn snapshot_dir_bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, current: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        let entries = match fs::read_dir(current) {
            Ok(entries) => entries,
            Err(err) => panic!("failed to read dir {}: {err}", current.display()),
        };
        for entry_res in entries {
            let entry = match entry_res {
                Ok(entry) => entry,
                Err(err) => panic!("failed to inspect entry in {}: {err}", current.display()),
            };
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = match path.strip_prefix(base) {
                    Ok(rel) => rel.to_path_buf(),
                    Err(err) => panic!("strip_prefix failed for {}: {err}", path.display()),
                };
                let bytes = match fs::read(&path) {
                    Ok(bytes) => bytes,
                    Err(err) => panic!("failed to read file {}: {err}", path.display()),
                };
                out.insert(rel, bytes);
            }
        }
    }

    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    files
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => panic!("failed to read dir {}: {err}", dir.display()),
    };
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(err) => panic!("failed to inspect entry in {}: {err}", dir.display()),
        };
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn type_test_field_sequence(ctrl: &mut AppController, text: &str) {
    for ch in text.chars() {
        let key = ch.to_string();
        let _ = ctrl.eval_test_field_event(&key, Some(AppModeDto::Autocorrect));
    }
}

fn run_realistic_typing_batch(ctrl: &mut AppController, typo_word: &str, expected_undo: &str) {
    // 1. Typo fixed + Backspace undo
    type_test_field_sequence(ctrl, typo_word);
    let undo = ctrl.eval_test_field_event("Backspace", Some(AppModeDto::Autocorrect));
    assert_eq!(undo.decision, "replace");
    assert_eq!(undo.insert_text, expected_undo);

    // 2. Nigerian Pidgin token, realistic secret password, and sentinel token
    type_test_field_sequence(ctrl, "abeg ");
    type_test_field_sequence(ctrl, "S3cr3tP@ssw0rd!");
    let _ = ctrl.eval_test_field_event("FocusLost", Some(AppModeDto::Autocorrect));
    type_test_field_sequence(ctrl, "SuperSecretTypingToken ");
    let _ = ctrl.eval_test_field_event("FocusLost", Some(AppModeDto::Autocorrect));
}

#[test]
fn zero_disk_writes_while_typing_with_ledger_off_and_on() {
    let temp = TempDirGuard::create("ligature-privacy-audit");
    let db_path = temp.path.join("data.db");

    let store = match SqliteStore::open(&db_path) {
        Ok(store) => store,
        Err(err) => panic!("failed to open SqliteStore at {}: {err}", db_path.display()),
    };

    let before = snapshot_dir_bytes(&temp.path);
    assert!(
        before.contains_key(Path::new("data.db")),
        "expected data.db to exist before typing"
    );

    let mut ctrl = AppController::new(Box::new(store));
    assert!(!ctrl.get_status().ledger_enabled);
    assert!(ctrl.get_ledger().is_empty());

    // Phase 1: realistic typing with Ledger OFF
    run_realistic_typing_batch(&mut ctrl, "teh ", "teh ");
    assert!(ctrl.get_ledger().is_empty());

    // Phase 2: realistic typing with Ledger ON (use a fresh typo so session_never_correct allows fix + undo)
    assert!(ctrl.set_ledger_enabled(true));
    run_realistic_typing_batch(&mut ctrl, "dont ", "dont ");
    type_test_field_sequence(&mut ctrl, "teh ");
    assert!(!ctrl.get_ledger().is_empty());

    drop(ctrl);

    let after = snapshot_dir_bytes(&temp.path);
    let before_keys: Vec<&PathBuf> = before.keys().collect();
    let after_keys: Vec<&PathBuf> = after.keys().collect();
    assert_eq!(
        after_keys,
        before_keys,
        "typing created or removed files in {}",
        temp.path.display()
    );

    let forbidden_tokens: [&[u8]; 3] = [b"S3cr3tP@ssw0rd", b"SuperSecretTypingToken", b"abeg"];
    for (rel_path, before_bytes) in &before {
        let after_bytes = match after.get(rel_path) {
            Some(bytes) => bytes,
            None => panic!("missing file after typing: {}", rel_path.display()),
        };
        assert_eq!(
            after_bytes.len(),
            before_bytes.len(),
            "byte size changed for {} while typing",
            rel_path.display()
        );
        assert_eq!(
            after_bytes,
            before_bytes,
            "file bytes changed for {} while typing",
            rel_path.display()
        );
        for token in forbidden_tokens {
            assert!(
                !contains_bytes(after_bytes, token),
                "forbidden typed token {} found on disk in {}",
                String::from_utf8_lossy(token),
                rel_path.display()
            );
        }
    }
}

fn send_char(
    engine: &mut Engine,
    ch: char,
    seq: &mut u64,
    ctx: &ContextSnapshot,
) -> EngineDecision {
    *seq += 1;
    engine.process_event(
        &KeyEvent {
            key: KeyCode::Char(ch),
            modifiers: Modifiers::default(),
            seq: *seq,
        },
        ctx,
    )
}

fn send_key(
    engine: &mut Engine,
    key: KeyCode,
    modifiers: Modifiers,
    seq: &mut u64,
    ctx: &ContextSnapshot,
) -> EngineDecision {
    *seq += 1;
    engine.process_event(
        &KeyEvent {
            key,
            modifiers,
            seq: *seq,
        },
        ctx,
    )
}

#[test]
fn ram_buffer_and_ledger_privacy_invariants() {
    let ctx = ContextSnapshot {
        app_id: String::from("notepad.exe"),
        is_password: false,
        is_elevated: false,
        is_ime_composing: false,
        mode: AppMode::Autocorrect,
    };
    let mut engine = Engine::new();
    let mut seq = 0_u64;

    // 1. Buffer never exceeds 32 chars even after >40 chars without boundary.
    for idx in 0..45_usize {
        let ch = char::from(b'a' + u8::try_from(idx % 26).unwrap_or(0));
        let _ = send_char(&mut engine, ch, &mut seq, &ctx);
        assert!(
            engine.buffered_chars() <= MAX_BUFFER_CHARS,
            "buffered_chars {} exceeded MAX_BUFFER_CHARS ({MAX_BUFFER_CHARS})",
            engine.buffered_chars()
        );
    }
    assert_eq!(engine.buffered_chars(), 0);
    // Reset overflowed token via Escape before testing per-key clearing invariants.
    let _ = send_key(
        &mut engine,
        KeyCode::Escape,
        Modifiers::default(),
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    // 2. Buffer clears to 0 on Space, Enter, Escape, FocusLost, modifier chords, and on_idle_timeout().
    let _ = send_char(&mut engine, 'a', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    let _ = send_key(
        &mut engine,
        KeyCode::Space,
        Modifiers::default(),
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    let _ = send_char(&mut engine, 'b', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    let _ = send_key(
        &mut engine,
        KeyCode::Enter,
        Modifiers::default(),
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    let _ = send_char(&mut engine, 'c', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    let _ = send_key(
        &mut engine,
        KeyCode::Escape,
        Modifiers::default(),
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    let _ = send_char(&mut engine, 'd', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    let _ = send_key(
        &mut engine,
        KeyCode::FocusLost,
        Modifiers::default(),
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    let _ = send_char(&mut engine, 'e', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    let _ = send_key(
        &mut engine,
        KeyCode::Char('c'),
        Modifiers {
            ctrl: true,
            alt: false,
            win: false,
        },
        &mut seq,
        &ctx,
    );
    assert_eq!(engine.buffered_chars(), 0);

    let _ = send_char(&mut engine, 'f', &mut seq, &ctx);
    assert_eq!(engine.buffered_chars(), 1);
    engine.on_idle_timeout();
    assert_eq!(engine.buffered_chars(), 0);

    // 3. Ledger is off by default and clears immediately when disabled.
    let mut ctrl = AppController::in_memory();
    assert!(!ctrl.get_status().ledger_enabled);
    assert!(ctrl.get_ledger().is_empty());
    type_test_field_sequence(&mut ctrl, "teh ");
    assert!(
        ctrl.get_ledger().is_empty(),
        "Ledger recorded entries while disabled"
    );

    assert!(ctrl.set_ledger_enabled(true));
    assert!(ctrl.get_status().ledger_enabled);
    type_test_field_sequence(&mut ctrl, "dont ");
    assert_eq!(ctrl.get_ledger().len(), 1);

    assert!(!ctrl.set_ledger_enabled(false));
    assert!(!ctrl.get_status().ledger_enabled);
    assert!(
        ctrl.get_ledger().is_empty(),
        "Ledger was not cleared immediately when disabled"
    );

    // 4. Snippets never expand in AppMode::Off (password context) or AppMode::SuggestOnly.
    engine.upsert_snippet(SnippetDef {
        trigger: String::from("sig"),
        body: String::from("Best regards {clipboard}"),
        allow_vars: true,
    });
    engine.set_clipboard_for_trigger(Some(String::from("SENSITIVE_CLIPBOARD")));

    let password_ctx = ContextSnapshot {
        app_id: String::from("chrome.exe"),
        is_password: true,
        is_elevated: false,
        is_ime_composing: false,
        mode: AppMode::Autocorrect,
    };
    for ch in ['s', 'i', 'g'] {
        assert_eq!(
            send_char(&mut engine, ch, &mut seq, &password_ctx),
            EngineDecision::NoOp
        );
    }
    assert_eq!(
        send_key(
            &mut engine,
            KeyCode::Space,
            Modifiers::default(),
            &mut seq,
            &password_ctx
        ),
        EngineDecision::NoOp
    );

    let off_ctx = ContextSnapshot {
        app_id: String::from("notepad.exe"),
        is_password: false,
        is_elevated: false,
        is_ime_composing: false,
        mode: AppMode::Off,
    };
    for ch in ['s', 'i', 'g'] {
        assert_eq!(
            send_char(&mut engine, ch, &mut seq, &off_ctx),
            EngineDecision::NoOp
        );
    }
    assert_eq!(
        send_key(
            &mut engine,
            KeyCode::Space,
            Modifiers::default(),
            &mut seq,
            &off_ctx
        ),
        EngineDecision::NoOp
    );

    let suggest_ctx = ContextSnapshot {
        app_id: String::from("custom.exe"),
        is_password: false,
        is_elevated: false,
        is_ime_composing: false,
        mode: AppMode::SuggestOnly,
    };
    for ch in ['s', 'i', 'g'] {
        assert_eq!(
            send_char(&mut engine, ch, &mut seq, &suggest_ctx),
            EngineDecision::NoOp
        );
    }
    let suggest_decision = send_key(
        &mut engine,
        KeyCode::Space,
        Modifiers::default(),
        &mut seq,
        &suggest_ctx,
    );
    assert!(
        !matches!(suggest_decision, EngineDecision::Replace(_)),
        "snippet must never auto-expand via Replace in SuggestOnly mode"
    );
}

#[test]
fn static_security_and_privacy_guardrails() {
    let root = workspace_root();

    // 1. Tauri CSP forbids remote origins and network connects.
    let tauri_conf = read_text(&root.join("crates/ke-app/tauri.conf.json"));
    assert!(tauri_conf.contains("connect-src 'none'"));
    assert!(tauri_conf.contains("default-src 'self'"));
    assert!(tauri_conf.contains("font-src 'self'"));

    // 2. Tauri capabilities allow zero http:, shell:, or updater: permissions.
    let cap_text = read_text(&root.join("crates/ke-app/capabilities/default.json"));
    let cap_json: serde_json::Value = match serde_json::from_str(&cap_text) {
        Ok(val) => val,
        Err(err) => panic!("failed to parse capabilities/default.json: {err}"),
    };
    let perms = match cap_json.get("permissions").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => panic!("capabilities/default.json missing permissions array"),
    };
    for perm in perms {
        let perm_str = match perm.as_str() {
            Some(s) => s,
            None => continue,
        };
        assert!(
            !perm_str.contains("http:")
                && !perm_str.contains("shell:")
                && !perm_str.contains("updater:"),
            "forbidden capability permission found: {perm_str}"
        );
    }

    // 3. ke-input/src contains zero GetWindowTextW / GetWindowTextA calls.
    let mut input_rs_files = Vec::new();
    collect_rs_files(&root.join("crates/ke-input/src"), &mut input_rs_files);
    assert_eq!(
        input_rs_files.len(),
        12,
        "unexpected Rust file count in crates/ke-input/src"
    );
    for rs_path in input_rs_files {
        let src = read_text(&rs_path);
        assert!(
            !src.contains("GetWindowTextW") && !src.contains("GetWindowTextA"),
            "forbidden GetWindowText call found in {}",
            rs_path.display()
        );
    }

    // 4. Win32 app.manifest strictly enforces standard-user asInvoker and uiAccess="false".
    let manifest = read_text(&root.join("crates/ke-app/app.manifest"));
    assert!(manifest.contains("level=\"asInvoker\""));
    assert!(manifest.contains("uiAccess=\"false\""));
    assert!(!manifest.contains("requireAdministrator"));
    assert!(!manifest.contains("uiAccess=\"true\""));

    // 5. Root Cargo.toml release profile & lint guardrails.
    let cargo_toml = read_text(&root.join("Cargo.toml"));
    assert!(cargo_toml.contains("lto = true"));
    assert!(cargo_toml.contains("codegen-units = 1"));
    assert!(cargo_toml.contains("strip = true"));
    assert!(cargo_toml.contains("unwrap_used = \"deny\""));
    assert!(cargo_toml.contains("panic = \"unwind\""));
    assert!(!cargo_toml.contains("panic = \"abort\""));

    // 6. ke-app embeds ui/dist via tauri/custom-protocol instead of pointing at Vite devUrl.
    const {
        assert!(
            ke_app::USES_BUNDLED_FRONTEND,
            "ke-app must enable custom-protocol so release builds never load localhost:5173"
        );
    }
    let app_cargo_toml = read_text(&root.join("crates/ke-app/Cargo.toml"));
    assert!(app_cargo_toml.contains("default = [\"custom-protocol\"]"));
    assert!(app_cargo_toml.contains("custom-protocol = [\"tauri/custom-protocol\"]"));
}

#[test]
fn trust_docs_exist_and_match_verifiable_claims() {
    let root = workspace_root();

    let required_docs = [
        "PRIVACY.md",
        "SECURITY.md",
        "KNOWN_ISSUES.md",
        "CHANGELOG.md",
        "LICENSE",
        "README.md",
        "docs/RELEASING.md",
        "docs/COMPATIBILITY.md",
    ];

    let mut contents = BTreeMap::new();
    for rel in required_docs {
        let path = root.join(rel);
        assert!(path.exists(), "missing required trust doc: {rel}");
        contents.insert(rel, read_text(&path));
    }

    let privacy = match contents.get("PRIVACY.md") {
        Some(s) => s,
        None => panic!("missing PRIVACY.md"),
    };
    let readme = match contents.get("README.md") {
        Some(s) => s,
        None => panic!("missing README.md"),
    };
    let security = match contents.get("SECURITY.md") {
        Some(s) => s,
        None => panic!("missing SECURITY.md"),
    };
    let known_issues = match contents.get("KNOWN_ISSUES.md") {
        Some(s) => s,
        None => panic!("missing KNOWN_ISSUES.md"),
    };
    let releasing = match contents.get("docs/RELEASING.md") {
        Some(s) => s,
        None => panic!("missing docs/RELEASING.md"),
    };

    assert!(privacy.contains("connect-src 'none'"));
    assert!(readme.contains("connect-src 'none'"));
    assert!(readme.contains("asInvoker"));
    assert!(known_issues.contains("asInvoker"));
    assert!(releasing.contains("asInvoker"));
    assert!(security.contains("Report a vulnerability"));

    // Never advise disabling Windows Defender, SmartScreen, or antivirus software.
    for (rel, text) in &contents {
        for (idx, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            let mentions_disable = lower.contains("disable") || lower.contains("turn off");
            let mentions_av = lower.contains("defender")
                || lower.contains("antivirus")
                || lower.contains("smartscreen");
            if mentions_disable && mentions_av {
                assert!(
                    lower.contains("never"),
                    "doc {rel}:{} appears to advise disabling AV/Defender without explicit prohibition: {line}",
                    idx + 1
                );
            }
        }
    }
}
