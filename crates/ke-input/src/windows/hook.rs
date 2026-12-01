//! Dedicated Win32 `WH_KEYBOARD_LL` hook thread and wait-free callback.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_QUIT, WM_SYSKEYDOWN,
};

use crate::queue::{
    handle_raw_hook_event, HookSharedState, LIGATURE_EXTRA_INFO, LLKHF_INJECTED_FLAG,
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
    let result = catch_unwind(AssertUnwindSafe(|| {
        if n_code >= 0 {
            let msg = u32::try_from(w_param.0).unwrap_or(0);
            let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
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
                    handle_raw_hook_event(
                        shared,
                        kbd.vkCode,
                        kbd.scanCode,
                        flags,
                        kbd.time,
                        is_key_down,
                    );
                }
            }
        }
    }));

    if result.is_err() {
        if let Some(shared) = HOOK_SHARED.get() {
            shared.trip_fail_open();
        }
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

                let _ = tx.send(Ok(tid));

                let mut msg = MSG::default();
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
