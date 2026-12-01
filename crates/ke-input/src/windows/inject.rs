//! Atomic Win32 `SendInput` batch injector for Milestone M2.

use ke_core::EditPlan;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK,
};

use crate::inject::{build_edit_sequence, SyntheticKey};
use crate::queue::LIGATURE_EXTRA_INFO;
use crate::InputError;

fn to_win32_input(key: SyntheticKey) -> INPUT {
    let ki = match key {
        SyntheticKey::BackspaceDown => KEYBDINPUT {
            wVk: VK_BACK,
            wScan: 0,
            dwFlags: KEYBD_EVENT_FLAGS(0),
            time: 0,
            dwExtraInfo: LIGATURE_EXTRA_INFO,
        },
        SyntheticKey::BackspaceUp => KEYBDINPUT {
            wVk: VK_BACK,
            wScan: 0,
            dwFlags: KEYEVENTF_KEYUP,
            time: 0,
            dwExtraInfo: LIGATURE_EXTRA_INFO,
        },
        SyntheticKey::UnicodeDown(unit) => KEYBDINPUT {
            wVk: VIRTUAL_KEY(0),
            wScan: unit,
            dwFlags: KEYEVENTF_UNICODE,
            time: 0,
            dwExtraInfo: LIGATURE_EXTRA_INFO,
        },
        SyntheticKey::UnicodeUp(unit) => KEYBDINPUT {
            wVk: VIRTUAL_KEY(0),
            wScan: unit,
            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            time: 0,
            dwExtraInfo: LIGATURE_EXTRA_INFO,
        },
    };

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

/// Injects `plan` in a single atomic `SendInput` call so physical keystrokes
/// cannot interleave between backspaces and replacement characters.
pub fn send_edit_batch(plan: &EditPlan) -> Result<usize, InputError> {
    let seq = build_edit_sequence(plan);
    if seq.is_empty() {
        return Ok(0);
    }

    let inputs: Vec<INPUT> = seq.into_iter().map(to_win32_input).collect();
    let cb_size = i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(40);

    // SAFETY: `inputs` is a contiguous initialized slice of `INPUT` structs with
    // `cbSize == size_of::<INPUT>()`, tagged with `LIGATURE_EXTRA_INFO`.
    let sent = unsafe { SendInput(&inputs, cb_size) } as usize;
    if sent != inputs.len() {
        return Err(InputError::PartialInjection {
            expected: inputs.len(),
            sent,
        });
    }

    Ok(sent)
}
