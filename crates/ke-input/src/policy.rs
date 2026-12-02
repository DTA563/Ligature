//! OS-independent context policy engine for Ligature.
//!
//! Resolves raw foreground signals (executable basename, window class, UIA element type,
//! password/elevation/IME/fullscreen flags) and user `app_rule` overrides into an immutable
//! [`ke_core::ContextSnapshot`] plus an optional [`PauseReason`].
//!
//! Window titles are never accepted or stored by this module.

use std::collections::HashMap;

use ke_core::{AppMode, ContextSnapshot};

/// Built-in terminal and console executables disabled by default.
pub const DENIED_TERMINALS: &[&str] = &[
    "windowsterminal.exe",
    "wt.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "openconsole.exe",
    "wsl.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "kitty.exe",
    "hyper.exe",
    "tabby.exe",
    "putty.exe",
];

/// Built-in code editor and IDE executables disabled by default.
pub const DENIED_IDES: &[&str] = &[
    "code.exe",
    "code - insiders.exe",
    "codium.exe",
    "cursor.exe",
    "windsurf.exe",
    "devenv.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "vim.exe",
    "gvim.exe",
    "nvim.exe",
    "nvim-qt.exe",
    "zed.exe",
    "rider64.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "clion64.exe",
    "goland64.exe",
    "rustrover64.exe",
    "phpstorm64.exe",
    "datagrip64.exe",
    "studio64.exe",
    "eclipse.exe",
];

/// Built-in password manager executables disabled by default.
pub const DENIED_PASSWORD_MANAGERS: &[&str] = &[
    "1password.exe",
    "bitwarden.exe",
    "keepass.exe",
    "keepassxc.exe",
    "dashlane.exe",
    "lastpass.exe",
    "enpass.exe",
    "nordpass.exe",
    "protonpass.exe",
    "roboform.exe",
];

/// Built-in remote desktop and virtual machine executables disabled by default.
pub const DENIED_REMOTE_AND_VM: &[&str] = &[
    "mstsc.exe",
    "msrdc.exe",
    "vmware.exe",
    "vmware-vmx.exe",
    "virtualbox.exe",
    "virtualboxvm.exe",
    "parsec.exe",
    "parsecd.exe",
    "anydesk.exe",
    "teamviewer.exe",
    "rustdesk.exe",
    "moonlight.exe",
    "vmconnect.exe",
];

/// Win32 console/terminal window class names disabled even if hosted unexpectedly.
pub const DENIED_WINDOW_CLASSES: &[&str] = &[
    "ConsoleWindowClass",
    "CASCADIA_HOSTING_WINDOW_CLASS",
    "mintty",
];

/// Broad UI Automation / Win32 classification of the focused control.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ElementKind {
    Editable,
    Document,
    Password,
    #[default]
    Unknown,
}

/// Reason autocorrect or observation is suppressed/degraded in the active context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    PasswordField,
    ElevatedWindow,
    ActiveIme,
    FullscreenApp,
    DeniedApp,
    UserRuleOff,
    UnreliableApp,
}

impl PauseReason {
    /// Human-readable short status label for the tray tooltip and status indicator.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PasswordField => "Password field",
            Self::ElevatedWindow => "Elevated window",
            Self::ActiveIme => "IME active",
            Self::FullscreenApp => "Fullscreen",
            Self::DeniedApp => "Disabled for app",
            Self::UserRuleOff => "Turned off for app",
            Self::UnreliableApp => "Suggest-only (app compatibility)",
        }
    }
}

/// Raw OS signals collected off the hot path before applying policy rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawContextSignals {
    pub exe_name: Option<String>,
    pub window_class: Option<String>,
    pub is_password: bool,
    pub element_kind: ElementKind,
    pub is_elevated: bool,
    pub is_fullscreen: bool,
    pub is_ime_composing: bool,
    pub is_unreliable: bool,
    pub autocorrect_enabled: bool,
}

/// Final resolved context plus any structured pause/suppression reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedContext {
    pub snapshot: ContextSnapshot,
    pub pause_reason: Option<PauseReason>,
    pub exe_name: Option<String>,
}

/// Extracts and lowercases the executable basename (e.g. `notepad.exe`) from a path or name.
#[must_use]
pub fn normalize_exe_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let basename = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed).trim();
    if basename.is_empty() {
        None
    } else {
        Some(basename.to_ascii_lowercase())
    }
}

/// Returns `true` when the normalized executable name or window class hits a built-in deny-list.
#[must_use]
pub fn is_denied_app(exe_name: Option<&str>, window_class: Option<&str>) -> bool {
    if let Some(exe) = exe_name.and_then(normalize_exe_name) {
        let exe_ref = exe.as_str();
        if DENIED_TERMINALS.contains(&exe_ref)
            || DENIED_IDES.contains(&exe_ref)
            || DENIED_PASSWORD_MANAGERS.contains(&exe_ref)
            || DENIED_REMOTE_AND_VM.contains(&exe_ref)
        {
            return true;
        }
    }

    if let Some(class) = window_class.map(str::trim).filter(|c| !c.is_empty()) {
        if DENIED_WINDOW_CLASSES.contains(&class) {
            return true;
        }
    }

    false
}

/// Evaluates raw foreground signals against safety gates and user `app_rules`.
#[must_use]
pub fn resolve_context(
    signals: &RawContextSignals,
    app_rules: &HashMap<String, AppMode>,
) -> ResolvedContext {
    let exe_name = signals.exe_name.as_deref().and_then(normalize_exe_name);
    let app_id = exe_name.clone().unwrap_or_else(|| String::from("unknown"));
    let password_detected = signals.is_password || signals.element_kind == ElementKind::Password;

    // Priority 1: Non-overridable hard blocks (always Off).
    if password_detected {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: true,
                is_elevated: signals.is_elevated,
                is_ime_composing: signals.is_ime_composing,
                mode: AppMode::Off,
            },
            pause_reason: Some(PauseReason::PasswordField),
            exe_name,
        };
    }

    if signals.is_elevated {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: true,
                is_ime_composing: signals.is_ime_composing,
                mode: AppMode::Off,
            },
            pause_reason: Some(PauseReason::ElevatedWindow),
            exe_name,
        };
    }

    if signals.is_ime_composing {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: true,
                mode: AppMode::Off,
            },
            pause_reason: Some(PauseReason::ActiveIme),
            exe_name,
        };
    }

    if signals.is_fullscreen {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: false,
                mode: AppMode::Off,
            },
            pause_reason: Some(PauseReason::FullscreenApp),
            exe_name,
        };
    }

    // Priority 2: Explicit persisted per-app rule.
    if let Some(rule_mode) = exe_name
        .as_deref()
        .and_then(|exe| app_rules.get(exe))
        .copied()
    {
        let (mode, pause_reason) = match rule_mode {
            AppMode::Off => (AppMode::Off, Some(PauseReason::UserRuleOff)),
            AppMode::SuggestOnly => (AppMode::SuggestOnly, None),
            AppMode::Autocorrect => {
                if signals.is_unreliable {
                    (AppMode::SuggestOnly, Some(PauseReason::UnreliableApp))
                } else if !signals.autocorrect_enabled {
                    (AppMode::SuggestOnly, None)
                } else {
                    (AppMode::Autocorrect, None)
                }
            }
        };

        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: false,
                mode,
            },
            pause_reason,
            exe_name,
        };
    }

    // Priority 3: Built-in deny-lists (terminals, IDEs, password managers, RDP/VMs).
    if is_denied_app(exe_name.as_deref(), signals.window_class.as_deref()) {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: false,
                mode: AppMode::Off,
            },
            pause_reason: Some(PauseReason::DeniedApp),
            exe_name,
        };
    }

    // Priority 4: Unreliable HWND degradation / global autocorrect toggle.
    if signals.is_unreliable {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: false,
                mode: AppMode::SuggestOnly,
            },
            pause_reason: Some(PauseReason::UnreliableApp),
            exe_name,
        };
    }

    if !signals.autocorrect_enabled {
        return ResolvedContext {
            snapshot: ContextSnapshot {
                app_id,
                is_password: false,
                is_elevated: false,
                is_ime_composing: false,
                mode: AppMode::SuggestOnly,
            },
            pause_reason: None,
            exe_name,
        };
    }

    // Priority 5: Fail-closed element-type gate.
    let mode = match signals.element_kind {
        ElementKind::Editable | ElementKind::Document => AppMode::Autocorrect,
        ElementKind::Unknown | ElementKind::Password => AppMode::SuggestOnly,
    };

    ResolvedContext {
        snapshot: ContextSnapshot {
            app_id,
            is_password: false,
            is_elevated: false,
            is_ime_composing: false,
            mode,
        },
        pause_reason: None,
        exe_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notepad_editable() -> RawContextSignals {
        RawContextSignals {
            exe_name: Some(String::from(r"C:\Windows\System32\Notepad.exe")),
            window_class: Some(String::from("RichEditD2DPT")),
            is_password: false,
            element_kind: ElementKind::Editable,
            is_elevated: false,
            is_fullscreen: false,
            is_ime_composing: false,
            is_unreliable: false,
            autocorrect_enabled: true,
        }
    }

    #[test]
    fn password_overrides_explicit_autocorrect_rule() {
        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Autocorrect);

        let mut signals = notepad_editable();
        signals.is_password = true;

        let resolved = resolve_context(&signals, &rules);
        assert!(resolved.snapshot.is_password);
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::PasswordField));
        assert!(resolved.snapshot.is_blocked());
    }

    #[test]
    fn elevated_overrides_explicit_autocorrect_rule() {
        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Autocorrect);

        let mut signals = notepad_editable();
        signals.is_elevated = true;

        let resolved = resolve_context(&signals, &rules);
        assert!(resolved.snapshot.is_elevated);
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::ElevatedWindow));
        assert!(resolved.snapshot.is_blocked());
    }

    #[test]
    fn active_ime_overrides_explicit_autocorrect_rule() {
        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Autocorrect);

        let mut signals = notepad_editable();
        signals.is_ime_composing = true;

        let resolved = resolve_context(&signals, &rules);
        assert!(resolved.snapshot.is_ime_composing);
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::ActiveIme));
        assert!(resolved.snapshot.is_blocked());
    }

    #[test]
    fn fullscreen_blocks_autocorrect() {
        let mut signals = notepad_editable();
        signals.is_fullscreen = true;

        let resolved = resolve_context(&signals, &HashMap::new());
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::FullscreenApp));
    }

    #[test]
    fn builtin_denylists_block_terminals_ides_pw_managers_and_rdp() {
        let empty = HashMap::new();
        for exe in [
            "WindowsTerminal.exe",
            "powershell.exe",
            "Code.exe",
            "devenv.exe",
            "idea64.exe",
            "1Password.exe",
            "Bitwarden.exe",
            "KeePassXC.exe",
            "mstsc.exe",
            "vmware.exe",
        ] {
            let signals = RawContextSignals {
                exe_name: Some(String::from(exe)),
                element_kind: ElementKind::Editable,
                autocorrect_enabled: true,
                ..RawContextSignals::default()
            };
            let resolved = resolve_context(&signals, &empty);
            assert_eq!(resolved.snapshot.mode, AppMode::Off, "failed for {exe}");
            assert_eq!(resolved.pause_reason, Some(PauseReason::DeniedApp));
        }

        let console_class = RawContextSignals {
            exe_name: Some(String::from("customshell.exe")),
            window_class: Some(String::from("ConsoleWindowClass")),
            element_kind: ElementKind::Editable,
            autocorrect_enabled: true,
            ..RawContextSignals::default()
        };
        let resolved = resolve_context(&console_class, &empty);
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::DeniedApp));
    }

    #[test]
    fn unknown_element_fails_closed_and_user_rule_can_promote() {
        let mut signals = notepad_editable();
        signals.element_kind = ElementKind::Unknown;

        let resolved_default = resolve_context(&signals, &HashMap::new());
        assert_eq!(resolved_default.snapshot.app_id, "notepad.exe");
        assert_eq!(resolved_default.snapshot.mode, AppMode::SuggestOnly);
        assert_eq!(resolved_default.pause_reason, None);

        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Autocorrect);
        let resolved_promoted = resolve_context(&signals, &rules);
        assert_eq!(resolved_promoted.snapshot.mode, AppMode::Autocorrect);
        assert_eq!(resolved_promoted.pause_reason, None);
    }

    #[test]
    fn user_rule_off_turns_off_normal_app() {
        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Off);

        let resolved = resolve_context(&notepad_editable(), &rules);
        assert_eq!(resolved.snapshot.mode, AppMode::Off);
        assert_eq!(resolved.pause_reason, Some(PauseReason::UserRuleOff));
    }

    #[test]
    fn unreliable_hwnd_degrades_to_suggest_only() {
        let mut signals = notepad_editable();
        signals.is_unreliable = true;

        let resolved = resolve_context(&signals, &HashMap::new());
        assert_eq!(resolved.snapshot.mode, AppMode::SuggestOnly);
        assert_eq!(resolved.pause_reason, Some(PauseReason::UnreliableApp));

        let mut rules = HashMap::new();
        rules.insert(String::from("notepad.exe"), AppMode::Autocorrect);
        let resolved_with_rule = resolve_context(&signals, &rules);
        assert_eq!(resolved_with_rule.snapshot.mode, AppMode::SuggestOnly);
        assert_eq!(
            resolved_with_rule.pause_reason,
            Some(PauseReason::UnreliableApp)
        );
    }
}
