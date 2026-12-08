use std::path::PathBuf;

/// `~/.local/share/investment-app/` (or the OS equivalent): settings, database, logs.
pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("investment-app")
}
