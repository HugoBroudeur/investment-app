/**
 * Typed bindings for every Tauri command (src-tauri/src/commands/). Types mirror the DTOs in
 * src-tauri/application/src/dto/: amounts are decimal strings, dates YYYY-MM-DD.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Option = { id: string; label: string };

export type HoldingRow = {
  id: number;
  name: string;
  isin: string | null;
  sedol: string | null;
  ticker: string | null;
  kind: string;
  kind_label: string;
  asset_class: string;
  asset_class_label: string;
  asset_family: string;
  units: string;
  price: string | null;
  price_currency: string | null;
  price_date: string | null;
  /** manual | import | a provider id */
  price_source: string | null;
  value: string | null;
  book_cost: string | null;
  gain: string | null;
  gain_pct: string | null;
  weight_pct: string | null;
  unvalued_reason: string | null;
  notes: string;
  /** Can a provider price it (null for cash)? */
  coverage: "covered" | "not_listed" | "not_looked_up" | "no_ticker" | null;
  coverage_note: string | null;
};

export type Allocation = { asset_class: string; family: string; label: string; value: string; weight_pct: string; holdings: number };
/** Value per asset family (equity, bonds…). */
export type FamilySlice = { family: string; label: string; value: string; weight_pct: string };

export type Portfolio = {
  rows: HoldingRow[];
  total_value: string;
  costed_book_cost: string;
  costed_value: string;
  total_gain: string | null;
  total_gain_pct: string | null;
  allocation: Allocation[];
  families: FamilySlice[];
  holdings: number;
  unvalued: number;
  without_cost: number;
  oldest_price: string | null;
  newest_price: string | null;
};

export type SortKey = "name" | "asset_class" | "units" | "price" | "value" | "book_cost" | "gain" | "gain_pct" | "price_date";
export type PortfolioSort = { key: SortKey; desc: boolean };

export type HoldingInput = {
  id: number | null;
  name: string;
  isin: string | null;
  sedol: string | null;
  ticker: string | null;
  kind: string;
  asset_class: string;
  units: string;
  book_cost: string | null;
  price: string | null;
  price_currency: string;
  price_date: string | null;
  notes: string;
};

export type ReferenceData = { asset_classes: Option[]; kinds: Option[]; currencies: Option[] };

export type ColumnMapping = {
  name: number | null;
  isin: number | null;
  sedol: number | null;
  ticker: number | null;
  units: number | null;
  price: number | null;
  value: number | null;
  book_cost: number | null;
  price_date: number | null;
  price_in_pence: boolean | null;
};

export type ImportInput = { text: string; mapping: ColumnMapping | null; remove_missing: boolean };

export type ImportRow = {
  line: number;
  name: string;
  isin: string | null;
  units: string | null;
  price: string | null;
  price_currency: string | null;
  value: string | null;
  book_cost: string | null;
  asset_class_label: string;
  action: "new" | "update" | "skip";
  error: string | null;
};

export type ImportPreview = {
  /** a recognised export format, e.g. "Scottish Widows share dealing valuation" */
  format: string | null;
  header_line: number;
  headers: string[];
  mapping: ColumnMapping;
  rows: ImportRow[];
  added: number;
  updated: number;
  missing: string[];
  warnings: string[];
};

export type ImportResult = { added: number; updated: number; removed: number; kept: number };

export type Provider = {
  id: string;
  name: string;
  /** where the API key is; the key itself never reaches the UI */
  key: "keychain" | "environment" | "none";
  calls_per_day: number;
  calls_per_minute: number | null;
  default_calls_per_day: number;
  default_calls_per_minute: number | null;
  implemented: boolean;
  /** what it is asked first for, e.g. "latest prices" (the others are asked after it) */
  first_for: string[];
};

export type Settings = { providers: Provider[]; data_dir: string };
export type SettingsInput = { limits: { provider: string; calls_per_day: number; calls_per_minute: number | null }[] };

/** What the downloads watch sees (src-tauri/src/watcher.rs). */
export type WatchMessage =
  | { kind: "watching"; folder: string; until_ms: number }
  | { kind: "ignored"; file_name: string; reason: string }
  | { kind: "found"; file_name: string; path: string; text: string; holdings: number }
  | { kind: "stopped"; reason: string };

/** An API budget (application market_data/budget.rs): one provider's, or (top bar) all the
 * providers with a key together, provider "all" ("none" when no key is set up). */
export type ApiBudget = {
  provider: string;
  provider_name: string;
  calls_per_day: number;
  calls_per_minute: number | null;
  used_today: number;
  left_today: number;
  left_for_lookups: number;
  reserved_for_prices: number;
};

export type IdentifyPlan = {
  provider: string;
  provider_name: string;
  supported: boolean;
  to_look_up: string[];
  known: number;
  calls_needed: number;
  calls_left_today: number;
  via: Via[];
};

export type IdentifyStep =
  | { kind: "looked"; ticker: string; name: string | null; symbol: string | null; provider: string; holdings_updated: number }
  | { kind: "failed"; ticker: string; reason: string }
  | { kind: "wait"; millis: number }
  | { kind: "done" }
  | { kind: "stopped"; reason: string };

export type RefreshPlan = {
  provider: string;
  provider_name: string;
  supported: boolean;
  to_refresh: string[];
  fresh: number;
  not_looked_up: string[];
  not_covered: string[];
  calls_needed: number;
  /** On all the providers of the chain. */
  calls_left_today: number;
  /** The providers asked in turn (the active one first; the others with a key), with their calls left today. */
  via: Via[];
};

/** One provider of the fallback chain (application market_data/fallback.rs). */
export type Via = { provider: string; name: string; calls_left: number };

export type RefreshStep =
  | { kind: "priced"; ticker: string; symbol: string; provider: string; price: string | null; currency: string | null; as_of: string | null; change_pct: string | null; holdings_updated: number }
  | { kind: "failed"; ticker: string; reason: string }
  | { kind: "wait"; millis: number }
  | { kind: "done" }
  | { kind: "stopped"; reason: string };

export type Link = { label: string; url: string };
export type Target = { asset_class: string; label: string; family: string; weight_pct: string; example_ticker: string | null; example_name: string | null };
/** A strategy (application strategies.rs). Library ids start with "lib:", mine with "own:". */
export type Strategy = { id: string; name: string; author: string; description: string; links: Link[]; targets: Target[]; band_pct: string; own: boolean; followed: boolean };
export type StrategyInput = { id: string | null; name: string; author: string; description: string; links: Link[]; targets: { asset_class: string; weight_pct: string }[]; band_pct: string };
export type DriftRow = { asset_class: string; label: string; family: string; target_pct: string; actual_pct: string; drift_pct: string; outside_band: boolean; trade: string };
export type Drift = { strategy_id: string; strategy_name: string; band_pct: string; total_value: string; rows: DriftRow[]; max_drift_pct: string; needs_rebalancing: boolean; unclassified_pct: string };
export type BacktestInput = { strategies: string[]; include_portfolio: boolean; from_year: number | null };
export type BacktestSeries = { id: string; name: string; values: number[]; cagr_pct: number; volatility_pct: number; max_drawdown_pct: number; sharpe: number | null; rebalances: number; left_out: string[] };
export type Backtest = { months: string[]; series: BacktestSeries[]; skipped: { id: string; name: string; reason: string }[]; risk_free_pct: number; risk_free_from: string | null; proxies: [string, string][] };
export type HistoryPlan = { provider: string; provider_name: string; supported: boolean; interval: string; to_fetch: string[]; fresh: number; stale: number; calls_needed: number; calls_left_today: number; via: Via[] };
export type HistoryStep =
  | { kind: "fetched"; ticker: string; symbol: string; provider: string; interval: string; bars: number; from: string | null; to: string | null }
  | { kind: "failed"; ticker: string; reason: string }
  | { kind: "wait"; millis: number }
  | { kind: "done" }
  | { kind: "stopped"; reason: string };

/** One line of the API log (also in <data dir>/logs/api.log). */
export type ApiLogEntry = { at: number; provider: string; kind: "CALL" | "ERROR" | "BUSY" | "WAIT" | "REFUSED" | "CACHE"; feature: string; message: string };

/** The API tab (application market_data/status.rs + the jobs in commands/market.rs). Times in ms since the epoch. */
export type ProviderStatus = {
  provider: string;
  provider_name: string;
  /** a key is set up: the provider is used */
  has_key: boolean;
  implemented: boolean;
  budget: ApiBudget;
  calls_today: number[];
  day_start: number;
  features: { feature: string; label: string; used_today: number; left_today: number }[];
  queue: { in_flight: boolean; blocked_until: number | null; next_call_at: number | null; calls_last_minute: number };
  session: { calls: number; errors: number; busy: number; refused: number; cache_hits: number; hit_rate_pct: string | null };
  cache: { tickers_found: number; tickers_not_listed: number; quotes: number; quotes_fresh: number; quote_fresh_hours: number };
};
export type ApiJob = { id: string; label: string; running: boolean; wait_until: number | null };
export type ApiStatus = { providers: ProviderStatus[]; log: ApiLogEntry[]; log_path: string; jobs: ApiJob[] };

export type Tracker = {
  ticker: string | null; name: string; issuer: string; index: string; asset_class: string; asset_class_label: string;
  kind: "etf" | "fund"; income: "acc" | "dist"; ocf_pct: number | null; custom: boolean; held: boolean; watched: boolean;
};
export type Performance = {
  first_date: string; last_date: string; years: number; return_1y_pct: number | null; return_3y_pa_pct: number | null;
  return_5y_pa_pct: number | null; return_10y_pa_pct: number | null; since_start_pa_pct: number | null; volatility_pct: number | null;
  max_drawdown_pct: number; max_drawdown_date: string; from_high_pct: number;
};
export type MyTracker = {
  ticker: string | null; name: string; asset_class_label: string; index: string | null; issuer: string | null; ocf_pct: number | null;
  income: string | null; units: string; value_gbp: number | null; status: "ok" | "missing" | "short" | "no_ticker";
  performance: Performance | null; history: [string, number][];
  /** Daily closes for the short chart ranges (a year or less); empty until fetched. */
  daily: [string, number][];
};
export type EmailPreset = {
  id: string; name: string; domains: string[]; host: string; port: number; security: "starttls" | "tls";
  password_page: string; steps: string[]; note: string | null;
};
export type QuickSetup = { settings: NotificationSettings; sent: boolean; message: string };
export type NotificationSettings = {
  smtp_host: string; smtp_port: number; security: "starttls" | "tls"; username: string; from: string; to: string;
  password_set: boolean; enabled: boolean; every_minutes: number; quiet_from_hour: number | null; quiet_to_hour: number | null; refresh_prices: boolean;
};
export type AlertRule = {
  id: number | null; kind: "price_above" | "price_below" | "rebalance" | "dip"; ticker: string | null; price_gbp: string | null;
  min_score: number | null; enabled: boolean; cooldown_hours: number; last_sent: number | null; description: string;
};
export type AlertEvent = { at: number; subject: string; body: string; error: string | null };
export type AlertCheck = { fired: number; sent: boolean; message: string };

export type WatchItem = { ticker: string; name: string; watched: boolean; held: boolean };
export type Suggestion = { ticker: string; name: string; why: string };
export type Opportunity = {
  ticker: string; name: string; held: boolean; score: number; flagged: boolean; stable: boolean; last: number; last_date: string;
  high_52w: number; drop_from_high_pct: number; below_ma_pct: number; ma_40w: number; volatility_pct: number; rarity_pct: number;
  change_4w_pct: number; years: number; reasons: string[]; history: [string, number][];
};
export type Scan = { rows: Opportunity[]; missing: string[]; too_short: string[]; rules: string[] };

/** Commands. A plain object so ?demo mode can replace its functions. */
export const api = {
  getPortfolio: (sort: PortfolioSort) => invoke<Portfolio>("get_portfolio", { sort }),
  referenceData: () => invoke<ReferenceData>("reference_data"),
  saveHolding: (holding: HoldingInput) => invoke<number>("save_holding", { holding }),
  deleteHolding: (id: number) => invoke<void>("delete_holding", { id }),
  importPreview: (input: ImportInput) => invoke<ImportPreview>("import_preview", { input }),
  importApply: (input: ImportInput) => invoke<ImportResult>("import_apply", { input }),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: SettingsInput) => invoke<Settings>("update_settings", { settings }),
  setApiKey: (provider: string, key: string) => invoke<Settings>("set_api_key", { provider, key }),
  clearApiKey: (provider: string) => invoke<Settings>("clear_api_key", { provider }),
  /** One call with the provider's key, through the API budget. */
  testApiKey: (provider: string) => invoke<{ ok: boolean; message: string }>("test_api_key", { provider }),
  /** Opens the Scottish Widows share dealing site in the default browser. */
  openBrokerInBrowser: () => invoke<void>("open_broker_in_browser"),
  apiBudget: () => invoke<ApiBudget>("api_budget"),
  apiStatus: () => invoke<ApiStatus>("api_status"),
  listStrategies: () => invoke<Strategy[]>("list_strategies"),
  saveStrategy: (strategy: StrategyInput) => invoke<Strategy>("save_strategy", { strategy }),
  deleteStrategy: (id: string) => invoke<void>("delete_strategy", { id }),
  followStrategy: (id: string) => invoke<void>("follow_strategy", { id }),
  getDrift: () => invoke<Drift>("get_drift"),
  backtestPlan: (input: BacktestInput) => invoke<HistoryPlan>("backtest_plan", { input }),
  backtestTickers: (input: BacktestInput) => invoke<string[]>("backtest_tickers", { input }),
  runBacktest: (input: BacktestInput) => invoke<Backtest>("run_backtest", { input }),
  /** Fetches price histories in the background; each step comes as a `history` event. */
  historyStart: (tickers: string[], intervalId: "daily" | "weekly" | "monthly") => invoke<void>("history_start", { tickers, intervalId }),
  historyStop: () => invoke<void>("history_stop"),
  onHistory: (cb: (e: { step: HistoryStep; running: boolean }) => void): Promise<() => void> =>
    listen<{ step: HistoryStep; running: boolean }>("history", (e) => cb(e.payload)),
  /** Opens a link in the default browser. */
  openUrl: (url: string) => invoke<void>("open_link", { url }),
  watchlist: (withHoldings: boolean) => invoke<WatchItem[]>("watchlist", { withHoldings }),
  watchlistSuggestions: () => invoke<Suggestion[]>("watchlist_suggestions"),
  watchAdd: (ticker: string, name: string) => invoke<void>("watch_add", { ticker, name }),
  watchRemove: (ticker: string) => invoke<void>("watch_remove", { ticker }),
  opportunitiesPlan: (withHoldings: boolean) => invoke<HistoryPlan>("opportunities_plan", { withHoldings }),
  opportunitiesTickers: (withHoldings: boolean) => invoke<string[]>("opportunities_tickers", { withHoldings }),
  scanOpportunities: (withHoldings: boolean) => invoke<Scan>("scan_opportunities", { withHoldings }),
  getNotifications: () => invoke<NotificationSettings>("get_notifications"),
  updateNotifications: (settings: NotificationSettings) => invoke<NotificationSettings>("update_notifications", { settings }),
  setSmtpPassword: (password: string) => invoke<NotificationSettings>("set_smtp_password", { password }),
  clearSmtpPassword: () => invoke<NotificationSettings>("clear_smtp_password"),
  sendTestEmail: () => invoke<string>("send_test_email"),
  trackerCatalog: () => invoke<Tracker[]>("tracker_catalog"),
  myTrackers: () => invoke<MyTracker[]>("my_trackers"),
  trackersPlan: (intervalId: "daily" | "weekly") => invoke<HistoryPlan>("trackers_plan", { intervalId }),
  trackersTickers: () => invoke<string[]>("trackers_tickers"),
  trackerAdd: (tracker: Partial<Tracker>) => invoke<void>("tracker_add", { tracker }),
  trackerRemove: (key: string) => invoke<void>("tracker_remove", { key }),
  emailPresets: () => invoke<EmailPreset[]>("email_presets"),
  emailQuickSetup: (address: string, preset: string, password: string) => invoke<QuickSetup>("email_quick_setup", { address, preset, password }),
  listAlertRules: () => invoke<AlertRule[]>("list_alert_rules"),
  saveAlertRule: (rule: AlertRule) => invoke<AlertRule>("save_alert_rule", { rule }),
  deleteAlertRule: (id: number) => invoke<void>("delete_alert_rule", { id }),
  recentAlerts: () => invoke<AlertEvent[]>("recent_alerts"),
  checkAlertsNow: () => invoke<AlertCheck>("check_alerts_now"),
  nextAlertCheck: () => invoke<number | null>("next_alert_check"),
  onAlerts: (cb: (r: { Ok?: AlertCheck; Err?: string }) => void): Promise<() => void> => listen<{ Ok?: AlertCheck; Err?: string }>("alerts", (e) => cb(e.payload)),
  /** Each new API log entry (every call, error, wait, refusal, cache hit). */
  onApiLog: (cb: (e: ApiLogEntry) => void): Promise<() => void> => listen<ApiLogEntry>("api-log", (e) => cb(e.payload)),
  identifyPlan: () => invoke<IdentifyPlan>("identify_plan"),
  /** Looks the tickers up in the background; each step comes as an `identify` event. */
  identifyStart: () => invoke<void>("identify_start"),
  identifyStop: () => invoke<void>("identify_stop"),
  onIdentify: (cb: (e: { step: IdentifyStep; running: boolean }) => void): Promise<() => void> =>
    listen<{ step: IdentifyStep; running: boolean }>("identify", (e) => cb(e.payload)),
  pricesPlan: () => invoke<RefreshPlan>("prices_plan"),
  /** Refreshes the prices in the background; each step comes as a `prices` event. */
  pricesStart: () => invoke<void>("prices_start"),
  pricesStop: () => invoke<void>("prices_stop"),
  onPrices: (cb: (e: { step: RefreshStep; running: boolean }) => void): Promise<() => void> =>
    listen<{ step: RefreshStep; running: boolean }>("prices", (e) => cb(e.payload)),
  /** Watches the downloads folder for the Scottish Widows export (15 min at most). */
  startDownloadWatch: () => invoke<void>("start_download_watch"),
  stopDownloadWatch: () => invoke<void>("stop_download_watch"),
  /** Calls `cb` with each watch message; resolves to the function that stops listening. */
  onDownloadWatch: (cb: (m: WatchMessage) => void): Promise<() => void> => listen<WatchMessage>("download-watch", (e) => cb(e.payload)),
};

/** "Alpha Vantage (0 left), then EODHD (20 left)": who a job asks, in order. */
export const viaText = (via: Via[]) => via.map((v) => `${v.name} (${v.calls_left} left)`).join(", then ");

/** Error text from a failed command. */
export const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
