//! Ligature host library exposing the opt-in RAM-only [`ledger`], typed [`ipc`] controller,
//! and Tauri 2 desktop shell ([`tauri_shell`]).

pub mod ipc;
pub mod ledger;
pub mod startup;
pub mod tauri_shell;
#[cfg(windows)]
pub mod tray;

/// `true` when `ke-app` embeds the compiled `ui/dist` bundle via `tauri/custom-protocol`
/// instead of pointing WebView2 at the Vite dev server (`devUrl`).
pub const USES_BUNDLED_FRONTEND: bool = cfg!(feature = "custom-protocol");
