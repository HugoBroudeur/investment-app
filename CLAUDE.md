# investment-app

A personal desktop app for managing my **Scottish Widows Stocks & Shares ISA** portfolio. It
shows what I hold, compares it with well-known investment strategies, watches prices, and tells
me (by email) when it is a good time to buy or sell.

**The app never places orders.** Scottish Widows has no public trading API: the app produces
signals and suggestions, and I place the buy/sell orders myself on my Scottish Widows account.
Holdings come in from the share dealing valuation export (CSV) or by manual entry. The import
button opens the Scottish Widows site in my **default browser** (`src-tauri/src/broker.rs`), never
in a Tauri window; I log in, export, and pick the file. Never store, ask for, fill in or script
Scottish Widows credentials, and never automate the login. Account identifiers (the `PortCode` in
their URLs) are personal: keep them out of the repo.

Status and plan: **[`plans/roadmap.md`](plans/roadmap.md)** lists every phase with what is done and
what isn't. Read it before starting work, and update it (tick items, add new ones, note what was
learned) when work is finished and verified. Phases 1–6 are built (portfolio and
import, market data with Alpha Vantage, EODHD and FMP (every one with a key, with fallback), strategies and backtests, email alerts, the
opportunity explorer, trackers: a bundled catalogue and my trackers' histories); what's left needs the real API key or accounts and is listed there. `README.md` covers running, using, the layout
and the data files.

## Commands

- Dev: `npm run tauri dev`. UI only, in a browser with sample data: `npm run dev` →
  `http://localhost:1421/?demo` (`?demo=empty`, `&tab=strategies` / `trackers` / `opportunities` / `notifications` / `api` / `settings`). The dev server uses port **1421**
  (HMR 1422 for remote devices), not Tauri's default 1420, so it can run next to another
  Tauri app.
- Frontend build (Panda codegen + `tsc --noEmit` + Vite): `npm run build`.
- Backend build: `cargo build` in `src-tauri/`. Tests: `cargo test --workspace` in `src-tauri/`.

## Stack

- **Tauri 2** desktop app.
- **Frontend:** SolidJS + TypeScript, built with Vite; **Ark UI** (`@ark-ui/solid`) for components.
- **Backend:** Rust, in `src-tauri/`, organised in clean-architecture layers (see
  [Backend architecture](#backend-architecture)). Everything that matters lives here: market
  data, storage, strategy simulation (backtests), signal detection, scheduling and email sending.
  The frontend only displays data and calls Tauri commands.
- **Storage:** local SQLite (holdings, transactions, price history cache, strategies, alert rules,
  API budget ledger).
- **Secrets** (SMTP password, data provider API keys): OS keychain (`keyring` crate), never in
  SQLite, config files or the repo.

## Main features

1. **Portfolio** — my current holdings: units, average cost, current value, gain/loss, weight by
   holding and by asset class, and drift from the target allocation of the strategy I follow.
2. **Strategy maker** — I currently follow the **7/12 portfolio** (Craig Israelsen: 12 funds in
   equal weights across 7 asset classes). The page lets me explore other famous strategies, e.g.
   60/40, Bogleheads three-fund, Ray Dalio's All Weather, Harry Browne's Permanent Portfolio,
   Golden Butterfly, Swensen/Yale, Coffeehouse, Ivy/Faber. For each one:
   - a description and links to its documentation (original source, Bogleheads wiki,
     portfoliocharts.com, etc.);
   - an example portfolio made of real funds/ETFs I could actually buy in a UK ISA;
   - a simulation (backtest) over a chosen period, with rebalancing, comparing it against my own
     portfolio over time (growth, CAGR, volatility, max drawdown, Sharpe);
   - building or editing my own strategy (target weights per asset class / fund).
3. **Notifications** — configure email alerts telling me when to buy or sell: price thresholds,
   drift from target allocation beyond a band (rebalancing), dips found by the opportunity
   explorer. SMTP settings, recipient, frequency, quiet hours, and a "send test email" button.
4. **Opportunity explorer** — finds big dips in *stable* stocks/funds: a large drop (e.g. from the
   52-week high or recent moving average) in something that is normally low-volatility, large,
   long-established and/or a steady dividend payer. Shows why each one was flagged and its history,
   so I can judge it myself.

## Domain notes

- UK ISA: currency is GBP; tax year runs 6 April – 5 April; annual allowance (£20,000 in 2026)
  — track contributions against it. No capital gains or dividend tax inside the ISA.
- Instruments are identified by ISIN (and SEDOL / LSE ticker where relevant). Each provider spells
  tickers its own way (Alpha Vantage `VWRL.LON`, FMP `VWRL.L`), so an instrument keeps one symbol
  per provider. Many Scottish Widows holdings are funds/OEICs priced once a day, not traded
  intraday.
- Money: never use floating point for amounts held or traded; use decimal types
  (`rust_decimal` in Rust, strings/decimal-safe handling on the TS side). Floats are fine inside
  simulations and statistics.
- Signals are suggestions for me alone, not financial advice; the UI should show the reasoning
  and data behind each signal, not just "buy"/"sell".

## Backend architecture

Clean architecture / DDD, after [v-checha/nestjs-template](https://github.com/v-checha/nestjs-template)
(`core` → `application` → `infrastructure` / `presentation`), translated to Rust as a **Cargo
workspace**. Each layer is its own crate, so the compiler enforces the dependency rule.
**Dependencies point inward only:** `core` depends on nothing in the app; `application` depends on
`core`; `infrastructure` implements `core`'s ports; the Tauri app (presentation) wires everything
together.

```
src-tauri/
  Cargo.toml              workspace + the Tauri app crate (presentation)
  core/                   crate `invest-core`: the domain. Pure Rust, no I/O, no async runtime, no serde_json/HTTP/SQL
    src/entities/         Portfolio, Holding, Instrument, Strategy, AlertRule, Transaction…
    src/value_objects/    Money, Isin, Symbol, ProviderId, Percent, DateRange, ApiCost…
    src/services/         domain services: backtest, rebalancing/drift, signals, dip detection, budget rules
    src/ports/            traits the outside world implements (see below)
    src/errors.rs         domain errors (thiserror)
  application/            crate `invest-application`: use cases
    src/commands/         change things: ImportHoldings, SaveStrategy, UpdateSettings, SaveAlertRule…
    src/queries/          read things: GetPortfolio, RunBacktest, ScanOpportunities, GetApiBudget…
    src/market_data/      the MarketDataService: cache → budget → provider, plus the request queue
    src/dto/ + mappers/   what use cases return (no entity leaks to presentation)
  infrastructure/         crate `invest-infrastructure`: adapters for core's ports
    src/providers/alpha_vantage/   REST client + JSON → domain mappers (default provider)
    src/providers/eodhd/           EODHD, same port (the free fallback with London prices)
    src/providers/fmp/             Financial Modeling Prep, same port
    src/providers/bars.rs          daily bars → weekly / monthly, last close (EODHD)
    src/persistence/sqlite/        repositories, price cache, budget ledger (sqlx or rusqlite + migrations)
    src/secrets/keyring.rs         SecretStore
    src/email/smtp.rs              Notifier (lettre)
    src/logging/apilog.rs          API log file
  src/                    presentation: Tauri commands, events, request/response types for api.ts,
                          and the composition root (state.rs) that builds the adapters and use cases
```

Rules:
- **Ports are traits in `core/src/ports/`**, e.g. `MarketDataProvider`, `PortfolioRepository`,
  `StrategyRepository`, `PriceCache`, `BudgetLedger`, `SecretStore`, `Notifier`, `Clock`. Use
  cases take them as `Arc<dyn Trait>` (async ports use `async_trait` so they stay object-safe).
  This is the Rust equivalent of the template's DI tokens: wiring happens once, in the
  presentation crate's composition root.
- Domain types never carry provider JSON, SQL rows or Tauri types. Each adapter maps to and from
  domain types in its own `mapper.rs` (like the template's `mapToModel`).
- Domain services and use cases are tested with in-memory fakes of the ports (`core` and
  `application` tests never touch the network or disk). Adapters are tested against recorded
  responses in `src-tauri/fixtures/<provider>/`.
- One error type per layer; infrastructure errors are mapped into application errors before
  they reach presentation, and presentation turns them into messages the UI can show.

## Market data providers

There is no provider to choose: **Alpha Vantage**, **EODHD** and **Financial Modeling Prep** are
all used when they have a key, each within its own budget, in the order that suits each request
(below). Adding a provider means adding one
adapter in `infrastructure/src/providers/` and registering it in the composition root. Nothing in
`core` or `application` changes.

### The `MarketDataProvider` port

Defined in `core` in domain terms, never in a provider's terms:
- `id()` → `ProviderId`, and `capabilities()`: which data it can give (quote, daily history,
  adjusted history, dividends, search, profile/fundamentals), how far back, and which markets.
- Data methods such as `quote(symbol)`, `daily_history(symbol, range)`, `dividends(symbol)`,
  `search(query)`, `profile(symbol)`. A method a provider doesn't support returns
  `Unsupported` rather than a guess.
- `cost(&request)` → `ApiCost`: what a request will cost on this provider *before* it's sent.

The application layer's `MarketDataService` is the only caller of providers. For each request it
looks in the cache, then checks the budget, then calls the request's providers in turn (or queues the request),
then records the cost and stores the result. Providers know nothing about caching or budgets.

**Order and fallback** (`core::ports::MarketRequest::provider_order`, `application/src/market_data/fallback.rs`,
`registry.rs`): every request (ticker lookup, latest price, history) goes down a chain, the
providers with a key in the request's order, picked to spend the free budgets where each provider
is best:
- ticker lookups: FMP, Alpha Vantage, EODHD (FMP's 250 calls a day; its search finds LSE lines);
- latest prices and daily closes: EODHD, Alpha Vantage, FMP (EODHD's last close; a year of
  dividend-adjusted dailies);
- weekly / monthly histories: Alpha Vantage, EODHD, FMP (only Alpha Vantage has the whole history).
The next one is tried when one is out of its day's budget (skipped without a call or a log line),
answers a daily limit / plan refusal / bad key (then left out of the chain until midnight UTC or
for an hour), or has nothing for the symbol (a lookup that no provider lists is saved as "not
listed" under each that said so). Quotes and histories are cached per provider; a ticker is
fresh if any provider has it fresh, and histories from several providers are joined by
`core::services::history::splice` (the longest, continued with the newest bars, scaled where they
meet). The top bar shows the budget of all the providers with a key together.

When no provider covers a holding (common for UK OEICs), the app says so and falls back to a
price I enter by hand. It never fails silently.

### Alpha Vantage

- REST: `https://www.alphavantage.co/query?function=<FUNCTION>&symbol=…&apikey=…`. LSE symbols
  use the `.LON` suffix. Errors and rate-limit hits come back as **HTTP 200** with a `"Note"`,
  `"Information"` or `"Error Message"` field. The adapter must detect them and treat them as errors,
  not as empty data.
- Free plan: about **25 requests a day**, and some functions or options are premium-only
  (e.g. adjusted daily series, full-length history). Confirm the current rules on alphavantage.co.
  With so few calls, the cache and budget matter a lot.

### EODHD

- REST: `https://eodhd.com/api/<endpoint>/<SYMBOL>.LSE?api_token=…&fmt=json`. Free plan: 20 calls a
  day, end-of-day prices of a year back, London included (the demo key covers US symbols only, so
  the fixtures are AAPL). Errors are HTTP statuses (401 key, 402 day's calls used, 403 not on the
  plan, 404 unknown, 429 too fast). The adapter asks one daily `eod` call for any interval (a year
  back) and takes the last close as the latest price.

### Stooq: not used

Dropped 2026-11-30: since 2026 its downloads need a key, the key page offers none, and it answers
"Access denied" even in a browser (and a JavaScript proof-of-work check to apps, which must never
be got around).

### Financial Modeling Prep

- REST: `https://financialmodelingprep.com/stable/…?apikey=…`. Free plan: about 250 calls a day,
  a bandwidth cap over a rolling 30 days, US symbols only: checked 2026-11-29, `.L` quotes and
  history answer 402 on the free plan (search still finds them).

### API keys

- Typed into **Settings** (one key per provider, with a *Get a free key* button opening its sign-up page) and saved in the OS keychain:
  service `investment-app`, entries `alpha_vantage_api_key`, `eodhd_api_key`, and `fmp_api_key`. The backend reads
  the key through the `SecretStore` port. The frontend never sees it again after saving: Settings
  shows "set" / "not set" and a "Test key" button that costs 1 call.
- Development fallback when the keychain has no key: env vars `ALPHAVANTAGE_API_KEY`, `EODHD_API_KEY`, `FMP_API_KEY`.
- Never put a key in the repo, SQLite, `settings.json`, logs (redact `apikey=` in the API log) or
  error messages.

### API budget and cost (domain concepts)

The budget is part of the domain (`core/src/services/budget.rs` + `ApiCost` value object),
with an API log beside it. It is **per provider**:

- **ApiCost:** every request has a known cost on its provider (calls, plus the expected bytes once
  measured). It is checked against the budget before the request is sent.
- **ApiBudget:** each provider's limits (calls per day, per minute, bandwidth per 30 days) are
  editable settings with defaults, not constants. A ledger of what was spent is saved through the
  `BudgetLedger` port, so counts survive restarts. Features get **quotas** (e.g. opportunity scan,
  backtest history, portfolio refresh, alerts), with a reserve always kept for refreshing the
  portfolio and for alerts. A request over its quota is refused, with the reason and when the
  budget frees up, and is queued, never silently dropped.
- **Cache first:** every response is cached (per provider + symbol) with a freshness rule per
  kind of data. Past daily prices never change, so they are fetched once. Today's quote: minutes.
  Profiles and fundamentals: days. A cache hit costs nothing. Backtests only fetch the dates
  that are missing. Anything that would cost calls says beforehand what it will cost ("this
  backtest needs 14 calls, 9 left today on Alpha Vantage").
- **API log:** every request, cache hit, refusal and error is one line in
  `<data dir>/logs/api.log` (rotated), with the latest entries kept in memory.
- **API section in the app:** for each provider, calls used/left today (and bandwidth where it
  counts), use per feature against its quota, the queue of waiting requests, the cache hit rate
  and the latest log lines. The top bar always shows the calls left today on all the providers with a key.

### MCP servers (development only)

`.mcp.json` sets up both providers' MCP servers for Claude Code:
- **Alpha Vantage:** `https://mcp.alphavantage.co/mcp`. It uses OAuth: run `/mcp`, pick
  `alphavantage`, and enter the API key on the page that opens.
- **FMP:** `https://financialmodelingprep.com/mcp`, with the key taken from `FMP_API_KEY`.

Use them **while developing** to explore endpoints and the exact shape of their responses before
writing an adapter, to check whether a provider covers a holding (UK funds, LSE ETFs) on the free
plan, and to record responses as fixtures in `src-tauri/fixtures/<provider>/`. The app itself never
uses MCP. **MCP calls use the same free-plan quota as the app, and the app's ledger doesn't see
them.** On Alpha Vantage's 25 calls a day, that matters: one call to learn a shape, never loops
over symbols, and read recorded fixtures first.

## Conventions

Follow what the code already does. Machine-specific notes (such as a local reference app) go in
`CLAUDE.local.md`, which is gitignored and never pushed.

- **Layout:** `App.tsx` has a top bar (status, calls left on all the providers) and a row of tabs,
  each tab its own `*View.tsx`. Planned tabs: Portfolio, Strategies, Opportunities, Notifications,
  Settings, API (budget + log).
- **UI kit:** `src/ui/index.tsx` wraps Ark UI components (Button, Badge, Input, Panel, Section,
  Note, Tabs, Select, NumberField, Segment, Checkbox, FilterCombo, Collapsible…) styled with
  Panda CSS recipes from `panda.config.ts`, plus shared styles in `src/ui/styles.ts` and the themes
  in `themes.ts`. Views use the kit, never raw form elements.
- **Tables:** plain `<table>`s styled with `css()`, sortable headers (`th[data-sorted]`,
  `data-num` for right-aligned tabular numbers), with the filtering and sorting done in Rust so
  only the rows shown come back.
- **Frontend ↔ backend:** typed bindings for every Tauri command and event in `src/api.ts`.
  Backend pushes updates with events (e.g. budget changes, new log entries).
- **Data on disk:** `~/.local/share/investment-app/` (settings, SQLite database, logs).
- **Dev flow:** `npm run tauri dev` with Vite HMR. Sample data in `src/fixtures/` and a `?demo`
  mode (in `src/index.tsx`) so the UI can be worked on without spending API calls. Rust tests
  use fakes and recorded fixtures, never the live API.
- **README.md:** describes run, use, layout and every data file. Keep it up
  to date with the code.

## Verifying changes

After each change, before calling it done (see the global instructions):

1. Frontend: `npm run build` from the project root.
2. Backend: `cargo build` in `src-tauri/` (builds the whole workspace).
3. Tests: `cargo test --workspace` in `src-tauri/`.

Update this file (commands, layout) once the project is scaffolded.
