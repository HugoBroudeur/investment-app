//! Adapters for the domain's ports: SQLite (holdings), a JSON settings file, the OS keychain
//! (API keys), the system clock, the downloads folder, the API log file and the data providers.
//! SMTP email (alerts).

pub mod clock;
pub mod downloads;
pub mod email;
pub mod logging;
pub mod paths;
pub mod persistence;
pub mod providers;
pub mod secrets;
pub mod settings;
