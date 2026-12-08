# Roadmap

The plan for the whole app, with what is done (✅), in progress (🚧) and not started (⬜).
Update this file as work progresses: tick items when they are built *and* verified (build +
tests), and add what was learned. Each large step gets its own `plans/<step>.md` when it starts.

## Phase 1 — App, settings, portfolio view ✅ (2026-11-29)

- ✅ Tauri 2 + SolidJS + Ark UI + Panda scaffold (Vite config, UI kit
  `src/ui/`, themes, Panda recipes; game-specific tokens removed; accent is blue).
- ✅ Rust workspace in clean-architecture layers: `core` (domain), `application` (use cases),
  `infrastructure` (adapters), Tauri app (presentation + composition root `src/state.rs`).
- ✅ Domain: `Holding`, `Instrument`, `PriceQuote`, `Money` (GBP, decimals), `Price` (GBP/GBX/USD/EUR,
  pence → pounds), `Isin` (checksum), `AssetClass` (17 classes), `InstrumentKind`, `ProviderId`,
  `ProviderLimits`, `ApiCost`, `AppSettings`. Services: valuation (value, gain, weight, allocation),
  import merge, name-based asset-class guess. Ports: `PortfolioRepository`, `SettingsRepository`,
  `SecretStore`, `Clock`.
- ✅ Persistence: SQLite `<data dir>/investment.db` (migrations via `user_version`, decimals stored
  as text, ids never reused); settings in `<data dir>/settings.json` (atomic write).
- ✅ Secrets: OS keychain (`keyring`, Secret Service), env var fallback (`ALPHAVANTAGE_API_KEY`,
  `FMP_API_KEY`). Keys are never sent back to the UI.
- ✅ Settings tab: active provider (Alpha Vantage default / FMP), API key per provider (save /
  remove, where it comes from), API budget limits per provider (calls/day, per minute, reset to
  defaults), accent colour, data folder.
- ✅ Portfolio tab: summary tiles (total value, gain/loss on costed holdings, largest asset class,
  price dates with staleness), sortable holdings table (sorted in Rust), allocation by asset class,
  add / edit / delete a holding (cash as a £ amount, prices in £ or pence), empty state.
- ✅ CSV import of a statement/export: finds the header row under any preamble, recognises the
  columns by name (editable mapping), pence detection, value ÷ units when there's no price, cash
  lines, total lines skipped; preview (new / update / skip with the reason); matching by ISIN →
  SEDOL → name keeps my asset class/ticker/notes; option to remove holdings not in the file.
- ✅ `?demo` mode (`npm run dev` → `/?demo`, `/?demo=empty`, `&tab=settings`) with fixtures.
- ✅ Colour coding by asset family (equity, bonds, cash, gold & commodities, property,
  multi-asset: `AssetClass::family()` in `core`): swatch next to each asset class in the table,
  family split strip + legend and bars in family colours in the allocation panel, an
  *Equity / bonds* tile. Palette: the data-viz reference palette, order checked for colour-blind
  safety in light and dark (theme tokens `family.*` in `panda.config.ts`).
- ✅ Tests: 50 (domain, use cases with in-memory fakes, SQLite and settings adapters); 62 after
  phase 2's API log, test key, coverage and history; 71 after phase 3; 84 after phases 4, 5
  and the FMP adapter.

- ✅ Scottish Widows share dealing export (`Company,Holding,Avg Cost,Book Cost,Latest Price,
  Valuation,+ / -,+ / -`) recognised by its header: Company = ticker, prices in pence with `*`
  for delayed prices, totals row skipped. Checked on my real export: 15 holdings, total and gain
  match the statement to the penny (half pennies round up). Anonymised fixture test.
- ✅ Holdings also match by ticker on re-import, so a holding renamed from `VUSA` to its full name
  is still updated.
- ✅ **Import Scottish Widows portfolio** opens the share dealing site in my default browser
  (`src-tauri/src/broker.rs`, tauri-plugin-opener) and the import panel; I log in, export the
  valuation and pick the downloaded file. (An in-app window catching the download was tried and
  dropped: I prefer my own browser.)

Open points from phase 1:
- ✅ Downloads watch (`application/commands/watch_downloads.rs`, `src-tauri/src/watcher.rs`): after
  the import button opens the site, the downloads folder is watched for 15 minutes. Only new
  `.csv` regular files are looked at, once they stop changing, at most 2 MB; one is offered only if
  its header is exactly the Scottish Widows export's and every holding row reads. Other CSVs are
  listed as ignored with the reason. The found export opens the import preview by itself.
- ⬜ Check a file exported from the live site imports as-is (encoding of the £ sign) and that the
  watch picks it up from the real downloads folder.
- ✅ Imported holdings are named by ticker (`VUSA`): the ticker lookup (phase 2) gives them their
  full names, kinds and a guessed asset class.
- ✅ Keys saved in the keychain from the app on the desktop (both providers' keys found there,
  2026-11-29).
- ✅ Own app icon: three rising green bars on navy (`src-tauri/icons/source/icon.png`, all sizes
  made with `npx tauri icon`).

## Phase 2 — Market data: Alpha Vantage, cache, API budget ✅ (open items below need the real key)

- ✅ Port `MarketDataProvider` in `core/ports/market_data.rs`: `find_lse_listing(ticker)` →
  `Listing` (provider symbol, full name, kind, currency), `cost()`, `ProviderError` (no key, rate
  limited, refused, request, bad response). Provider registry in `application`; FMP not
  registered yet (Settings shows which providers are usable).
- ✅ Alpha Vantage adapter (`infrastructure/src/providers/alpha_vantage.rs`): SYMBOL_SEARCH, exact
  `<TICKER>.LON` match only; errors in HTTP 200 bodies detected; key cut out of error messages;
  tickers checked before sending; fixtures in `src-tauri/fixtures/alpha_vantage/` (recorded with
  the public `demo` key).
- ✅ API budget in the domain (`core/services/budget.rs`): per day (UTC) and per minute; lookups
  leave a reserve for price refreshes (a fifth of the day, at most 5); over the minute limit →
  wait, over the day → refused with the reason. Ledger of every call in SQLite (`api_call`),
  recorded before sending. Calls left today in the top bar.
- ✅ **API queue** (`application/market_data/queue.rs`): every provider call goes through it, one at a
  time per provider; calls are spaced by the provider's burst limit (Alpha Vantage: 1 request per
  second → 1.5 s apart), then the per-minute and daily budget. A "too fast" answer
  (`ProviderError::Busy`, told apart from the daily limit although Alpha Vantage's message
  mentions both) backs off 2 s, 4 s… up to a minute and the same request is sent again. The
  queue says how long to wait; the background loop waits (and can be stopped).
- ✅ **Ticker lookup** (`application/market_data/identify_tickers.rs`, the *Look up N tickers ·
  N calls* button in the Holdings header, shown only while some ticker hasn't been looked up;
  progress panel only during a run, then only if something needs attention): says the cost first, looks each ticker up once (cache `ticker_info`, found or not),
  waits for the minute limit, stops on the day's budget or a rate-limit answer, skips a failing
  ticker. Fills the name (if still the ticker), kind (ETF / investment trust / share) and a
  guessed asset class (if unclassified) — never what I set myself. New imports reuse the cache.
- ⬜ Add the `ETF_PROFILE` / `OVERVIEW` lookups if names alone classify badly (each costs a call).
- ✅ **Price refresh** (`application/market_data/refresh_prices.rs`, *Refresh prices · N calls*
  in the Portfolio header, shown only when a quote is due): GLOBAL_QUOTE per provider symbol
  found by the ticker lookup, through the same queue and budget (prices may use the whole day,
  lookups can't touch their reserve). Quote cache in SQLite (`quote`), fresh for 6 hours
  (`core/services/prices.rs`). Pence / pounds check against the last price (a quote ~100× off
  is read in the other unit). A newer price (e.g. a same-day import) is never replaced by an
  older quote. The button's tooltip lists what isn't covered (not looked up / not listed).
- ✅ Background jobs share one runner (`src-tauri/src/commands/market.rs`, `RunStep` /
  `Control` in `application/market_data/run.rs`) and one UI helper (`src/run.tsx`).
- ⬜ Check the price refresh on the real key: the currency Alpha Vantage gives for each LSE line,
  and whether tickers with no quote should be cached as "no quote" (they're asked again each run).
- ✅ **Price history** (backend only; its UI comes with phases 3 and 5): full daily history is
  premium on Alpha Vantage, so it uses TIME_SERIES_WEEKLY_ADJUSTED (dips) and MONTHLY_ADJUSTED
  (backtests): free, whole history (IBM back to 1999), adjusted closes. Port `history(symbol,
  Interval)` + `lse_symbol(ticker)` (no lookup call needed), cache `history_series` /
  `history_bar` (migration 5), fresh 20 h (weekly) / 7 days (monthly), `core/services/history.rs`
  cleans bars (sort, dedup, ~100× pence/pound glitches). Job `FetchHistory` (`want` / `plan` /
  `step`, budget feature `history`), commands `history_plan` / `history_start` / `history_stop`,
  event `history`. Fixtures recorded with the demo key (IBM).
- ✅ **API log** (`ApiLog` port in `core/ports/api_log.rs`, file adapter
  `infrastructure/src/logging/apilog.rs`): `<data dir>/logs/api.log`, rotated to `api.log.1` past
  5 MB, last 300 entries in memory, `apikey=` redacted. The queue writes every call (what was asked,
  what came back, how long it took), error, "too fast" back-off, wait over 3 s for the
  per-minute limit and refusal; a run's start logs its cache hits (tickers already looked up,
  quotes still fresh). Each entry goes to the window as an `api-log` event
  (`src-tauri/src/apilog.rs`).
- ✅ **API tab** (`ApiView.tsx`, query `market_data/status.rs`, command `api_status`): per provider,
  calls left today with a bar split by feature and the lookups' reserve, use per feature, today's
  calls on a 24 h UTC strip, when the day resets; the queue (sending / backing off / next call
  in…, calls in the last minute, each job running or waiting its turn); the caches (tickers found
  / not listed, quotes fresh); since the app started: calls, failures, refusals, cache hits and
  hit rate; the log. The top bar's calls left follow each log entry (click: API tab, or Settings
  without a key). `?demo&tab=api` has sample data.
  Learned: the session counts live in the queue (the one caller of providers); per-feature use
  today comes from the ledger (`calls_per_feature_since`).
- ✅ "Test key · 1 call" in Settings (port `test_key()`: GLOBAL_QUOTE IBM), through the queue and
  budget (feature `key_test`), logged; says whether the key works, was refused or hit the limit.
- ✅ Holdings the provider doesn't cover (UK OEICs, no ticker): a *manual price* badge in the
  table with the reason (`coverage` on each row, `GetPortfolio::with_coverage`).
- ✅ FMP adapter (`infrastructure/src/providers/fmp.rs`): `search-symbol` (exact `<TICKER>.L`),
  `quote`, `historical-price-eod/dividend-adjusted` (daily → last day of each week / month; close
  = adjusted close), errors by HTTP status and body, key cut out of messages. Registered and
  selectable in Settings. Fixtures recorded 2026-11-29 (`src-tauri/fixtures/fmp/`).
- ✅ FMP free plan checked on the real key: `search-symbol` finds London lines (VUSA.L in GBP,
  ULVR.L in GBp), but `quote` and the history answer **402 for every `.L` symbol**: no London
  prices without a paid plan. The adapter says so in plain words and Settings warns about it;
  Alpha Vantage stays the provider for this app.

## Phase 3 — Strategies ✅ (2026-11-29)

- ✅ `Strategy` entity (`core/entities/strategy.rs`): target weights per asset class (must add up to
  100 ± 0.1, so twelfths and thirds written to 2 decimals pass), rebalancing band in points; ids
  `lib:<key>` / `own:<n>`. The followed strategy is in `settings.json` (`followed_strategy`,
  default 7Twelve); deleting a followed strategy of mine falls back to it.
- ✅ Drift (`core/services/drift.rs`): target vs now per class, drift in points, outside the band,
  £ to buy / sell to be back on target; classes held without a target count as target 0. Panel
  under the holdings on the Portfolio tab (`DriftPanel.tsx`), with a *rebalance* badge.
- ✅ Library (`core/services/strategy_library.rs`): 7Twelve, Classic 60/40, Three-fund, All
  Weather, Permanent Portfolio, Golden Butterfly, Swensen, Coffeehouse, Ivy, mapped onto the app's
  asset classes for a UK ISA (description says how), with links (portfoliocharts.com pages and
  Bridgewater checked live; Bogleheads refuses bots: links kept). One example UK-listed ETF per
  asset class, also its backtest proxy. Weak stand-ins to revisit: natural resources = SPGP (gold
  miners only), developed ex-US = VERX (Europe ex-UK only); CMOP / WLDS / ERNS tickers to confirm
  with the ticker lookup.
- ✅ Backtest (`core/services/backtest.rs`): monthly adjusted closes (dividends reinvested), every
  strategy over the same months, rebalanced when a class leaves its band; CAGR, volatility, worst
  fall, Sharpe (risk-free = the cash fund's growth over the period), rebalances. *My portfolio* =
  my current allocation by class, rebalanced with the followed strategy's band (classes with no
  fund, e.g. multi-asset, left out and said). `application/backtests.rs`: tickers needed, plan
  (cost), run (reads the cache only, says which strategies lack history). Strategies tab: up to 4
  strategies + my portfolio, start year, *Fetch history · N calls* (the history job), growth chart
  (`GrowthChart.tsx`: one axis, series slots 1–5 of the reference palette validated light/dark,
  portfolio in the text colour, end labels, crosshair tooltip) and a metrics table.
- ✅ Strategy editor: copy a famous one or start new; classes and weights (total shown), band,
  notes; saved in SQLite (`strategy`, `strategy_target`, migration 6). Links open in the default
  browser (`open_link`, http(s) only).
- ⬜ Check on the real key which example ETFs Alpha Vantage has monthly history for (LSE
  coverage varies); swap the ones it lacks.

## Phase 4 — Notifications ✅ (2026-11-29)

- ✅ `Notifier` port (`core/ports`), SMTP adapter `infrastructure/email/smtp.rs` (`lettre`,
  rustls + webpki roots; STARTTLS 587 or TLS 465; password from the keychain entry
  `smtp_password` for each send, cut out of errors). Email settings (server, security, port,
  user, from, to) in `settings.json` (`email`), password never in a file. *Send test email*.
- ✅ Alert rules (`core/entities/alert.rs`, `core/services/alerts.rs`): price at or above / at or
  below a £ threshold (a holding's latest price), time to rebalance (outside the followed
  strategy's band; the email lists what to buy / sell), dip in a stable instrument (score ≥ N,
  from the opportunity scan). Each rule has a cooldown (not sent again within N hours). Stored in
  SQLite (`alert_rule`, `alert_event`: migration 7). One email per check with everything that
  fired, the data behind it, and the "never places orders" footer.
- ✅ Scheduler (`src-tauri/src/scheduler.rs`): while the app runs, every N minutes (5 min – 24
  h; first check a minute after start or a settings change); quiet hours (local time, may wrap
  past midnight) hold alerts until they end; optionally refreshes the portfolio's prices first
  (through the API budget). Results go to the window as `alerts` events.
- ✅ Notifications tab: email, schedule, rules (on/off, add, delete), *Check now* (ignores quiet
  hours), next check, recent alerts (sent / not sent and why).
- ✅ Quick email setup: one address → the provider's SMTP server (presets in
  `core/src/services/email_presets.rs`: Gmail, iCloud, Yahoo, Fastmail, Outlook.com), its
  app-password page opened in the default browser, the password pasted to the keychain, a test
  email sent; a refused login says what the provider needs.
- ⬜ Check with a real SMTP account (Gmail / Outlook app password): needs the user's app password.
- ✅ Tray icon (`src-tauri/src/tray.rs`): while scheduled checks are on, closing the window hides
  it to the tray and checks keep running; the tray menu shows the window, checks now or quits.
  Without a tray (no StatusNotifier host), closing quits as before.
- ⬜ Check the tray on the desktop (KDE / GNOME with the AppIndicator extension).

## Phase 5 — Opportunity explorer ✅ (2026-11-29)

- ✅ Watchlist (`watch_item`, migration 8) with suggestions (`core/services/watchlist.rs`:
  large, long-established LSE payers and broad ETFs; a starting point, not a recommendation);
  optionally my holdings too.
- ✅ Dip detection (`core/services/dips.rs`), from weekly adjusted closes: % below the 52-week
  high and the 40-week (≈ 200-day) average, normal volatility (3 years of weekly returns ending
  a quarter ago), rarity (share of its past weeks less far below their 52-week high), 4-week
  change (still falling?). *Stable*: ≤ 25% volatility and 5+ years of history. *Flagged*:
  stable, ≥ 10% below the high, rarer than 80% of its weeks. Score 0–100 = depth 40 + rarity 40
  + calm 20. Every row lists its reasons.
- ✅ Scan from the cache only (no calls); missing weekly histories fetched by the history job
  (*Fetch history · N calls*, one each, kept 20 h). The scan is the alert rules' dip source.
- ✅ Opportunities tab: table by score (dip badge, not-stable badge), the selected instrument's
  3-year weekly chart (price, 40-week average, 52-week high) with hover, watchlist, suggestions.
- ⬜ Check on the real key which suggestions Alpha Vantage has weekly history for.
- ⬜ More filters (dividend record, size) once a provider gives fundamentals on the free plan.

## Phase 6 — Trackers ✅ (2026-11-29)

- ✅ Catalogue of trackers I can buy, **no API calls**: 102 bundled (`src-tauri/data/trackers.json`,
  compiled in): 78 LSE ETFs (Vanguard, iShares, SPDR, Xtrackers, Invesco, HSBC) and 24 index
  funds (OEICs, no ticker), each with index, asset class, acc/dist, approximate ongoing charge.
  Hand-made: the Scottish Widows share dealing range is only visible when logged in (the public
  fund centre / ETF Quicklist pages return "Error 1007"), so the list says it isn't checked
  against the platform. Missing ones can be added (`tracker` table, migration 9); search and
  filters (kind, asset class, issuer); *Watch* sends an ETF to the Opportunities watchlist.
- ✅ My trackers: holdings that are ETFs, or funds in the catalogue / named like index funds.
  Only their weekly histories are fetched (the history job, one call each, shared with the
  Opportunities cache); performance from the cache (`core/services/performance.rs`): 1-year
  return, 3/5/10-year and since-start yearly returns, 3-year volatility, worst fall and when,
  distance from the high. Chart of what my current units would have been worth (1y–All).
- ✅ Trackers tab (`src/TrackersView.tsx`), demo data (`?demo&tab=trackers`).
- ⬜ Fetch my 14 trackers' history on the real key (14 calls) and check each has data.
- ⬜ Compare the catalogue with the platform's search (logged in, by me) and add what's missing.
- ⬜ Index funds (OEICs) have no exchange price: a provider with UK fund prices would be needed.

## Phase 7 — Provider fallback, daily prices ✅ (2026-11-29)

- ✅ EODHD adapter (`infrastructure/src/providers/eodhd.rs`): free plan 20 calls a day, London
  end-of-day prices of a year back; one daily `eod` call per history, the last close as the
  quote. Fixtures recorded with EODHD's demo key (`fixtures/eodhd/`).
- ✅ Fallback chain for prices and histories (`market_data/fallback.rs`): active provider, then
  the others with a key (Alpha Vantage, EODHD, FMP). Out of budget → next one without a call;
  daily limit / plan refusal / bad key → left out until midnight UTC / for an hour; nothing for
  the symbol → next one. Plans show the chain and the calls left on all of it (`via`).
- ✅ Histories from several providers spliced (`core/services/history.rs::splice`).
- ✅ Daily interval (`Interval::Daily`): Alpha Vantage `TIME_SERIES_DAILY` (100 days, unadjusted),
  EODHD (a year, adjusted), FMP.
- ✅ Trackers tab: *Refresh prices*, *Daily prices* and *Fetch history* always shown (disabled
  with the reason when up to date or out of calls); chart ranges All / 10y / 5y / 1y / 6m / 1m /
  1w, daily closes up to 6 months when they reach back far enough.
- ⬜ Get a free EODHD key (eodhd.com) and save it in Settings; check a London price comes back
  (the demo key can't show it: London symbols are refused on it).

## Phase 8 — Every provider used, no provider to choose ✅ (2026-11-30)

- ✅ No active provider: Settings lists the providers, each with its key (*Get a free key* opens
  its sign-up page), budget and what it's asked first for. `active_provider` is gone from the
  settings (older files still load).
- ✅ Each request asks the provider best at it first (`MarketRequest::provider_order`): lookups
  FMP, latest prices and daily closes EODHD, weekly / monthly histories Alpha Vantage; then the
  others, within each one's budget (`fallback.rs`).
- ✅ Ticker lookups fall back too; "not on the LSE" from one provider passes to the next, and is
  saved as "not listed" once every provider asked said so.
- ✅ Top bar: the calls left on all the providers with a key together.
- ✅ EODHD key saved; checked live: VUSA.LSE 106.7 (pounds, like Alpha Vantage's VUSA.LON).
- ❌ Stooq tried and dropped: downloads need a key the key page doesn't give, and answer "Access
  denied" even in a browser.
- ⬜ The 5 calls kept for price refreshes are kept on every provider; with prices on EODHD first,
  Alpha Vantage's reserve could go to histories.
- ⬜ Check on my tickers that FMP's search finds the same London lines as Alpha Vantage's (not
  checked live yet; a ticker FMP doesn't list passes to Alpha Vantage).
