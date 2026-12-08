# investment-app

Desktop app (Tauri + SolidJS) to manage my **Scottish Widows Stocks & Shares ISA**: see what I
hold, compare it with well-known strategies, and get told when to buy or sell. The app never
places orders: I place them myself on my Scottish Widows account.

What's built and what's next: [`plans/roadmap.md`](plans/roadmap.md).

## Run

```sh
npm install
npm run tauri dev      # development (Vite HMR for the UI; the backend restarts on save)
npm run tauri build    # AppImage / RPM in src-tauri/target/release/bundle/
```

The UI without the backend, in a browser, with sample data: `npm run dev`, then open
`http://localhost:1421/?demo` (`?demo=empty` for no holdings, `&tab=settings` or `&tab=api` to open a tab).

Tests: `cargo test --workspace` in `src-tauri/`.

## Use

1. **Settings**: paste an API key for each provider you have: Alpha Vantage (25 calls a day),
   EODHD (20 a day) and FMP (250 a day), all free. Each provider's panel has a *Get a free key*
   button that opens its sign-up / key page in your browser. Keys are saved in the system keychain
   (KWallet / Secret Service), never in a file. There's no provider to choose: every one with a key
   is used, each within its own budget (calls per day / minute, editable), and each request asks
   the one best at it first: ticker lookups FMP, latest prices and daily closes EODHD, weekly and
   monthly histories Alpha Vantage (the only one with the whole history). When one is out of
   calls (or refuses, or has nothing), the next one is asked. The top bar shows the calls left on
   all of them. Without a saved key, the `ALPHAVANTAGE_API_KEY` / `EODHD_API_KEY` / `FMP_API_KEY`
   environment variables are used.
2. **Portfolio → Import Scottish Widows portfolio…**: the share dealing site opens in your
   default browser and the import panel opens in the app. Log in (the app never sees your
   credentials), open the account valuation and click its export, then pick the downloaded file in
   the panel, check the preview and import. While the panel is open the app watches your
   downloads folder: when the export lands there it is checked (a new `.csv` with exactly the
   Scottish Widows columns, every row readable) and the preview opens by itself. Other CSV files
   downloaded meanwhile are ignored, and the panel says why.
3. **Look up N tickers** (Holdings header, shown only when some ticker hasn't been looked up):
   the export only has tickers (`VUSA`…). It asks the providers once per ticker (FMP first; the button shows
   the cost; hover it for details) for the full name, the kind
   (ETF, investment trust…) and a guessed asset class. Names, kinds and classes you've set
   yourself are never changed. The top bar shows the API calls left today.
   Any other CSV of holdings works too: the header row is found by itself and the columns can be
   corrected. Importing again later updates units, prices and book costs, and keeps what you set by
   hand (name, asset class, kind, notes). After the first import, give each holding its asset
   class (and a full name if you like): imports only have tickers.
4. **Refresh prices · N calls** (Portfolio header, shown only when a price is due): the latest
   price of every looked-up ticker (EODHD first, then the others), one call each, through the same API
   budget. A ticker fetched in the last 6 hours isn't asked again. Hover the button for what it
   costs and which holdings it can't price (those keep their imported or typed price).
5. Or **Add holding** by hand. Click a row to edit or delete it. Cash is a holding of kind *Cash*
   with its £ amount.
6. **API** tab: what the provider calls are spent on. Calls left today (split by feature, with
   the reserve kept for price refreshes), today's calls on a 24 h strip, the queue (a job waiting
   its turn, a "too fast" back-off), the caches and how many requests they answered, and the
   log of every call. Clicking the budget in the top bar opens it.
7. **Strategies** tab: the famous strategies (7Twelve, 60/40, three-fund, All Weather,
   Permanent, Golden Butterfly, Swensen, Coffeehouse, Ivy) and your own. Each shows its
   description, links, target weights and an example UK-listed fund per asset class. *Follow
   this strategy* sets what the Portfolio tab's drift panel (and the rebalance alert) measure
   against. *Copy and edit* or *New* makes your own. The backtest compares up to 4 strategies and
   your current allocation on monthly prices (dividends reinvested, rebalanced at each band):
   growth of £10,000, yearly growth, volatility, worst fall, Sharpe. Missing histories are
   fetched first (*Fetch history · N calls*); after that it costs nothing.
8. **Trackers** tab: your trackers (ETFs and index funds you hold) with their returns over 1, 3,
   5 and 10 years, volatility and worst fall, and a chart of what your current units would have
   been worth (All, 10y, 5y, 1y, 6m, 1m, 1w). *Refresh prices*, *Fetch history* (weekly, the whole
   history) and *Daily prices* (a year or less, for the 6m / 1m / 1w charts) cost one call per
   tracker; hover them for the providers asked and the calls left.
   Below, *What I can buy*: ~100 LSE tracker ETFs and index funds (bundled, no API calls) to
   search and filter; add any that's missing. Not checked against the Scottish Widows platform.
9. **Opportunities** tab: your watchlist (plus your holdings) scanned for big falls in normally
   calm instruments, scored with the reasons and a 3-year chart. Fetching weekly histories costs
   one call per instrument; the scan itself is free.
10. **Notifications** tab: **Quick email setup**: type your address (Gmail, iCloud, Yahoo, Fastmail,
   Outlook.com are recognised), open the provider's app-password page in your browser, paste the
   password, and a test email is sent. Or fill in any SMTP account by hand (password in the keychain), how often to check and
   quiet hours, and alert rules (price thresholds, time to rebalance, dips). Checks run while the
   app runs: with checks on, closing the window hides it to the tray (quit from the tray menu);
   each email says why. The app never places orders.
11. The tiles show the total value, the gain on the holdings that have a book cost, the equity /
   bonds split and how old the prices are. The right panel shows the split by asset family
   (colour-coded: blue equity, orange bonds, green cash, yellow gold & commodities, pink
   property, violet multi-asset) and by asset class.

## Layout

```
src/                      SolidJS UI
  App.tsx                 top bar + tabs
  PortfolioView.tsx       tiles, holdings table, allocation
  HoldingForm.tsx         add / edit / delete a holding
  ImportPanel.tsx         CSV import with column mapping and preview
  AllocationChart.tsx     split by asset class
  StrategiesView.tsx      strategies, editor, backtest (GrowthChart.tsx)
  DriftPanel.tsx          drift from the followed strategy (Portfolio tab)
  TrackersView.tsx        my trackers' performance and chart, the catalogue of trackers
  OpportunitiesView.tsx   watchlist, dip scan, instrument chart
  NotificationsView.tsx   email, schedule, alert rules, recent alerts
  SettingsView.tsx        provider, API keys, budget limits, appearance
  ApiView.tsx             API tab: budget, use per feature, queue, caches, log
  api.ts                  typed bindings for every Tauri command
  ui/                     UI kit (Ark UI + Panda recipes) and shared styles
  fixtures/               sample data for ?demo
src-tauri/                Cargo workspace
  core/                   domain: entities, value objects, services, ports (no I/O)
  application/            use cases (commands/, queries/), DTOs, CSV import
  infrastructure/         SQLite, settings file, keychain, clock, downloads folder, logging/ (API log),
                          providers/ (Alpha Vantage, EODHD, FMP), email/ (SMTP)
  src/                    Tauri app: commands/, state.rs (composition root),
                          broker.rs (opens the Scottish Widows site in the browser),
                          watcher.rs (downloads watch), commands/market.rs (ticker lookups,
                          price refresh: one background runner; api_status), apilog.rs (log →
                          `api-log` events), scheduler.rs (alert checks while the app runs),
                          tray.rs (tray icon; close hides to it while checks are on)
plans/roadmap.md          the plan and its progress
```

## Data files (`~/.local/share/investment-app/`)

- `investment.db`: SQLite, the holdings (amounts stored as decimal text). Schema changes are
  migrations in `src-tauri/infrastructure/src/persistence/sqlite.rs`.
  It also keeps `ticker_info` (what the provider said about each ticker, asked once) and
  `api_call` (every call made to a provider, for the API budget) and `quote` (the latest
  quote per provider symbol), `history_series` / `history_bar` (daily, weekly and monthly price
  histories, per provider), `strategy` / `strategy_target` (my strategies), `alert_rule` / `alert_event`
  (alert rules and the alerts sent), `watch_item` (the opportunity watchlist), `tracker` (trackers I added to the catalogue).
- `settings.json`: budget limits per provider, followed strategy, email settings (no
  password) and alert schedule. No secrets: the API keys and the SMTP password are in the system
  keychain.
- `logs/api.log`: one line per provider call, error, back-off, long wait, refusal and cache hit
  (`<UTC time> <provider> <KIND> <feature> <message>`); moved to `api.log.1` past 5 MB. Keys are
  never written (`apikey=` is redacted).

## Licence

[MIT](LICENSE) © 2026 HugoBroudeur.
