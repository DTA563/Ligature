//! Ligature host library exposing the opt-in RAM-only [`ledger`], typed [`ipc`] controller,
//! and Tauri 2 desktop shell ([`tauri_shell`]).

pub mod ipc;
pub mod ledger;
pub mod startup;
pub mod tauri_shell;
#[cfg(windows)]
pub mod tray;
