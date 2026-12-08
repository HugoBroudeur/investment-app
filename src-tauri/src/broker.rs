//! The Scottish Widows share dealing site, for importing my holdings: "Import Scottish Widows
//! portfolio" opens it in my default browser, where I log in myself and export the account
//! valuation (CSV), then pick the downloaded file in the import panel. The app never sees my
//! credentials.

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

pub const SITE: &str = "https://www.share-dealing.personal.secure.scottishwidows.co.uk/";

/// Opens the site in the default browser.
#[tauri::command]
pub fn open_broker_in_browser(app: AppHandle) -> Result<(), String> {
    app.opener().open_url(SITE, None::<&str>).map_err(|e| format!("can't open the browser: {e}"))
}

/// Opens a documentation link (a strategy's sources) in the default browser. Only web links.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.chars().any(char::is_whitespace) {
        return Err(format!("not a web link: {url}"));
    }
    app.opener().open_url(&url, None::<&str>).map_err(|e| format!("can't open the browser: {e}"))
}
