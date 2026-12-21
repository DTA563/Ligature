//! Silent Windows startup registration (MSIX `windows.startupTask` + unpackaged `HKCU\...\Run`)
//! and per-user single-instance guard.
//!
//! Strictly standard-user (`asInvoker`): never writes to `HKLM`, never requires elevation,
//! and respects Windows Settings → Apps → Startup user overrides.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Startup registration mechanism backing the current Ligature installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupKindDto {
    MsixTask,
    RegistryRun,
    Unsupported,
}

/// Current launch-at-sign-in state exposed to the Settings & Onboarding UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupStateDto {
    pub enabled: bool,
    pub supported: bool,
    pub disabled_by_user_or_policy: bool,
    pub kind: StartupKindDto,
}

/// Formats the quoted unpackaged `HKCU\...\Run` command line launching silently in the tray.
#[must_use]
pub fn format_run_command(exe_path: &Path) -> String {
    format!("\"{}\" --startup", exe_path.display())
}

#[cfg(windows)]
mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    use windows::core::{w, HSTRING, PCWSTR, PWSTR};
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::{AppInstance, StartupTask, StartupTaskState};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND,
        ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HANDLE,
    };
    use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Threading::CreateMutexW;

    use super::{format_run_command, StartupKindDto, StartupStateDto};

    const MSIX_STARTUP_TASK_ID: &str = "LigatureStartupTask";
    const RUN_SUBKEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    const RUN_VALUE_NAME: PCWSTR = w!("Ligature");

    struct HKeyGuard(HKEY);

    impl Drop for HKeyGuard {
        fn drop(&mut self) {
            // SAFETY: `self.0` was opened via `RegOpenKeyExW` and is closed once on drop.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    /// Holds the named per-user mutex for the lifetime of the running Ligature instance.
    #[derive(Debug)]
    pub struct SingleInstanceGuard(HANDLE);

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.0.is_invalid() {
                // SAFETY: `self.0` is an owned mutex handle returned by `CreateMutexW`.
                let _ = unsafe { CloseHandle(self.0) };
            }
        }
    }

    /// Returns `true` when running inside an MSIX / Microsoft Store package identity.
    #[must_use]
    pub fn is_packaged_msix() -> bool {
        let mut len = 0_u32;
        // SAFETY: Passing null buffer with `len = 0` queries whether the process has package identity.
        let status = unsafe { GetCurrentPackageFullName(&mut len, PWSTR::null()) };
        status == ERROR_INSUFFICIENT_BUFFER || status == ERROR_SUCCESS
    }

    fn map_msix_state(state: StartupTaskState) -> StartupStateDto {
        match state {
            StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => StartupStateDto {
                enabled: true,
                supported: true,
                disabled_by_user_or_policy: false,
                kind: StartupKindDto::MsixTask,
            },
            StartupTaskState::Disabled => StartupStateDto {
                enabled: false,
                supported: true,
                disabled_by_user_or_policy: false,
                kind: StartupKindDto::MsixTask,
            },
            StartupTaskState::DisabledByUser | StartupTaskState::DisabledByPolicy => {
                StartupStateDto {
                    enabled: false,
                    supported: true,
                    disabled_by_user_or_policy: true,
                    kind: StartupKindDto::MsixTask,
                }
            }
            _ => StartupStateDto {
                enabled: false,
                supported: true,
                disabled_by_user_or_policy: false,
                kind: StartupKindDto::MsixTask,
            },
        }
    }

    fn msix_get_task() -> Result<StartupTask, String> {
        let task_id = HSTRING::from(MSIX_STARTUP_TASK_ID);
        StartupTask::GetAsync(&task_id)
            .and_then(|op| op.get())
            .map_err(|err| format!("failed to query MSIX startup task: {err}"))
    }

    fn registry_is_enabled() -> Result<bool, String> {
        let mut hkey = HKEY::default();
        // SAFETY: Opens per-user `HKCU\...\Run` read-only.
        let open_res =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_READ, &mut hkey) };
        if open_res == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if open_res != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW(read) failed: {open_res:?}"));
        }
        let _guard = HKeyGuard(hkey);

        let mut value_type = REG_VALUE_TYPE::default();
        let mut data_len = 0_u32;
        // SAFETY: First call queries byte length for the `"Ligature"` value.
        let size_res = unsafe {
            RegQueryValueExW(
                hkey,
                RUN_VALUE_NAME,
                None,
                Some(&mut value_type),
                None,
                Some(&mut data_len),
            )
        };
        if size_res == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if size_res != ERROR_SUCCESS {
            return Err(format!("RegQueryValueExW(size) failed: {size_res:?}"));
        }

        Ok(value_type == REG_SZ && data_len > 2)
    }

    fn registry_set_enabled(enabled: bool) -> Result<(), String> {
        let mut hkey = HKEY::default();
        // SAFETY: Opens per-user `HKCU\...\Run` with `KEY_SET_VALUE` (no admin rights needed).
        let open_res =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_SUBKEY, 0, KEY_SET_VALUE, &mut hkey) };
        if open_res != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW(write) failed: {open_res:?}"));
        }
        let _guard = HKeyGuard(hkey);

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|err| format!("failed to resolve current executable path: {err}"))?;
            let cmd = format_run_command(&exe);
            let wide: Vec<u16> = OsStr::new(&cmd)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let byte_slice =
                // SAFETY: Reinterprets initialized `u16` buffer as bytes for `RegSetValueExW` (`REG_SZ`).
                unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
            // SAFETY: `hkey` is open with `KEY_SET_VALUE` and `byte_slice` is null-terminated UTF-16.
            let write_res =
                unsafe { RegSetValueExW(hkey, RUN_VALUE_NAME, 0, REG_SZ, Some(byte_slice)) };
            if write_res != ERROR_SUCCESS {
                return Err(format!("RegSetValueExW failed: {write_res:?}"));
            }
        } else {
            // SAFETY: `hkey` is open with `KEY_SET_VALUE`.
            let del_res = unsafe { RegDeleteValueW(hkey, RUN_VALUE_NAME) };
            if del_res != ERROR_SUCCESS && del_res != ERROR_FILE_NOT_FOUND {
                return Err(format!("RegDeleteValueW failed: {del_res:?}"));
            }
        }

        Ok(())
    }

    /// Queries the current Windows startup status for MSIX or unpackaged installs.
    pub fn get_startup_state() -> Result<StartupStateDto, String> {
        if is_packaged_msix() {
            let task = msix_get_task()?;
            let state = task
                .State()
                .map_err(|err| format!("failed to read MSIX startup task state: {err}"))?;
            Ok(map_msix_state(state))
        } else {
            Ok(StartupStateDto {
                enabled: registry_is_enabled()?,
                supported: true,
                disabled_by_user_or_policy: false,
                kind: StartupKindDto::RegistryRun,
            })
        }
    }

    /// Enables or disables silent launch at Windows sign-in.
    pub fn set_startup_enabled(enabled: bool) -> Result<StartupStateDto, String> {
        if is_packaged_msix() {
            let task = msix_get_task()?;
            if enabled {
                let _ = task
                    .RequestEnableAsync()
                    .and_then(|op| op.get())
                    .map_err(|err| format!("failed to enable MSIX startup task: {err}"))?;
            } else {
                task.Disable()
                    .map_err(|err| format!("failed to disable MSIX startup task: {err}"))?;
            }
            get_startup_state()
        } else {
            registry_set_enabled(enabled)?;
            get_startup_state()
        }
    }

    /// Returns `true` when this MSIX process was launched by Windows `StartupTask` activation.
    #[must_use]
    pub fn is_msix_startup_task_activation() -> bool {
        if !is_packaged_msix() {
            return false;
        }
        AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }

    /// Acquires a per-user single-instance mutex; optionally wakes the existing Settings window.
    pub fn acquire_single_instance(wake_existing_settings: bool) -> Option<SingleInstanceGuard> {
        // SAFETY: Creates or opens a session-local named mutex for this user.
        let handle =
            unsafe { CreateMutexW(None, false, w!("Local\\LigatureSingleInstanceMutex")) }.ok()?;
        // SAFETY: Immediately inspects last error from `CreateMutexW` on this thread.
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if already_exists {
            // SAFETY: Close the duplicate handle before returning.
            let _ = unsafe { CloseHandle(handle) };
            if wake_existing_settings {
                crate::tray::wake_existing_settings_window();
            }
            None
        } else {
            Some(SingleInstanceGuard(handle))
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{StartupKindDto, StartupStateDto};

    /// No-op single-instance guard on non-Windows targets.
    #[derive(Debug)]
    pub struct SingleInstanceGuard;

    pub fn get_startup_state() -> Result<StartupStateDto, String> {
        Ok(StartupStateDto {
            enabled: false,
            supported: false,
            disabled_by_user_or_policy: false,
            kind: StartupKindDto::Unsupported,
        })
    }

    pub fn set_startup_enabled(_enabled: bool) -> Result<StartupStateDto, String> {
        get_startup_state()
    }

    pub fn is_msix_startup_task_activation() -> bool {
        false
    }

    pub fn acquire_single_instance(_wake_existing_settings: bool) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
}

pub use platform::{
    acquire_single_instance, get_startup_state, is_msix_startup_task_activation,
    set_startup_enabled, SingleInstanceGuard,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn format_run_command_quotes_paths_with_spaces_and_passes_startup_flag() {
        let exe = PathBuf::from(r"C:\Program Files\Ligature\ke-app.exe");
        assert_eq!(
            format_run_command(&exe),
            r#""C:\Program Files\Ligature\ke-app.exe" --startup"#
        );
    }

    #[test]
    fn startup_state_dto_serializes_camel_case() {
        let dto = StartupStateDto {
            enabled: true,
            supported: true,
            disabled_by_user_or_policy: false,
            kind: StartupKindDto::MsixTask,
        };
        let json = match serde_json::to_string(&dto) {
            Ok(j) => j,
            Err(err) => panic!("serialize failed: {err}"),
        };
        assert!(json.contains("\"disabledByUserOrPolicy\":false"));
        assert!(json.contains("\"msixTask\""));
    }
}
