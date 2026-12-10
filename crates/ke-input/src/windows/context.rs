//! Off-hot-path WinEvent + UI Automation context detection for Windows.
//!
//! Runs COM/UIA queries on a dedicated `"ligature-context"` thread so neither the
//! `WH_KEYBOARD_LL` callback nor the word-boundary decision loop ever blocks on
//! accessibility calls. Window titles are never read or stored.

use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, OnceLock, RwLock};
use std::thread::{self, JoinHandle};

use windows::core::PWSTR;
use windows::Win32::Foundation::{
    CloseHandle, E_ACCESSDENIED, HANDLE, HMODULE, HWND, LPARAM, WPARAM,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, SetWinEventHook, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UnhookWinEvent, HWINEVENTHOOK,
};
use windows::Win32::UI::Input::Ime::{
    ImmGetCompositionStringW, ImmGetContext, ImmGetDefaultIMEWnd, ImmReleaseContext, GCS_COMPSTR,
    IME_CMODE_NATIVE,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo, GetMessageW,
    GetWindowLongW, GetWindowThreadProcessId, KillTimer, PostThreadMessageW, SendMessageTimeoutW,
    SetTimer, TranslateMessage, ES_PASSWORD, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND,
    GUITHREADINFO, GWL_STYLE, MSG, SMTO_ABORTIFHUNG, SMTO_BLOCK, WINEVENT_OUTOFCONTEXT, WM_APP,
    WM_IME_CONTROL, WM_QUIT, WM_TIMER,
};

use crate::policy::{normalize_exe_name, ElementKind, RawContextSignals};
use crate::InputError;

const WM_CONTEXT_REFRESH: u32 = WM_APP + 10;
const CONTEXT_TIMER_INTERVAL_MS: u32 = 500;
const EM_GETPASSWORDCHAR: u32 = 0x00D2;
const IMC_GETCONVERSIONMODE: usize = 0x0001;
const IMC_GETOPENSTATUS: usize = 0x0005;
const SEND_MESSAGE_TIMEOUT_MS: u32 = 50;
const DEFAULT_MEDIUM_INTEGRITY_RID: u32 = 0x2000;

static CONTEXT_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static CONTEXT_DIRTY: AtomicBool = AtomicBool::new(false);
static SELF_INTEGRITY_RID: OnceLock<u32> = OnceLock::new();

/// Snapshot published off the hot path by [`ContextMonitor`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProbeSnapshot {
    pub fg_hwnd: isize,
    pub focus_hwnd: isize,
    pub signals: RawContextSignals,
}

/// RAII wrapper around COM initialization on a worker/harness thread.
pub struct ComGuard {
    initialized: bool,
}

impl ComGuard {
    /// Initializes COM (`COINIT_MULTITHREADED`) on the calling thread.
    #[must_use]
    pub fn new_multithreaded() -> Self {
        // SAFETY: Initializes COM on the current thread; paired with `CoUninitialize` in `Drop` when `S_OK`/`S_FALSE`.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            initialized: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: Matches a successful `CoInitializeEx` on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Closes an owned Win32 handle obtained from `OpenProcess` / `OpenProcessToken`.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

struct WinEventHookGuard(HWINEVENTHOOK);

impl Drop for WinEventHookGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Unhooks the WinEvent hook created on the same message-loop thread.
            let _ = unsafe { UnhookWinEvent(self.0) };
        }
    }
}

/// Creates a thread-local `IUIAutomation` COM client instance.
#[must_use]
pub fn create_uia() -> Option<IUIAutomation> {
    // SAFETY: Caller initializes COM on the current thread before creating `CUIAutomation`.
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()
}

/// Dedicated off-hot-path context thread running `SetWinEventHook` and UI Automation queries.
#[derive(Debug)]
pub struct ContextMonitor {
    latest: Arc<RwLock<ProbeSnapshot>>,
    thread_id: u32,
    join_handle: Option<JoinHandle<()>>,
}

impl ContextMonitor {
    /// Spawns `"ligature-context"` thread, initializes UIA, performs an initial probe, and hooks focus changes.
    pub fn start() -> Result<Self, InputError> {
        let latest = Arc::new(RwLock::new(ProbeSnapshot::default()));
        let latest_worker = Arc::clone(&latest);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<u32, String>>(1);

        let join_handle = thread::Builder::new()
            .name(String::from("ligature-context"))
            .spawn(move || {
                run_context_thread(latest_worker, ready_tx);
            })
            .map_err(|err| {
                InputError::BackendUnavailable(format!("failed to spawn context thread: {err}"))
            })?;

        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                latest,
                thread_id,
                join_handle: Some(join_handle),
            }),
            Ok(Err(reason)) => {
                let _ = join_handle.join();
                Err(InputError::BackendUnavailable(reason))
            }
            Err(_) => {
                let _ = join_handle.join();
                Err(InputError::BackendUnavailable(String::from(
                    "context thread exited before signaling readiness",
                )))
            }
        }
    }

    /// Returns the latest non-blocking [`ProbeSnapshot`].
    #[must_use]
    pub fn snapshot(&self) -> ProbeSnapshot {
        self.latest
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Posts `WM_QUIT` and joins the context thread cleanly.
    pub fn stop(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        if self.thread_id != 0 {
            CONTEXT_THREAD_ID
                .compare_exchange(self.thread_id, 0, Ordering::AcqRel, Ordering::Acquire)
                .ok();
            // SAFETY: `self.thread_id` belongs to the live `"ligature-context"` message loop thread.
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            self.thread_id = 0;
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ContextMonitor {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

fn run_context_thread(
    latest: Arc<RwLock<ProbeSnapshot>>,
    ready_tx: mpsc::SyncSender<Result<u32, String>>,
) {
    let _com = ComGuard::new_multithreaded();
    let uia = create_uia();

    // SAFETY: `GetCurrentThreadId` returns the OS thread ID for this worker.
    let tid = unsafe { GetCurrentThreadId() };
    CONTEXT_THREAD_ID.store(tid, Ordering::Release);
    CONTEXT_DIRTY.store(false, Ordering::Release);

    // SAFETY: Forces creation of the thread message queue before `SetWinEventHook` or `PostThreadMessageW`.
    unsafe {
        let mut msg = MSG::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
            &mut msg,
            HWND::default(),
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::PM_NOREMOVE,
        );
    }

    let initial = probe_foreground_signals(uia.as_ref());
    if let Ok(mut guard) = latest.write() {
        *guard = initial;
    }

    // SAFETY: `win_event_proc` uses `WINEVENT_OUTOFCONTEXT` with a zero module handle and pumps on this thread.
    let fg_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            HMODULE::default(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    let focus_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            HMODULE::default(),
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };

    if fg_hook.is_invalid() && focus_hook.is_invalid() {
        CONTEXT_THREAD_ID.store(0, Ordering::Release);
        let _ = ready_tx.send(Err(String::from("SetWinEventHook failed")));
        return;
    }

    let _fg_guard = WinEventHookGuard(fg_hook);
    let _focus_guard = WinEventHookGuard(focus_hook);

    // SAFETY: Thread timer (`hwnd == NULL`) catches fullscreen/IME transitions between focus events.
    let timer_id = unsafe { SetTimer(HWND::default(), 0, CONTEXT_TIMER_INTERVAL_MS, None) };

    let _ = ready_tx.send(Ok(tid));

    let mut msg = MSG::default();
    loop {
        // SAFETY: Standard Win32 thread message loop draining WinEvents, timers, and `WM_QUIT`.
        let ret = unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) };
        if ret.0 <= 0 {
            break;
        }

        if msg.message == WM_CONTEXT_REFRESH || msg.message == WM_TIMER {
            let _was_dirty = CONTEXT_DIRTY.swap(false, Ordering::AcqRel);
            let snapshot = probe_foreground_signals(uia.as_ref());
            if let Ok(mut guard) = latest.write() {
                *guard = snapshot;
            }
            continue;
        }

        // SAFETY: Forwards any other messages cleanly.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if timer_id != 0 {
        // SAFETY: Kills the thread-scoped timer started above.
        let _ = unsafe { KillTimer(HWND::default(), timer_id) };
    }
    CONTEXT_THREAD_ID.store(0, Ordering::Release);
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    let _ = std::panic::catch_unwind(|| {
        // Never touch COM/UIA inside the WinEvent callback; flag dirty and coalesce via message queue.
        if !CONTEXT_DIRTY.swap(true, Ordering::AcqRel) {
            let tid = CONTEXT_THREAD_ID.load(Ordering::Acquire);
            if tid != 0 {
                // SAFETY: `tid` is the active context thread's message queue.
                let _ =
                    unsafe { PostThreadMessageW(tid, WM_CONTEXT_REFRESH, WPARAM(0), LPARAM(0)) };
            }
        }
    });
}

/// Probes the current Windows desktop foreground window and focused control off the hot path.
#[must_use]
pub fn probe_foreground_signals(uia: Option<&IUIAutomation>) -> ProbeSnapshot {
    // SAFETY: `GetForegroundWindow` returns the current desktop foreground window or null.
    let fg_hwnd = unsafe { GetForegroundWindow() };
    if fg_hwnd.0.is_null() {
        return ProbeSnapshot {
            fg_hwnd: 0,
            focus_hwnd: 0,
            signals: RawContextSignals {
                is_fullscreen: is_fullscreen_active(),
                ..RawContextSignals::default()
            },
        };
    }

    let (focus_hwnd, _) = focused_child_hwnd(fg_hwnd);
    probe_window_signals_inner(fg_hwnd, focus_hwnd, uia, false)
}

/// Probes an explicit `(fg_hwnd, focused_hwnd)` pair deterministically using `ElementFromHandle`.
///
/// Intended for automated compatibility harness verification without stealing desktop focus.
#[must_use]
pub fn probe_window_signals(
    fg_hwnd: HWND,
    focused_hwnd: HWND,
    uia: Option<&IUIAutomation>,
) -> ProbeSnapshot {
    let target_focus = if focused_hwnd.0.is_null() {
        fg_hwnd
    } else {
        focused_hwnd
    };
    probe_window_signals_inner(fg_hwnd, target_focus, uia, true)
}

fn probe_window_signals_inner(
    fg_hwnd: HWND,
    focus_hwnd: HWND,
    uia: Option<&IUIAutomation>,
    use_element_from_handle: bool,
) -> ProbeSnapshot {
    if fg_hwnd.0.is_null() {
        return ProbeSnapshot::default();
    }

    let (_, fg_pid) = focused_child_hwnd(fg_hwnd);
    let (_, focus_pid) = if focus_hwnd.0.is_null() || focus_hwnd == fg_hwnd {
        (focus_hwnd, fg_pid)
    } else {
        focused_child_hwnd(focus_hwnd)
    };
    let pid = if focus_pid != 0 { focus_pid } else { fg_pid };

    let exe_name = process_exe_basename(pid);
    let fg_class = window_class_name(fg_hwnd);
    let focus_class = if focus_hwnd == fg_hwnd {
        fg_class.clone()
    } else {
        window_class_name(focus_hwnd).or_else(|| fg_class.clone())
    };
    let window_class = focus_class.clone().or(fg_class);

    let is_elevated = is_process_elevated(pid);
    let is_fullscreen = if use_element_from_handle {
        false
    } else {
        is_fullscreen_active()
    };
    let ime_target = if focus_hwnd.0.is_null() {
        fg_hwnd
    } else {
        focus_hwnd
    };
    let is_ime_composing = is_ime_composing_for_hwnd(ime_target, pid);
    let (is_password, element_kind) = inspect_element(
        ime_target,
        focus_class.as_deref(),
        uia,
        use_element_from_handle,
    );

    ProbeSnapshot {
        fg_hwnd: fg_hwnd.0 as isize,
        focus_hwnd: ime_target.0 as isize,
        signals: RawContextSignals {
            exe_name,
            window_class,
            is_password,
            element_kind,
            is_elevated,
            is_fullscreen,
            is_ime_composing,
            is_unreliable: false,
            autocorrect_enabled: false,
        },
    }
}

fn focused_child_hwnd(hwnd: HWND) -> (HWND, u32) {
    let mut pid = 0_u32;
    // SAFETY: `GetWindowThreadProcessId` writes the owning process ID to `pid` and returns the thread ID.
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if tid != 0 {
        let mut gui = GUITHREADINFO {
            cbSize: u32::try_from(size_of::<GUITHREADINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: `gui.cbSize` is initialized before calling `GetGUIThreadInfo`.
        if unsafe { GetGUIThreadInfo(tid, &mut gui) }.is_ok() && !gui.hwndFocus.0.is_null() {
            return (gui.hwndFocus, pid);
        }
    }
    (hwnd, pid)
}

fn process_exe_basename(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: Requests limited query rights only (`PROCESS_QUERY_LIMITED_INFORMATION`), never memory/VM access.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let _guard = HandleGuard(handle);

    let mut buf = [0_u16; 512];
    let mut len = u32::try_from(buf.len()).unwrap_or(512);
    // SAFETY: `buf` is a writable UTF-16 buffer of `len` characters.
    unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;

    let slice_len = usize::try_from(len).unwrap_or(0).min(buf.len());
    let full_path = String::from_utf16_lossy(&buf[..slice_len]);
    normalize_exe_name(&full_path)
}

fn self_integrity_rid() -> u32 {
    *SELF_INTEGRITY_RID.get_or_init(|| {
        // SAFETY: `GetCurrentProcess()` returns the current process pseudo-handle.
        let process = unsafe { GetCurrentProcess() };
        token_integrity_rid(process).unwrap_or(DEFAULT_MEDIUM_INTEGRITY_RID)
    })
}

fn is_process_elevated(pid: u32) -> bool {
    if pid == 0 || pid == std::process::id() {
        return false;
    }

    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(handle) => HandleGuard(handle),
        Err(err) => {
            if err.code() == E_ACCESSDENIED {
                // Access denied opening an unrelated window's process usually indicates higher integrity/PPL; fail closed.
                return true;
            }
            return false;
        }
    };

    match token_integrity_rid(handle.0) {
        Some(target_rid) => target_rid > self_integrity_rid(),
        // If process handle opened with limited info yet `OpenProcessToken` was denied, fail closed.
        None => true,
    }
}

fn token_integrity_rid(process: HANDLE) -> Option<u32> {
    let mut token = HANDLE::default();
    // SAFETY: Opens read-only `TOKEN_QUERY` handle for `process`.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
    let _token_guard = HandleGuard(token);

    let mut required_len = 0_u32;
    // SAFETY: Queries required buffer size for `TokenIntegrityLevel`.
    let _ = unsafe { GetTokenInformation(token, TokenIntegrityLevel, None, 0, &mut required_len) };
    if required_len == 0 {
        return None;
    }

    let mut raw = vec![0_u8; usize::try_from(required_len).ok()?];
    let mut actual_len = 0_u32;
    // SAFETY: `raw` is writable and sized to `required_len`.
    unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            Some(raw.as_mut_ptr().cast()),
            required_len,
            &mut actual_len,
        )
    }
    .ok()?;

    if raw.len() < size_of::<TOKEN_MANDATORY_LABEL>() {
        return None;
    }

    // SAFETY: `raw` contains a populated `TOKEN_MANDATORY_LABEL`; `read_unaligned` avoids alignment UB.
    let label = unsafe { std::ptr::read_unaligned(raw.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()) };
    let sid = label.Label.Sid;
    if sid.0.is_null() {
        return None;
    }

    // SAFETY: `sid` points into `raw` and remains valid for this function's lifetime.
    let count_ptr = unsafe { GetSidSubAuthorityCount(sid) };
    if count_ptr.is_null() {
        return None;
    }
    // SAFETY: Checked `count_ptr` non-null above.
    let sub_count = u32::from(unsafe { *count_ptr });
    if sub_count == 0 {
        return None;
    }

    // SAFETY: Last sub-authority of an integrity SID is the integrity RID.
    let rid_ptr = unsafe { GetSidSubAuthority(sid, sub_count - 1) };
    if rid_ptr.is_null() {
        None
    } else {
        // SAFETY: Checked `rid_ptr` non-null above.
        Some(unsafe { *rid_ptr })
    }
}

fn window_class_name(hwnd: HWND) -> Option<String> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut buf = [0_u16; 128];
    // SAFETY: `buf` is a writable UTF-16 buffer for `GetClassNameW`.
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return None;
    }
    let slice_len = usize::try_from(len).unwrap_or(0).min(buf.len());
    let name = String::from_utf16_lossy(&buf[..slice_len]);
    if name.trim().is_empty() {
        None
    } else {
        Some(name)
    }
}

fn is_fullscreen_active() -> bool {
    // SAFETY: `SHQueryUserNotificationState` takes no pointers and returns a shell enum.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        ),
        Err(_) => false,
    }
}

fn is_ime_composing_for_hwnd(target_hwnd: HWND, pid: u32) -> bool {
    if target_hwnd.0.is_null() {
        return false;
    }

    if pid == std::process::id() {
        // SAFETY: `ImmGetContext` / `ImmReleaseContext` are safe for windows owned by this process.
        let himc = unsafe { ImmGetContext(target_hwnd) };
        if !himc.is_invalid() {
            let comp_bytes = unsafe { ImmGetCompositionStringW(himc, GCS_COMPSTR, None, 0) };
            let _ = unsafe { ImmReleaseContext(target_hwnd, himc) };
            if comp_bytes > 0 {
                return true;
            }
        }
    }

    // SAFETY: `ImmGetDefaultIMEWnd` returns the default IME window handle or null.
    let ime_hwnd = unsafe { ImmGetDefaultIMEWnd(target_hwnd) };
    if ime_hwnd.0.is_null() {
        return false;
    }

    let mut open_status = 0_usize;
    // SAFETY: Bounded 50 ms `SendMessageTimeoutW` prevents hangs on unresponsive windows.
    let open_res = unsafe {
        SendMessageTimeoutW(
            ime_hwnd,
            WM_IME_CONTROL,
            WPARAM(IMC_GETOPENSTATUS),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            SEND_MESSAGE_TIMEOUT_MS,
            Some(&mut open_status),
        )
    };
    if open_res.0 == 0 || open_status == 0 {
        return false;
    }

    let mut conv_mode = 0_usize;
    // SAFETY: Bounded 50 ms `SendMessageTimeoutW` queries whether IME conversion is in native composition mode.
    let mode_res = unsafe {
        SendMessageTimeoutW(
            ime_hwnd,
            WM_IME_CONTROL,
            WPARAM(IMC_GETCONVERSIONMODE),
            LPARAM(0),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            SEND_MESSAGE_TIMEOUT_MS,
            Some(&mut conv_mode),
        )
    };
    if mode_res.0 == 0 {
        return true;
    }

    (conv_mode & usize::try_from(IME_CMODE_NATIVE.0).unwrap_or(1)) != 0
}

fn is_native_edit_class(class: &str) -> bool {
    matches!(
        class.trim().to_ascii_lowercase().as_str(),
        "edit"
            | "richedit"
            | "richedit20a"
            | "richedit20w"
            | "richedit50w"
            | "richeditd2dpt"
            | "txtedit"
    )
}

fn inspect_element(
    focused_hwnd: HWND,
    focus_class: Option<&str>,
    uia: Option<&IUIAutomation>,
    use_element_from_handle: bool,
) -> (bool, ElementKind) {
    let mut win32_password = false;
    let is_native_edit = focus_class.is_some_and(is_native_edit_class);

    if !focused_hwnd.0.is_null() {
        // SAFETY: `GetWindowLongW` safely reads window style flags.
        let style = unsafe { GetWindowLongW(focused_hwnd, GWL_STYLE) };
        if is_native_edit && (style & ES_PASSWORD) != 0 {
            win32_password = true;
        } else if is_native_edit {
            let mut pw_char = 0_usize;
            // SAFETY: Bounded 50 ms `EM_GETPASSWORDCHAR` check for dynamically masked edit controls.
            let res = unsafe {
                SendMessageTimeoutW(
                    focused_hwnd,
                    EM_GETPASSWORDCHAR,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    SEND_MESSAGE_TIMEOUT_MS,
                    Some(&mut pw_char),
                )
            };
            if res.0 != 0 && pw_char != 0 {
                win32_password = true;
            }
        }
    }

    let mut uia_password = false;
    let mut uia_kind = ElementKind::Unknown;

    if let Some(automation) = uia {
        let element: Option<IUIAutomationElement> = if use_element_from_handle {
            // SAFETY: COM/UIA is initialized on the calling thread; `focused_hwnd` is queried safely.
            unsafe { automation.ElementFromHandle(focused_hwnd) }.ok()
        } else {
            // SAFETY: Queries focused element via UIA, falling back to `ElementFromHandle` ONLY for native Win32 edits
            // so Chromium/WebView2 password inputs never degrade to outer `Document`.
            unsafe { automation.GetFocusedElement() }.ok().or_else(|| {
                if !is_native_edit || focused_hwnd.0.is_null() {
                    None
                } else {
                    unsafe { automation.ElementFromHandle(focused_hwnd) }.ok()
                }
            })
        };

        if let Some(el) = element {
            // SAFETY: Valid `IUIAutomationElement` COM reference on an initialized COM thread.
            if let Ok(is_pw) = unsafe { el.CurrentIsPassword() } {
                uia_password = is_pw.as_bool();
            }
            // SAFETY: Valid `IUIAutomationElement` COM reference.
            if let Ok(ctrl_type) = unsafe { el.CurrentControlType() } {
                uia_kind = if ctrl_type == UIA_EditControlTypeId {
                    ElementKind::Editable
                } else if ctrl_type == UIA_DocumentControlTypeId {
                    ElementKind::Document
                } else {
                    ElementKind::Unknown
                };
            }
        }
    }

    if win32_password || uia_password {
        (true, ElementKind::Password)
    } else if matches!(uia_kind, ElementKind::Editable | ElementKind::Document) {
        (false, uia_kind)
    } else if is_native_edit {
        (false, ElementKind::Editable)
    } else {
        (false, ElementKind::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_monitor_starts_and_stops_cleanly() {
        let monitor = ContextMonitor::start();
        assert!(
            monitor.is_ok(),
            "context monitor should start cleanly: {monitor:?}"
        );
        if let Ok(m) = monitor {
            let _snap = m.snapshot();
            m.stop();
        }
    }

    #[test]
    fn self_process_is_not_reported_as_elevated() {
        assert!(!is_process_elevated(std::process::id()));
        assert!(!is_process_elevated(0));
    }

    #[test]
    fn native_edit_class_recognition_matches_win32_classes() {
        assert!(is_native_edit_class("Edit"));
        assert!(is_native_edit_class("RICHEDIT50W"));
        assert!(is_native_edit_class("RichEditD2DPT"));
        assert!(!is_native_edit_class("Static"));
        assert!(!is_native_edit_class("Button"));
    }
}
