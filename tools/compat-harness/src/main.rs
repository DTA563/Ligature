//! Native Win32 compatibility harness for Ligature (Milestone M4 — Context).
//!
//! Hosts real Win32 controls (standard `Edit`, `ES_PASSWORD`, `RICHEDIT50W`, and an
//! unknown custom control) to verify UIA/Win32 context probing and engine policy in
//! `--self-test` mode, or interactively when launched without flags.

#[cfg(windows)]
mod win_harness {
    use std::collections::HashMap;

    use ke_core::{
        AppMode, ContextSnapshot, EditPlan, Engine, EngineDecision, KeyCode, KeyEvent, Modifiers,
    };
    use ke_input::policy::{resolve_context, ElementKind, PauseReason, RawContextSignals};
    use ke_input::windows::context::{create_uia, probe_window_signals, ComGuard};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostQuitMessage, RegisterClassW, ShowWindow, TranslateMessage, CW_USEDEFAULT, ES_PASSWORD,
        HMENU, MSG, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROY, WNDCLASSW, WS_BORDER,
        WS_CHILD, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    };

    const ES_MULTILINE_BIT: u32 = 0x0004;

    struct WindowGuard(HWND);

    impl Drop for WindowGuard {
        fn drop(&mut self) {
            if !self.0 .0.is_null() {
                // SAFETY: Destroys the harness window created on this thread.
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }
    }

    unsafe extern "system" fn harness_wnd_proc(
        hwnd: HWND,
        msg: u32,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        if msg == WM_DESTROY {
            // SAFETY: Ends interactive message loop cleanly when closed.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // SAFETY: Standard default message forwarding.
        unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
    }

    unsafe extern "system" fn custom_canvas_wnd_proc(
        hwnd: HWND,
        msg: u32,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        // SAFETY: Minimal Win32 custom child window with no Edit/Document UIA patterns.
        unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
    }

    fn load_richedit_class() -> PCWSTR {
        // SAFETY: Loads the system RichEdit DLL into process space to register `RICHEDIT50W`.
        if unsafe { LoadLibraryW(w!("Msftedit.dll")) }.is_ok() {
            w!("RICHEDIT50W")
        } else if unsafe { LoadLibraryW(w!("Riched20.dll")) }.is_ok() {
            w!("RichEdit20W")
        } else {
            w!("Edit")
        }
    }

    fn register_classes(hinstance: HINSTANCE) -> Result<(), String> {
        let host_wc = WNDCLASSW {
            lpfnWndProc: Some(harness_wnd_proc),
            hInstance: hinstance,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut core::ffi::c_void),
            lpszClassName: w!("LigatureCompatHarnessWindow"),
            ..Default::default()
        };
        // SAFETY: Registers host window class.
        if unsafe { RegisterClassW(&host_wc) } == 0 {
            return Err(String::from("failed to register host window class"));
        }

        let custom_wc = WNDCLASSW {
            lpfnWndProc: Some(custom_canvas_wnd_proc),
            hInstance: hinstance,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut core::ffi::c_void),
            lpszClassName: w!("LigatureUnknownControl"),
            ..Default::default()
        };
        // SAFETY: Registers custom non-edit child control class.
        if unsafe { RegisterClassW(&custom_wc) } == 0 {
            return Err(String::from("failed to register custom control class"));
        }

        Ok(())
    }

    struct HarnessControls {
        _host: WindowGuard,
        host_hwnd: HWND,
        standard_edit: HWND,
        password_edit: HWND,
        rich_edit: HWND,
        unknown_ctrl: HWND,
    }

    fn create_harness(visible: bool) -> Result<HarnessControls, String> {
        // SAFETY: Retrieves current executable HINSTANCE.
        let hinstance = unsafe { GetModuleHandleW(None) }
            .map(HINSTANCE::from)
            .unwrap_or_default();
        register_classes(hinstance)?;
        let richedit_class = load_richedit_class();

        let (style, x, y, w, h, child_vis) = if visible {
            (
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                560,
                420,
                WS_VISIBLE,
            )
        } else {
            (WS_POPUP, -32_000, -32_000, 400, 300, WINDOW_STYLE(0))
        };

        // SAFETY: Creates the host window (either visible interactive or off-screen self-test).
        let host_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("LigatureCompatHarnessWindow"),
                w!("Ligature Compatibility Harness"),
                style,
                x,
                y,
                w,
                h,
                None,
                HMENU::default(),
                hinstance,
                None,
            )
        }
        .map_err(|err| format!("CreateWindowExW host failed: {err}"))?;
        let host_guard = WindowGuard(host_hwnd);

        let create_label = |text: PCWSTR, top: i32| {
            if visible {
                // SAFETY: Static helper label for interactive harness UI.
                let _ = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        w!("Static"),
                        text,
                        WS_CHILD | WS_VISIBLE,
                        20,
                        top,
                        500,
                        20,
                        host_hwnd,
                        HMENU::default(),
                        hinstance,
                        None,
                    )
                };
            }
        };

        create_label(
            w!("1. Standard Edit (Autocorrect target: try \"teh \"):"),
            16,
        );
        // SAFETY: Creates standard Win32 Edit control.
        let standard_edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Edit"),
                w!(""),
                WS_CHILD | WS_BORDER | child_vis,
                20,
                40,
                500,
                28,
                host_hwnd,
                HMENU::default(),
                hinstance,
                None,
            )
        }
        .map_err(|err| format!("CreateWindowExW standard Edit failed: {err}"))?;

        create_label(
            w!("2. Password Edit (ES_PASSWORD — must stay Always Off):"),
            84,
        );
        // SAFETY: Creates `ES_PASSWORD` Edit control.
        let password_edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Edit"),
                w!(""),
                WS_CHILD
                    | WS_BORDER
                    | child_vis
                    | WINDOW_STYLE(u32::try_from(ES_PASSWORD).unwrap_or(0x20)),
                20,
                108,
                500,
                28,
                host_hwnd,
                HMENU::default(),
                hinstance,
                None,
            )
        }
        .map_err(|err| format!("CreateWindowExW password Edit failed: {err}"))?;

        create_label(w!("3. RichEdit (RICHEDIT50W — Autocorrect target):"), 152);
        // SAFETY: Creates native RichEdit control.
        let rich_edit = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                richedit_class,
                w!(""),
                WS_CHILD | WS_BORDER | child_vis | WINDOW_STYLE(ES_MULTILINE_BIT),
                20,
                176,
                500,
                72,
                host_hwnd,
                HMENU::default(),
                hinstance,
                None,
            )
        }
        .map_err(|err| format!("CreateWindowExW RichEdit failed: {err}"))?;

        create_label(
            w!("4. Unknown Custom Control (must fail closed to Suggest-only):"),
            264,
        );
        // SAFETY: Creates non-edit custom child control.
        let unknown_ctrl = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("LigatureUnknownControl"),
                w!(""),
                WS_CHILD | WS_BORDER | child_vis,
                20,
                288,
                500,
                60,
                host_hwnd,
                HMENU::default(),
                hinstance,
                None,
            )
        }
        .map_err(|err| format!("CreateWindowExW custom control failed: {err}"))?;

        Ok(HarnessControls {
            _host: host_guard,
            host_hwnd,
            standard_edit,
            password_edit,
            rich_edit,
            unknown_ctrl,
        })
    }

    fn feed_teh_space(ctx: &ContextSnapshot) -> EngineDecision {
        let mut engine = Engine::new();
        let mut decision = EngineDecision::NoOp;
        for (idx, key) in [
            KeyCode::Char('t'),
            KeyCode::Char('e'),
            KeyCode::Char('h'),
            KeyCode::Space,
        ]
        .into_iter()
        .enumerate()
        {
            decision = engine.process_event(
                &KeyEvent {
                    key,
                    modifiers: Modifiers::default(),
                    seq: u64::try_from(idx + 1).unwrap_or(1),
                },
                ctx,
            );
        }
        decision
    }

    pub fn run_self_test() -> Result<(), String> {
        let _com = ComGuard::new_multithreaded();
        let uia = create_uia();
        let controls = create_harness(false)?;
        let empty_rules = HashMap::new();

        // 1. Standard Edit -> Editable -> Autocorrect -> replaces "teh " with "the ".
        let mut edit_probe =
            probe_window_signals(controls.host_hwnd, controls.standard_edit, uia.as_ref());
        edit_probe.signals.autocorrect_enabled = true;
        if edit_probe.signals.is_password
            || edit_probe.signals.element_kind != ElementKind::Editable
        {
            return Err(format!(
                "standard Edit probe mismatch: {:?}",
                edit_probe.signals
            ));
        }
        let edit_resolved = resolve_context(&edit_probe.signals, &empty_rules);
        if edit_resolved.snapshot.mode != AppMode::Autocorrect {
            return Err(format!(
                "expected Autocorrect on standard Edit, got {:?}",
                edit_resolved.snapshot
            ));
        }
        if feed_teh_space(&edit_resolved.snapshot)
            != EngineDecision::Replace(EditPlan {
                delete_n: 4,
                insert_text: String::from("the "),
            })
        {
            return Err(String::from("standard Edit did not autocorrect 'teh '"));
        }

        // 2. Password Edit -> is_password=true -> Always Off (even with explicit Autocorrect rule).
        let mut pw_probe =
            probe_window_signals(controls.host_hwnd, controls.password_edit, uia.as_ref());
        pw_probe.signals.autocorrect_enabled = true;
        if !pw_probe.signals.is_password || pw_probe.signals.element_kind != ElementKind::Password {
            return Err(format!(
                "password Edit probe mismatch: {:?}",
                pw_probe.signals
            ));
        }
        let mut forced_rules = HashMap::new();
        if let Some(exe) = pw_probe.signals.exe_name.clone() {
            forced_rules.insert(exe, AppMode::Autocorrect);
        }
        let pw_resolved = resolve_context(&pw_probe.signals, &forced_rules);
        if pw_resolved.snapshot.mode != AppMode::Off
            || pw_resolved.pause_reason != Some(PauseReason::PasswordField)
        {
            return Err(format!("password field was not blocked: {pw_resolved:?}"));
        }
        if feed_teh_space(&pw_resolved.snapshot) != EngineDecision::NoOp {
            return Err(String::from("password Edit produced a non-NoOp decision"));
        }

        // 3. RichEdit -> Editable or Document -> Autocorrect -> replaces "teh " with "the ".
        let mut rich_probe =
            probe_window_signals(controls.host_hwnd, controls.rich_edit, uia.as_ref());
        rich_probe.signals.autocorrect_enabled = true;
        if rich_probe.signals.is_password
            || !matches!(
                rich_probe.signals.element_kind,
                ElementKind::Editable | ElementKind::Document
            )
        {
            return Err(format!("RichEdit probe mismatch: {:?}", rich_probe.signals));
        }
        let rich_resolved = resolve_context(&rich_probe.signals, &empty_rules);
        if rich_resolved.snapshot.mode != AppMode::Autocorrect {
            return Err(format!(
                "expected Autocorrect on RichEdit, got {:?}",
                rich_resolved.snapshot
            ));
        }
        if feed_teh_space(&rich_resolved.snapshot)
            != EngineDecision::Replace(EditPlan {
                delete_n: 4,
                insert_text: String::from("the "),
            })
        {
            return Err(String::from("RichEdit did not autocorrect 'teh '"));
        }

        // 4. Unknown custom control -> ElementKind::Unknown -> fail closed to SuggestOnly.
        let mut unknown_probe =
            probe_window_signals(controls.host_hwnd, controls.unknown_ctrl, uia.as_ref());
        unknown_probe.signals.autocorrect_enabled = true;
        if unknown_probe.signals.element_kind != ElementKind::Unknown {
            return Err(format!(
                "custom control expected Unknown, got {:?}",
                unknown_probe.signals.element_kind
            ));
        }
        let unknown_resolved = resolve_context(&unknown_probe.signals, &empty_rules);
        if unknown_resolved.snapshot.mode != AppMode::SuggestOnly {
            return Err(format!(
                "unknown control must fail closed to SuggestOnly, got {:?}",
                unknown_resolved.snapshot
            ));
        }
        if feed_teh_space(&unknown_resolved.snapshot)
            != EngineDecision::Suggest(String::from("the"))
        {
            return Err(String::from(
                "unknown control did not degrade to Suggest('the')",
            ));
        }

        // 5. Active IME composition -> Always Off -> NoOp.
        let mut ime_signals = edit_probe.signals.clone();
        ime_signals.is_ime_composing = true;
        let ime_resolved = resolve_context(&ime_signals, &empty_rules);
        if ime_resolved.snapshot.mode != AppMode::Off
            || ime_resolved.pause_reason != Some(PauseReason::ActiveIme)
            || feed_teh_space(&ime_resolved.snapshot) != EngineDecision::NoOp
        {
            return Err(String::from("active IME check failed"));
        }

        // 6. Elevated process -> Always Off / Paused (UIPI) -> NoOp.
        let mut elevated_signals = edit_probe.signals.clone();
        elevated_signals.is_elevated = true;
        let elev_resolved = resolve_context(&elevated_signals, &empty_rules);
        if elev_resolved.snapshot.mode != AppMode::Off
            || elev_resolved.pause_reason != Some(PauseReason::ElevatedWindow)
            || feed_teh_space(&elev_resolved.snapshot) != EngineDecision::NoOp
        {
            return Err(String::from("elevated window check failed"));
        }

        // 7. Fullscreen / D3D game -> Always Off -> NoOp.
        let mut fs_signals = edit_probe.signals;
        fs_signals.is_fullscreen = true;
        let fs_resolved = resolve_context(&fs_signals, &empty_rules);
        if fs_resolved.snapshot.mode != AppMode::Off
            || fs_resolved.pause_reason != Some(PauseReason::FullscreenApp)
            || feed_teh_space(&fs_resolved.snapshot) != EngineDecision::NoOp
        {
            return Err(String::from("fullscreen check failed"));
        }

        // 8. Built-in deny-lists (terminal, IDE, password manager, RDP) -> Always Off -> NoOp.
        for denied in [
            "windowsterminal.exe",
            "code.exe",
            "1password.exe",
            "mstsc.exe",
        ] {
            let denied_resolved = resolve_context(
                &RawContextSignals {
                    exe_name: Some(String::from(denied)),
                    element_kind: ElementKind::Editable,
                    autocorrect_enabled: true,
                    ..RawContextSignals::default()
                },
                &empty_rules,
            );
            if denied_resolved.snapshot.mode != AppMode::Off
                || denied_resolved.pause_reason != Some(PauseReason::DeniedApp)
                || feed_teh_space(&denied_resolved.snapshot) != EngineDecision::NoOp
            {
                return Err(format!("deny-list check failed for {denied}"));
            }
        }

        println!(
            "compat-harness: all 8 checks passed (edit, password, richedit, unknown=suggest-only, ime, elevated, fullscreen, deny-list)"
        );
        Ok(())
    }

    pub fn run_interactive() -> Result<(), String> {
        let controls = create_harness(true)?;
        // SAFETY: Displays the interactive harness window cleanly.
        unsafe {
            let _ = ShowWindow(controls.host_hwnd, SW_SHOW);
        }

        println!(
            "Ligature Compatibility Harness window open. Test Standard Edit, Password, RichEdit, and Unknown controls; close window to exit."
        );

        let mut msg = MSG::default();
        loop {
            // SAFETY: Standard Win32 UI message loop.
            let ret = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
            if ret.0 <= 0 {
                break;
            }
            // SAFETY: Translates and dispatches queued window messages.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }
}

fn main() {
    let self_test = std::env::args().any(|arg| arg == "--self-test");

    #[cfg(windows)]
    {
        let res = if self_test {
            win_harness::run_self_test()
        } else {
            win_harness::run_interactive()
        };
        if let Err(err) = res {
            eprintln!("compat-harness error: {err}");
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    {
        let _ = self_test;
        println!("compat-harness requires Windows controls; skipping on non-Windows host.");
    }
}
