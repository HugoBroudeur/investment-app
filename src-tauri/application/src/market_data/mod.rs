//! Market data use cases. The only code that calls providers: every call goes through the
//! budget (core `services::budget`), is recorded in the ledger and written to the API log;
//! results are cached.

mod budget;
mod fallback;
mod fetch_history;
mod identify_tickers;
mod queue;
mod refresh_prices;
mod registry;
mod run;
mod status;
mod test_key;

pub use fetch_history::{FetchHistory, HistoryPlanDto, HistoryStep};
pub use fallback::ViaDto;
pub use budget::{ApiBudgetDto, GetApiBudget, usage};
pub use identify_tickers::{IdentifyPlanDto, IdentifyStep, IdentifyTickers};
pub use queue::{ApiQueue, LaneState, Queued, SessionStats};
pub use refresh_prices::{RefreshPlanDto, RefreshPrices, RefreshStep};
pub use registry::ProviderRegistry;
pub use run::{Control, RunStep};
pub use test_key::{KeyTestDto, KeyTestStep, TestApiKey};
pub use status::{ApiLogEntryDto, ApiStatusDto, GetApiStatus, ProviderStatusDto};
