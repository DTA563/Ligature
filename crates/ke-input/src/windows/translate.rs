//! Engine-thread Win32 key translation via `ToUnicodeEx`.
//!
//! Runs strictly off the hook callback on the engine thread. Passes flag `0x04`
//! (`ToUnicodeEx` "do not change keyboard state", Win10 1607+) so dead keys in
//! the foreground application are never corrupted.

use ke_core::{KeyCode, KeyEvent, Modifiers};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, ToUnicodeEx, VIRTUAL_KEY, VK_BACK,
    VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_MENU, VK_NEXT, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU,
    VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::queue::{
    RawKeyEvent, MOD_FLAG_CAPS, MOD_FLAG_LALT, MOD_FLAG_LCTRL, MOD_FLAG_RALT, MOD_FLAG_RCTRL,
    MOD_FLAG_SHIFT, MOD_FLAG_SNAPSHOTTED, MOD_FLAG_WIN,
};

/// Win10 1607+ `ToUnicodeEx` flag: do not alter dead-key / keyboard state.
const TO_UNICODE_NO_STATE_CHANGE: u32 = 0x0000_0004;

fn is_vk_down(vk: VIRTUAL_KEY) -> bool {
    // SAFETY: `GetAsyncKeyState` reads global key state safely from any thread.
    (unsafe { GetAsyncKeyState(i32::from(vk.0)) } as u16 & 0x8000) != 0
}

fn is_vk_toggled(vk: VIRTUAL_KEY) -> bool {
    // SAFETY: `GetKeyState` reads thread/toggle bit safely.
    (unsafe { GetKeyState(i32::from(vk.0)) } & 1) != 0
}

const fn is_pure_modifier(vk: u16) -> bool {
    matches!(
        VIRTUAL_KEY(vk),
        VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_CAPITAL
    )
}

fn map_control_or_navigation(vk: u16) -> Option<KeyCode> {
    match VIRTUAL_KEY(vk) {
        VK_SPACE => Some(KeyCode::Space),
        VK_BACK => Some(KeyCode::Backspace),
        VK_RETURN => Some(KeyCode::Enter),
        VK_TAB => Some(KeyCode::Tab),
        VK_ESCAPE => Some(KeyCode::Escape),
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT => {
            Some(KeyCode::Navigation)
        }
        _ => None,
    }
}

/// Translates a [`RawKeyEvent`] into a [`KeyEvent`] using the foreground layout.
#[must_use]
pub fn translate_raw_event(raw: &RawKeyEvent) -> Option<KeyEvent> {
    if !raw.is_key_down {
        return None;
    }

    let Ok(vk_u16) = u16::try_from(raw.vk_code) else {
        return None;
    };

    if is_pure_modifier(vk_u16) {
        return None;
    }

    let (shift, l_ctrl, _r_ctrl, _l_alt, r_alt, ctrl, alt, win, caps) =
        if (raw.mod_flags & MOD_FLAG_SNAPSHOTTED) != 0 {
            let shift = (raw.mod_flags & MOD_FLAG_SHIFT) != 0;
            let l_ctrl = (raw.mod_flags & MOD_FLAG_LCTRL) != 0;
            let r_ctrl = (raw.mod_flags & MOD_FLAG_RCTRL) != 0;
            let l_alt = (raw.mod_flags & MOD_FLAG_LALT) != 0;
            let r_alt = (raw.mod_flags & MOD_FLAG_RALT) != 0;
            let ctrl = l_ctrl || r_ctrl;
            let alt = l_alt || r_alt;
            let win = (raw.mod_flags & MOD_FLAG_WIN) != 0;
            let caps = (raw.mod_flags & MOD_FLAG_CAPS) != 0;
            (shift, l_ctrl, r_ctrl, l_alt, r_alt, ctrl, alt, win, caps)
        } else {
            let shift = is_vk_down(VK_SHIFT) || is_vk_down(VK_LSHIFT) || is_vk_down(VK_RSHIFT);
            let l_ctrl = is_vk_down(VK_LCONTROL);
            let r_ctrl = is_vk_down(VK_RCONTROL);
            let l_alt = is_vk_down(VK_LMENU);
            let r_alt = is_vk_down(VK_RMENU);
            let ctrl = l_ctrl || r_ctrl || is_vk_down(VK_CONTROL);
            let alt = l_alt || r_alt || is_vk_down(VK_MENU);
            let win = is_vk_down(VK_LWIN) || is_vk_down(VK_RWIN);
            let caps = is_vk_toggled(VK_CAPITAL);
            (shift, l_ctrl, r_ctrl, l_alt, r_alt, ctrl, alt, win, caps)
        };

    let is_alt_gr = r_alt && l_ctrl;
    let modifiers = Modifiers { ctrl, alt, win };

    if let Some(key) = map_control_or_navigation(vk_u16) {
        return Some(KeyEvent {
            key,
            modifiers,
            seq: raw.seq,
        });
    }

    // Explicit Pill alternative selection (`Ctrl+2` / `Ctrl+3`).
    if let Some(pick) = pick_index_for(vk_u16, ctrl, alt, win, shift) {
        return Some(KeyEvent {
            key: KeyCode::PickSuggestion(pick),
            modifiers,
            seq: raw.seq,
        });
    }

    // If Ctrl/Alt/Win is held (and it isn't AltGr producing a symbol), let ke-core
    // clear its active word buffer without invoking ToUnicodeEx.
    if modifiers.any_shortcut() && !is_alt_gr {
        return Some(KeyEvent {
            key: KeyCode::Navigation,
            modifiers,
            seq: raw.seq,
        });
    }

    let mut key_state = [0_u8; 256];
    if shift {
        key_state[usize::from(VK_SHIFT.0)] = 0x80;
    }
    if caps {
        key_state[usize::from(VK_CAPITAL.0)] = 0x01;
    }
    if is_alt_gr {
        key_state[usize::from(VK_CONTROL.0)] = 0x80;
        key_state[usize::from(VK_LCONTROL.0)] = 0x80;
        key_state[usize::from(VK_MENU.0)] = 0x80;
        key_state[usize::from(VK_RMENU.0)] = 0x80;
    }

    // SAFETY: `GetForegroundWindow` and `GetWindowThreadProcessId` query thread HKL safely.
    let hkl = unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.0.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, None)
        };
        GetKeyboardLayout(tid)
    };

    let mut utf16 = [0_u16; 8];
    // SAFETY: `key_state` is 256 bytes, `utf16` is writable, and flag `0x04` keeps
    // keyboard/dead-key state unmodified.
    let count = unsafe {
        ToUnicodeEx(
            raw.vk_code,
            raw.scan_code,
            &key_state,
            &mut utf16,
            TO_UNICODE_NO_STATE_CHANGE,
            hkl,
        )
    };

    if count <= 0 {
        return None;
    }

    let slice_len = usize::try_from(count).ok()?.min(utf16.len());
    let decoded = char::decode_utf16(utf16[..slice_len].iter().copied())
        .next()
        .and_then(Result::ok)?;

    if decoded.is_control() {
        return None;
    }

    // AltGr combinations produce real characters and must not be treated as shortcuts.
    let effective_modifiers = if is_alt_gr {
        Modifiers::default()
    } else {
        modifiers
    };

    Some(KeyEvent {
        key: KeyCode::Char(decoded),
        modifiers: effective_modifiers,
        seq: raw.seq,
    })
}

const fn pick_index_for(vk: u16, ctrl: bool, alt: bool, win: bool, shift: bool) -> Option<u8> {
    if ctrl && !alt && !win && !shift && (vk == 0x32 || vk == 0x33) {
        Some((vk - 0x30) as u8)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_index_for_matches_ctrl_2_and_ctrl_3_only() {
        assert_eq!(pick_index_for(0x32, true, false, false, false), Some(2));
        assert_eq!(pick_index_for(0x33, true, false, false, false), Some(3));
        assert_eq!(pick_index_for(0x31, true, false, false, false), None);
        assert_eq!(pick_index_for(0x32, false, false, false, false), None);
        assert_eq!(pick_index_for(0x32, true, true, false, false), None);
        assert_eq!(pick_index_for(0x32, true, false, false, true), None);
        assert_eq!(pick_index_for(0x32, true, false, true, false), None);
    }
}
