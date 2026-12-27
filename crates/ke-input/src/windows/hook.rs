//! Dedicated Win32 `WH_KEYBOARD_LL` hook thread and wait-free callback.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_ESCAPE, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW,
    SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG,
    PM_NOREMOVE, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::queue::{
    handle_raw_hook_event_with_mods, HookSharedState, LIGATURE_EXTRA_INFO, LLKHF_INJECTED_FLAG,
    MOD_FLAG_CAPS, MOD_FLAG_LALT, MOD_FLAG_LCTRL, MOD_FLAG_RALT, MOD_FLAG_RCTRL, MOD_FLAG_SHIFT,
    MOD_FLAG_SNAPSHOTTED, MOD_FLAG_WIN,
};
use crate::InputError;

static HOOK_SHARED: OnceLock<Arc<HookSharedState>> = OnceLock::new();
static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);

/// RAII guard guaranteeing `UnhookWindowsHookEx` runs on thread exit or unwind.
struct HookGuard(HHOOK);

impl Drop for HookGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid hook handle returned by `SetWindowsHookExW`
        // on this same thread, and `Drop` executes exactly once.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

fn hook_key_down(vk: VIRTUAL_KEY) -> bool {
    // SAFETY: `GetAsyncKeyState` is thread-safe and reads live physical modifier state in the synchronous hook.
    (unsafe { GetAsyncKeyState(i32::from(vk.0)) } as u16 & 0x8000) != 0
}

fn snapshot_hook_mod_flags() -> u8 {
    let mut flags = MOD_FLAG_SNAPSHOTTED;
    if hook_key_down(VK_SHIFT) || hook_key_down(VK_LSHIFT) || hook_key_down(VK_RSHIFT) {
        flags |= MOD_FLAG_SHIFT;
    }
    let generic_ctrl = hook_key_down(VK_CONTROL);
    let l_ctrl = hook_key_down(VK_LCONTROL);
    let r_ctrl = hook_key_down(VK_RCONTROL);
    if l_ctrl || (generic_ctrl && !r_ctrl) {
        flags |= MOD_FLAG_LCTRL;
    }
    if r_ctrl {
        flags |= MOD_FLAG_RCTRL;
    }
    let generic_alt = hook_key_down(VK_MENU);
    let l_alt = hook_key_down(VK_LMENU);
    let r_alt = hook_key_down(VK_RMENU);
    if l_alt || (generic_alt && !r_alt) {
        flags |= MOD_FLAG_LALT;
    }
    if r_alt {
        flags |= MOD_FLAG_RALT;
    }
    if hook_key_down(VK_LWIN) || hook_key_down(VK_RWIN) {
        flags |= MOD_FLAG_WIN;
    }
    // SAFETY: Hook thread pumps Win32 messages, so `GetKeyState(VK_CAPITAL)` reads current toggle state.
    if (unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) } & 1) != 0 {
        flags |= MOD_FLAG_CAPS;
    }
    flags
}

/// Low-level keyboard hook callback invoked by Windows on the hook thread.
///
/// # Safety
/// Windows passes valid `WPARAM`/`LPARAM` values for `WH_KEYBOARD_LL`; when
/// `n_code >= 0` (`HC_ACTION`), `l_param` points to a `KBDLLHOOKSTRUCT`.
unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let mut swallow = false;
    let result = catch_unwind(AssertUnwindSafe(|| {
        if n_code >= 0 {
            let msg = u32::try_from(w_param.0).unwrap_or(0);
            let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if l_param.0 != 0 {
                // SAFETY: Under `WH_KEYBOARD_LL` with `n_code >= 0` and non-null
                // `l_param`, Windows guarantees `l_param` points to a valid
                // `KBDLLHOOKSTRUCT` for the duration of this callback.
                let kbd = unsafe { *(l_param.0 as *const KBDLLHOOKSTRUCT) };
                if let Some(shared) = HOOK_SHARED.get() {
                    let flags = if kbd.dwExtraInfo == LIGATURE_EXTRA_INFO {
                        kbd.flags.0 | LLKHF_INJECTED_FLAG
                    } else {
                        kbd.flags.0
                    };
                    let injected = (flags & LLKHF_INJECTED_FLAG) != 0;
                    let mod_flags = if is_key_down && !injected {
                        snapshot_hook_mod_flags()
                    } else {
                        0
                    };

                    let vk_raw = kbd.vkCode;
                    let vk = VIRTUAL_KEY(u16::try_from(vk_raw).unwrap_or(0));
                    let no_shortcut_mods = (mod_flags
                        & (MOD_FLAG_SHIFT
                            | MOD_FLAG_LCTRL
                            | MOD_FLAG_RCTRL
                            | MOD_FLAG_LALT
                            | MOD_FLAG_RALT
                            | MOD_FLAG_WIN))
                        == 0;
                    let ctrl_only = (mod_flags & (MOD_FLAG_LCTRL | MOD_FLAG_RCTRL)) != 0
                        && (mod_flags
                            & (MOD_FLAG_SHIFT | MOD_FLAG_LALT | MOD_FLAG_RALT | MOD_FLAG_WIN))
                            == 0;

                    if !shared.is_fail_open() && !injected {
                        if is_key_down
                            && (vk == VK_TAB || vk == VK_ESCAPE)
                            && no_shortcut_mods
                            && shared.take_pill_intercept_armed()
                        {
                            if vk == VK_TAB {
                                shared.arm_swallow_tab_up();
                            } else {
                                shared.arm_swallow_esc_up();
                            }
                            shared.set_pill_alt_count(0);
                            swallow = true;
                        } else if is_key_down
                            && ctrl_only
                            && matches!(vk_raw, 0x32 | 0x33)
                            && u8::try_from(vk_raw - 0x31).unwrap_or(u8::MAX)
                                <= shared.pill_alt_count()
                            && shared.take_pill_intercept_armed()
                        {
                            shared.set_pill_alt_count(0);
                            shared.arm_swallow_digit_up(vk_raw);
                            swallow = true;
                        } else if is_key_up
                            && ((vk == VK_TAB && shared.consume_swallow_tab_up())
                                || (vk == VK_ESCAPE && shared.consume_swallow_esc_up())
                                || (matches!(vk_raw, 0x32 | 0x33)
                                    && shared.consume_swallow_digit_up(vk_raw)))
                        {
                            swallow = true;
                        }
                    }

                    handle_raw_hook_event_with_mods(
                        shared,
                        kbd.vkCode,
                        kbd.scanCode,
                        flags,
                        kbd.time,
                        is_key_down,
                        mod_flags,
                    );
                }
            }
        }
    }));

    if result.is_err() {
        swallow = false;
        if let Some(shared) = HOOK_SHARED.get() {
            shared.trip_fail_open();
        }
    }

    if swallow {
        return LRESULT(1);
    }

    // SAFETY: Always pass events along the Windows hook chain without blocking.
    unsafe { CallNextHookEx(None, n_code, w_param, l_param) }
}

/// Handle to the running `WH_KEYBOARD_LL` thread; stops and unhooks on drop.
#[derive(Debug)]
pub struct HookHandle {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl HookHandle {
    /// Spawns a dedicated `"ligature-hook"` thread, installs `WH_KEYBOARD_LL`,
    /// and waits until the Win32 message loop is ready.
    pub fn start(shared: Arc<HookSharedState>) -> Result<Self, InputError> {
        let registered = HOOK_SHARED.get_or_init(|| Arc::clone(&shared));
        if !Arc::ptr_eq(registered, &shared) {
            return Err(InputError::BackendUnavailable(String::from(
                "another hook state instance is already bound in this process",
            )));
        }

        if HOOK_ACTIVE.swap(true, Ordering::AcqRel) {
            return Err(InputError::BackendUnavailable(String::from(
                "keyboard hook is already active",
            )));
        }

        let (tx, rx) = mpsc::sync_channel::<Result<u32, String>>(1);

        let spawn_result = thread::Builder::new()
            .name(String::from("ligature-hook"))
            .spawn(move || {
                // SAFETY: `GetCurrentThreadId` has no preconditions and returns the OS TID.
                let tid = unsafe { GetCurrentThreadId() };
                // SAFETY: `GetModuleHandleW(None)` returns the current executable module.
                let hmod = unsafe { GetModuleHandleW(None) }
                    .map(HINSTANCE::from)
                    .unwrap_or_default();

                // SAFETY: `low_level_keyboard_proc` is a valid `HOOKPROC` that wraps its
                // body in `catch_unwind` and always calls `CallNextHookEx`.
                let hook_res = unsafe {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0)
                };

                let hook = match hook_res {
                    Ok(h) => HookGuard(h),
                    Err(err) => {
                        let _ = tx.send(Err(format!("SetWindowsHookExW failed: {err}")));
                        HOOK_ACTIVE.store(false, Ordering::Release);
                        return;
                    }
                };

                let mut msg = MSG::default();
                // SAFETY: Forces Windows to create this thread's message queue before sending `tid`
                // so an immediate `PostThreadMessageW(tid, WM_QUIT, ...)` from `stop()` is never lost.
                let _ = unsafe { PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE) };

                let _ = tx.send(Ok(tid));

                loop {
                    // SAFETY: `msg` is valid stack memory; `GetMessageW` blocks until
                    // a message or `WM_QUIT` arrives on this thread's queue.
                    let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if ret.0 <= 0 {
                        break;
                    }
                    // SAFETY: `msg` was populated by `GetMessageW`.
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                drop(hook);
                HOOK_ACTIVE.store(false, Ordering::Release);
            });

        let join = match spawn_result {
            Ok(handle) => handle,
            Err(err) => {
                HOOK_ACTIVE.store(false, Ordering::Release);
                return Err(InputError::BackendUnavailable(format!(
                    "failed to spawn hook thread: {err}"
                )));
            }
        };

        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                join: Some(join),
            }),
            Ok(Err(err)) => {
                let _ = join.join();
                Err(InputError::BackendUnavailable(err))
            }
            Err(_) => {
                let _ = join.join();
                HOOK_ACTIVE.store(false, Ordering::Release);
                Err(InputError::BackendUnavailable(String::from(
                    "hook thread exited before initialization",
                )))
            }
        }
    }

    /// Signals the hook message loop to quit and waits for `UnhookWindowsHookEx`.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(join) = self.join.take() {
            // SAFETY: `self.thread_id` is a live Win32 thread running `GetMessageW`.
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            let _ = join.join();
        }
    }
}

impl Drop for HookHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}
