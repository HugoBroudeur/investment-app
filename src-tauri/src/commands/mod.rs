//! Tauri commands: thin wrappers that call a use case and turn its error into a message.
//! Async commands run off the main thread, so a slow keychain or disk never freezes the window.

pub mod market;
pub mod notifications;
pub mod opportunities;
pub mod portfolio;
pub mod settings;
pub mod strategies;
pub mod trackers;

pub type CmdResult<T> = Result<T, String>;

pub fn msg(e: invest_application::AppError) -> String {
    e.to_string()
}
