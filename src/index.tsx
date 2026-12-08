/* @refresh reload */
import { render } from "solid-js/web";
import App from "./App";
import "./index.css";
import "./themePref"; // apply the saved accent theme before the first render

const root = document.getElementById("root") as HTMLElement;

if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) {
  // UI work in a plain browser (npm run dev → http://localhost:1420/?demo), without Tauri and
  // without spending API calls: the commands are replaced by sample data (src/fixtures/).
  // ?demo=empty → no holdings yet. &tab=settings (or api) → open that tab.
  const tab = new URLSearchParams(location.search).get("tab");
  if (tab) localStorage.setItem("tab", JSON.stringify(tab));
  const which = new URLSearchParams(location.search).get("demo");
  Promise.all([import("./api"), import("./fixtures/portfolio.json"), import("./fixtures/reference.json"), import("./fixtures/settings.json")]).then(([{ api }, portfolio, reference, settings]) => {
    const p = portfolio.default as unknown as import("./api").Portfolio;
    const empty = { ...p, rows: [], holdings: 0, allocation: [], total_value: "0.00", total_gain: null, total_gain_pct: null, unvalued: 0, without_cost: 0, oldest_price: null, newest_price: null };
    const opts = (o: string[][]) => o.map(([id, label]) => ({ id, label }));
    const r = reference.default as unknown as Record<string, string[][]>;
    const s = settings.default as unknown as import("./api").Settings;
    const val = (row: import("./api").HoldingRow, k: string): number | string => {
      const v = (row as unknown as Record<string, string | null>)[k === "asset_class" ? "asset_class_label" : k];
      return k === "name" || k === "asset_class" ? String(v).toLowerCase() : v == null ? NaN : Number(v);
    };
    Object.assign(api, {
      // the real sort is in Rust: this one is only good enough for the demo
      getPortfolio: async (sort: import("./api").PortfolioSort) => {
        if (which === "empty") return empty;
        const rows = [...p.rows].sort((a, b) => {
          const x = val(a, sort.key), y = val(b, sort.key);
          if (typeof x === "number" && isNaN(x)) return 1;
          if (typeof y === "number" && isNaN(y)) return -1;
          return (x < y ? -1 : x > y ? 1 : 0) * (sort.desc ? -1 : 1);
        });
        return { ...p, rows };
      },
      referenceData: async () => ({ asset_classes: opts(r.asset_classes), kinds: opts(r.kinds), currencies: opts(r.currencies) }),
      saveHolding: async () => 1,
      deleteHolding: async () => {},
      importPreview: async () => { throw "the import preview needs the app (npm run tauri dev)"; },
      getSettings: async () => s,
      updateSettings: async () => s,
      setApiKey: async () => s,
      clearApiKey: async () => s,
      testApiKey: async () => ({ ok: true, message: "The key works: Alpha Vantage answered (IBM at 248.08 on 2026-11-27)." }),
      openBrokerInBrowser: async () => { window.open("https://www.share-dealing.personal.secure.scottishwidows.co.uk/"); },
      apiBudget: async () => ({ provider: "all", provider_name: "Alpha Vantage + EODHD", calls_per_day: 45, calls_per_minute: null, used_today: 5, left_today: 40, left_for_lookups: 31, reserved_for_prices: 9 }),
      apiStatus: async () => {
        const now = Date.now();
        const dayStart = now - (now % 86_400_000);
        const at = (minAgo: number) => Math.max(dayStart, now - minAgo * 60_000);
        const calls = [400, 398, 397, 396, 120, 119, 2].map(at);
        const budget = { provider: "alpha_vantage", provider_name: "Alpha Vantage", calls_per_day: 25, calls_per_minute: 5, used_today: 7, left_today: 18, left_for_lookups: 13, reserved_for_prices: 5 };
        const log = [
          [400, "CALL", "identify", "lookup VUSA: VUSA.LON · Vanguard S&P 500 UCITS ETF (412 ms)"],
          [398, "CALL", "identify", "lookup XEUM: not listed on the LSE (388 ms)"],
          [397, "BUSY", "identify", "lookup VHYL: too fast (1 request per second); sent again in 2.0 s"],
          [396, "CALL", "identify", "lookup VHYL: VHYL.LON · Vanguard FTSE All-World High Dividend Yield UCITS ETF (402 ms)"],
          [121, "CACHE", "prices", "12 quotes fetched less than 6 h ago: not asked again"],
          [120, "CALL", "prices", "quote VUSA.LON: 9100 on 2026-11-27 (355 ms)"],
          [119, "ERROR", "prices", "quote OLD.LON: unexpected response: no price in the answer (290 ms)"],
          [2, "CALL", "prices", "quote SGLN.LON: 5432.5 on 2026-11-28 (301 ms)"],
        ].map(([m, kind, feature, message]) => ({ at: at(m as number), provider: "alpha_vantage", kind, feature, message }));
        return {
          providers: [
            { provider: "alpha_vantage", provider_name: "Alpha Vantage", has_key: true, implemented: true, budget, calls_today: calls, day_start: dayStart,
              features: [{ feature: "prices", label: "price refresh", used_today: 3, left_today: 18 }, { feature: "identify", label: "ticker lookups", used_today: 4, left_today: 13 }],
              queue: { in_flight: false, blocked_until: null, next_call_at: null, calls_last_minute: 0 },
              session: { calls: 7, errors: 1, busy: 1, refused: 0, cache_hits: 12, hit_rate_pct: "63" },
              cache: { tickers_found: 13, tickers_not_listed: 2, quotes: 13, quotes_fresh: 12, quote_fresh_hours: 6 } },
            { provider: "fmp", provider_name: "Financial Modeling Prep", has_key: false, implemented: true, budget: { ...budget, provider: "fmp", calls_per_day: 250, used_today: 0, left_today: 250 }, calls_today: [], day_start: dayStart,
              features: [], queue: { in_flight: false, blocked_until: null, next_call_at: null, calls_last_minute: 0 },
              session: { calls: 0, errors: 0, busy: 0, refused: 0, cache_hits: 0, hit_rate_pct: null },
              cache: { tickers_found: 0, tickers_not_listed: 0, quotes: 0, quotes_fresh: 0, quote_fresh_hours: 6 } },
          ],
          log,
          log_path: "~/.local/share/investment-app/logs/api.log",
          jobs: [{ id: "identify", label: "Ticker lookup", running: false, wait_until: null }, { id: "prices", label: "Price refresh", running: true, wait_until: now + 42_000 }],
        };
      },
      onApiLog: async () => () => {},
      ...demoStrategies(),
      ...demoNotifications(),
      ...demoOpportunities(),
      ...demoTrackers(),
      identifyPlan: async () => ({ provider: "fmp", provider_name: "Financial Modeling Prep, then Alpha Vantage, then EODHD", supported: true, to_look_up: ["XEUM", "ISP6"], known: 13, calls_needed: 2, calls_left_today: 293, via: [{ provider: "fmp", name: "Financial Modeling Prep", calls_left: 250 }, { provider: "alpha_vantage", name: "Alpha Vantage", calls_left: 17 }, { provider: "eodhd", name: "EODHD", calls_left: 16 }] }),
      identifyStart: async () => {},
      identifyStop: async () => {},
      onIdentify: async () => () => {},
      pricesPlan: async () => ({ provider: "alpha_vantage", provider_name: "Alpha Vantage", supported: true, to_refresh: ["VWRL", "SGLN", "INXG"], fresh: 0, not_looked_up: ["XEUM", "ISP6"], not_covered: ["Fidelity Index US Fund P Acc"], calls_needed: 3, calls_left_today: 22, via: [{ provider: "alpha_vantage", name: "Alpha Vantage", calls_left: 22 }] }),
      pricesStart: async () => {},
      pricesStop: async () => {},
      onPrices: async () => () => {},
      startDownloadWatch: async () => {},
      stopDownloadWatch: async () => {},
      onDownloadWatch: async () => () => {},
    });
    render(() => <App />, root);
  });
} else {
  render(() => <App />, root);
}

/** Sample strategies, drift and a backtest for ?demo (the real ones come from Rust). */
function demoStrategies() {
  const t = (asset_class: string, label: string, family: string, weight_pct: string, example_ticker: string, example_name: string) => ({ asset_class, label, family, weight_pct, example_ticker, example_name });
  const us = t("us_equity", "US equity", "equity", "16.67", "VUSA", "Vanguard S&P 500 UCITS ETF");
  const strategies = [
    { id: "lib:seven_twelve", name: "7Twelve", author: "Craig Israelsen", description: "Twelve funds in equal weights across seven asset classes. Broad diversification, rebalanced back to equal twelfths.", links: [{ label: "7Twelve on portfoliocharts.com", url: "https://portfoliocharts.com/portfolios/7twelve-portfolio/" }], band_pct: "3", own: false, followed: true,
      targets: [us, t("small_cap_equity", "Small-cap equity", "equity", "8.33", "WLDS", "iShares MSCI World Small Cap UCITS ETF"), t("developed_ex_us_equity", "Developed ex-US equity", "equity", "8.33", "VERX", "Vanguard FTSE Developed Europe ex UK UCITS ETF"), t("emerging_equity", "Emerging markets equity", "equity", "8.33", "VFEM", "Vanguard FTSE Emerging Markets UCITS ETF"), t("property", "Property / REITs", "property", "8.33", "IWDP", "iShares Developed Markets Property Yield UCITS ETF"), t("natural_resources", "Natural resources", "real-assets", "8.33", "SPGP", "iShares Gold Producers UCITS ETF"), t("commodities", "Commodities", "real-assets", "8.33", "CMOP", "Invesco Bloomberg Commodity UCITS ETF"), t("government_bonds", "Government bonds (gilts)", "bonds", "8.33", "IGLT", "iShares Core UK Gilts UCITS ETF"), t("inflation_linked_bonds", "Inflation-linked bonds", "bonds", "8.33", "INXG", "iShares £ Index-Linked Gilts UCITS ETF"), t("global_bonds", "Global bonds", "bonds", "8.33", "VAGP", "Vanguard Global Aggregate Bond UCITS ETF (GBP hedged)"), t("cash", "Cash", "cash", "8.33", "ERNS", "iShares £ Ultrashort Bond UCITS ETF")] },
    { id: "lib:sixty_forty", name: "Classic 60/40", author: "Traditional balanced portfolio", description: "60% shares for growth, 40% bonds to soften the falls.", links: [], band_pct: "5", own: false, followed: false,
      targets: [t("global_equity", "Global equity", "equity", "60", "VWRL", "Vanguard FTSE All-World UCITS ETF"), t("government_bonds", "Government bonds (gilts)", "bonds", "40", "IGLT", "iShares Core UK Gilts UCITS ETF")] },
    { id: "lib:permanent", name: "Permanent Portfolio", author: "Harry Browne", description: "Four equal parts, one for each economic season.", links: [], band_pct: "10", own: false, followed: false,
      targets: [t("global_equity", "Global equity", "equity", "25", "VWRL", "Vanguard FTSE All-World UCITS ETF"), t("government_bonds", "Government bonds (gilts)", "bonds", "25", "IGLT", "iShares Core UK Gilts UCITS ETF"), t("gold", "Gold", "real-assets", "25", "SGLN", "iShares Physical Gold ETC"), t("cash", "Cash", "cash", "25", "ERNS", "iShares £ Ultrashort Bond UCITS ETF")] },
  ];
  const months: string[] = [];
  for (let y = 2010; y <= 2026; y++) for (let m = 1; m <= 12 && !(y === 2026 && m > 10); m++) months.push(`${y}-${String(m).padStart(2, "0")}`);
  const walk = (drift: number, vol: number, seed: number) => { let v = 1, s = seed; return months.map((_, i) => { if (i) { s = (s * 9301 + 49297) % 233280; v *= 1 + drift + vol * (s / 233280 - 0.5); } return Math.round(v * 1e4) / 1e4; }); };
  const series = (id: string, name: string, values: number[], cagr: number, vol: number, dd: number, sharpe: number, reb: number) => ({ id, name, values, cagr_pct: cagr, volatility_pct: vol, max_drawdown_pct: dd, sharpe, rebalances: reb, left_out: [] as string[] });
  return {
    listStrategies: async () => strategies,
    followStrategy: async () => {},
    saveStrategy: async (s: { name: string }) => ({ ...strategies[1], id: "own:1", name: s.name, own: true }),
    deleteStrategy: async () => {},
    getDrift: async () => ({ strategy_id: "lib:seven_twelve", strategy_name: "7Twelve", band_pct: "3", total_value: "52340.12", max_drift_pct: "6.20", needs_rebalancing: true, unclassified_pct: "0.00",
      rows: [["us_equity", "US equity", "equity", "16.67", "22.87", "6.20", true, "-3245.10"], ["emerging_equity", "Emerging markets equity", "equity", "8.33", "6.10", "-2.23", false, "1167.18"], ["government_bonds", "Government bonds (gilts)", "bonds", "8.33", "4.12", "-4.21", true, "2203.52"], ["gold", "Gold", "real-assets", "0.00", "1.30", "1.30", false, "-680.42"]]
        .map(([asset_class, label, family, target_pct, actual_pct, drift_pct, outside_band, trade]) => ({ asset_class, label, family, target_pct, actual_pct, drift_pct, outside_band, trade })) }),
    backtestPlan: async () => ({ provider: "alpha_vantage", provider_name: "Alpha Vantage", supported: true, interval: "monthly", to_fetch: ["SGLN"], fresh: 11, stale: 0, calls_needed: 1, calls_left_today: 18 }),
    backtestTickers: async () => ["SGLN"],
    runBacktest: async () => ({ months, risk_free_pct: 1.2, risk_free_from: "ERNS", proxies: [],
      series: [series("lib:seven_twelve", "7Twelve", walk(0.005, 0.05, 7), 6.1, 9.8, 18.4, 0.5, 31), series("lib:sixty_forty", "Classic 60/40", walk(0.006, 0.06, 3), 7.2, 10.9, 16.9, 0.55, 12), series("portfolio", "My portfolio", walk(0.007, 0.08, 11), 8.4, 13.5, 24.0, 0.53, 18)],
      skipped: [{ id: "lib:permanent", name: "Permanent Portfolio", reason: "no price history yet for SGLN" }] }),
    historyStart: async () => {},
    historyStop: async () => {},
    onHistory: async () => () => {},
    openUrl: async (u: string) => { window.open(u); },
  };
}

/** Sample email settings, rules and alerts for ?demo. */
function demoNotifications() {
  // &email=none → email not set up yet (the quick setup open)
  const none = new URLSearchParams(location.search).get("email") === "none";
  const settings = none
    ? { smtp_host: "", smtp_port: 0, security: "starttls" as const, username: "", from: "me@gmail.com", to: "", password_set: false, enabled: false, every_minutes: 60, quiet_from_hour: 22, quiet_to_hour: 7, refresh_prices: false }
    : { smtp_host: "smtp.example.org", smtp_port: 587, security: "starttls" as const, username: "", from: "me@example.org", to: "me@example.org", password_set: true, enabled: true, every_minutes: 60, quiet_from_hour: 22, quiet_to_hour: 7, refresh_prices: false };
  const now = Date.now();
  const rules = [
    { id: 1, kind: "rebalance" as const, ticker: null, price_gbp: null, min_score: null, enabled: true, cooldown_hours: 168, last_sent: now - 3 * 86400e3, description: "Portfolio outside the followed strategy's band" },
    { id: 2, kind: "price_below" as const, ticker: "VUSA", price_gbp: "85", min_score: null, enabled: true, cooldown_hours: 24, last_sent: null, description: "VUSA at or below £85" },
    { id: 3, kind: "dip" as const, ticker: null, price_gbp: null, min_score: 60, enabled: false, cooldown_hours: 24, last_sent: null, description: "A dip in a stable instrument, score 60 or more" },
  ];
  return {
    getNotifications: async () => settings,
    updateNotifications: async (s: typeof settings) => s,
    setSmtpPassword: async () => settings,
    clearSmtpPassword: async () => ({ ...settings, password_set: false }),
    sendTestEmail: async () => "Sent to me@example.org: check your inbox (and the spam folder).",
    emailPresets: async () => [
      { id: "gmail", name: "Gmail", domains: ["gmail.com", "googlemail.com"], host: "smtp.gmail.com", port: 587, security: "starttls" as const, password_page: "https://myaccount.google.com/apppasswords", note: null,
        steps: ["Sign in to Google if asked. App passwords need 2-Step Verification: if the page says they aren't available, turn it on first (Security → 2-Step Verification).", "Type a name such as \"investment-app\" and click Create.", "Copy the 16-letter password Google shows (spaces don't matter) and paste it below."] },
      { id: "outlook", name: "Outlook.com / Hotmail", domains: ["outlook.com", "hotmail.com"], host: "smtp-mail.outlook.com", port: 587, security: "starttls" as const, password_page: "https://account.live.com/proofs/AppPassword",
        note: "Microsoft is phasing out password logins for SMTP on Outlook.com: this may be refused. Gmail is the safest choice.", steps: ["Sign in to Microsoft if asked.", "Create a new app password.", "Copy it and paste it below."] },
    ],
    emailQuickSetup: async (address: string) => ({ settings: { ...settings, smtp_host: "smtp.gmail.com", username: address, from: address, to: address }, sent: true, message: `Sent to ${address}: check your inbox (and the spam folder).` }),
    listAlertRules: async () => rules,
    saveAlertRule: async (r: (typeof rules)[number]) => r,
    deleteAlertRule: async () => {},
    recentAlerts: async () => [
      { at: now - 3 * 86400e3, subject: "Time to rebalance (7Twelve)", error: null,
        body: "Time to rebalance (7Twelve)\nYour portfolio is up to 6.2 points away from 7Twelve's targets:\n- US equity: 22.87% now, target 16.67% (6.20 points): sell £3245\n- Government bonds (gilts): 4.12% now, target 8.33% (-4.21 points): buy £2204" },
      { at: now - 5 * 86400e3, subject: "VUSA at £84.90 (at or below £85)", error: "email: 535 authentication failed", body: "VUSA at £84.90 (at or below £85)\nVanguard S&P 500 (VUSA): £84.90 on 2026-11-24, your threshold was £85 or less." },
    ],
    checkAlertsNow: async () => ({ fired: 0, sent: false, message: "Nothing to tell: no rule fired." }),
    nextAlertCheck: async () => now + 40 * 60e3,
    onAlerts: async () => () => {},
  };
}

/** Sample watchlist and scan for ?demo: synthetic weekly prices. */
function demoOpportunities() {
  const weeks = (start: number, drift: number, wiggle: number, fall: number, seed: number) => {
    const out: [string, number][] = [];
    let p = start, s = seed;
    const d0 = new Date("2023-12-01T00:00:00Z");
    for (let i = 0; i < 157; i++) {
      s = (s * 9301 + 49297) % 233280;
      p *= 1 + drift + wiggle * (s / 233280 - 0.5) - (i >= 147 ? fall / 10 : 0);
      out.push([new Date(d0.getTime() + i * 7 * 86400e3).toISOString().slice(0, 10), Math.round(p * 100) / 100]);
    }
    return out;
  };
  const row = (ticker: string, name: string, held: boolean, score: number, flagged: boolean, stable: boolean, history: [string, number][], drop: number, ma: number, vol: number, rarity: number, c4: number, reasons: string[]) => {
    const last = history[history.length - 1][1];
    return { ticker, name, held, score, flagged, stable, last, last_date: history[history.length - 1][0], high_52w: Math.max(...history.slice(-52).map((h) => h[1])), drop_from_high_pct: drop, below_ma_pct: ma, ma_40w: last * (1 + ma / 100), volatility_pct: vol, rarity_pct: rarity, change_4w_pct: c4, years: 20, reasons, history };
  };
  return {
    watchlist: async (h: boolean) => [
      { ticker: "ULVR", name: "Unilever", watched: true, held: false },
      { ticker: "DGE", name: "Diageo", watched: true, held: false },
      { ticker: "GSK", name: "GSK", watched: true, held: false },
      ...(h ? [{ ticker: "VUSA", name: "Vanguard S&P 500 UCITS ETF", watched: false, held: true }] : []),
    ],
    watchlistSuggestions: async () => [{ ticker: "RKT", name: "Reckitt Benckiser", why: "consumer staples" }, { ticker: "REL", name: "RELX", why: "information services, steady growth" }],
    watchAdd: async () => {},
    watchRemove: async () => {},
    opportunitiesPlan: async () => ({ provider: "alpha_vantage", provider_name: "Alpha Vantage", supported: true, interval: "weekly", to_fetch: ["GSK"], fresh: 3, stale: 0, calls_needed: 1, calls_left_today: 18 }),
    opportunitiesTickers: async () => ["GSK"],
    scanOpportunities: async () => ({
      rows: [
        row("DGE", "Diageo", false, 78, true, true, weeks(30, 0.001, 0.04, 0.25, 5), 24.6, 15.2, 18.3, 97.1, -3.2, ["24.6% below its 52-week high", "15.2% below its 40-week average", "deeper than 97% of the weeks in its 20 years of history", "normally calm: 18.3% volatility a year", "still falling: -3.2% over 4 weeks"]),
        row("ULVR", "Unilever", false, 41, false, true, weeks(40, 0.0015, 0.035, 0.05, 9), 6.1, 2.4, 15.9, 61.0, 1.4, ["6.1% below its 52-week high", "2.4% below its 40-week average", "deeper than 61% of the weeks in its 20 years of history", "normally calm: 15.9% volatility a year", "up 1.4% over the last 4 weeks"]),
        row("VUSA", "Vanguard S&P 500 UCITS ETF", true, 22, false, true, weeks(70, 0.003, 0.04, 0, 3), 1.2, -3.0, 14.8, 30.2, 2.1, ["1.2% below its 52-week high", "deeper than 30% of the weeks in its 13 years of history", "normally calm: 14.8% volatility a year", "up 2.1% over the last 4 weeks"]),
      ],
      missing: ["GSK"], too_short: [],
      rules: ["Stable: volatility 25% a year or less, 5+ years of history.", "Flagged: stable, 10%+ below the 52-week high, deeper than 80% of its past weeks.", "Score 0–100: depth of the fall (40), how rare it is (40), how calm it normally is (20)."],
    }),
  };
}

/** Sample trackers for ?demo: the bundled catalogue and synthetic weekly histories. */
function demoTrackers() {
  const weeks = (years: number, growth: number, wiggle: number, crash: number, seed: number) => {
    const out: [string, number][] = [];
    const n = Math.round(years * 52);
    let p = 100, s = seed;
    const d0 = new Date(Date.UTC(2026, 10, 27) - n * 7 * 86400e3);
    for (let i = 0; i <= n; i++) {
      s = (s * 9301 + 49297) % 233280;
      const inCrash = i > n * 0.45 && i < n * 0.45 + 8;
      p *= 1 + growth / 52 + wiggle * (s / 233280 - 0.5) - (inCrash ? crash / 8 : 0);
      out.push([new Date(d0.getTime() + i * 7 * 86400e3).toISOString().slice(0, 10), Math.round(p * 100) / 100]);
    }
    return out;
  };
  const perf = (h: [string, number][]) => {
    const last = h[h.length - 1][1];
    const back = (y: number) => (h.length > y * 52 ? h[h.length - 1 - y * 52][1] : null);
    const pa = (y: number) => { const b = back(y); return b == null ? null : Math.round((Math.pow(last / b, 1 / y) - 1) * 1000) / 10; };
    let hi = h[0][1], dd = 0, ddAt = h[0][0];
    for (const [d, p] of h) { hi = Math.max(hi, p); if (p / hi - 1 < dd) { dd = p / hi - 1; ddAt = d; } }
    return { first_date: h[0][0], last_date: h[h.length - 1][0], years: Math.round(h.length / 5.2) / 10, return_1y_pct: back(1) ? Math.round((last / back(1)! - 1) * 1000) / 10 : null,
      return_3y_pa_pct: pa(3), return_5y_pa_pct: pa(5), return_10y_pa_pct: pa(10), since_start_pa_pct: pa(Math.floor(h.length / 52)), volatility_pct: Math.round(Math.random() * 60 + 80) / 10,
      max_drawdown_pct: Math.round(dd * 1000) / 10, max_drawdown_date: ddAt, from_high_pct: Math.round((last / hi - 1) * 1000) / 10 };
  };
  const mine = (ticker: string | null, name: string, cls: string, index: string | null, ocf: number | null, units: string, value: number | null, h: [string, number][] | null, status = "ok") => ({
    ticker, name, asset_class_label: cls, index, issuer: index ? (name.startsWith("Vanguard") ? "Vanguard" : "iShares (BlackRock)") : null, ocf_pct: ocf, income: index ? "dist" : null,
    units, value_gbp: value, status, performance: h ? perf(h) : null, history: h ?? [], daily: [] as [string, number][],
  });
  // a year of daily closes (weekdays) ending on the last weekly price
  const days = (h: [string, number][], wiggle: number, seed: number) => {
    const out: [string, number][] = [];
    let p = h[h.length - 1][1], s = seed;
    const end = Date.UTC(2026, 10, 27);
    for (let i = 0; out.length < 253; i++) {
      const d = new Date(end - i * 86400e3);
      if (d.getUTCDay() === 0 || d.getUTCDay() === 6) continue;
      out.push([d.toISOString().slice(0, 10), Math.round(p * 100) / 100]);
      s = (s * 9301 + 49297) % 233280;
      p /= 1 + 0.0004 + wiggle * (s / 233280 - 0.5);
    }
    return out.reverse();
  };
  const vusa = weeks(13.5, 0.12, 0.05, 0.3, 7), vhyl = weeks(12, 0.07, 0.04, 0.25, 11), igl = weeks(15, 0.02, 0.02, 0.2, 5), ieem = weeks(15, 0.04, 0.06, 0.35, 3);
  return {
    trackerCatalog: async () => {
      const { default: f } = await import("../src-tauri/data/trackers.json");
      const held = new Set(["VUSA", "VHYL", "IGLT", "IEEM"]);
      const labels: Record<string, string> = { uk_equity: "UK equity", us_equity: "US equity", global_equity: "Global equity", developed_ex_us_equity: "Developed ex-US equity", emerging_equity: "Emerging markets equity", small_cap_equity: "Small-cap equity", property: "Property / REITs", natural_resources: "Natural resources", commodities: "Commodities", gold: "Gold", government_bonds: "Government bonds (gilts)", inflation_linked_bonds: "Inflation-linked bonds", corporate_bonds: "Corporate bonds", global_bonds: "Global bonds", cash: "Cash", multi_asset: "Multi-asset" };
      return f.trackers.map((t) => ({ ...t, asset_class_label: labels[t.asset_class] ?? t.asset_class, custom: false, held: held.has(t.ticker ?? ""), watched: t.ticker === "VWRL" }));
    },
    myTrackers: async () => [
      { ...mine("VUSA", "Vanguard S&P 500 UCITS ETF", "US equity", "S&P 500", 0.07, "653", 68861, vusa), daily: days(vusa, 0.022, 7) },
      { ...mine("VHYL", "Vanguard FTSE All-World High Dividend Yield UCITS ETF", "Global equity", "FTSE All-World High Dividend Yield", 0.29, "136", 9402, vhyl), daily: days(vhyl, 0.016, 11) },
      mine("IEEM", "iShares MSCI EM UCITS ETF", "Emerging markets equity", "MSCI Emerging Markets", 0.18, "30", 1322, ieem),
      mine("IGLT", "iShares Core UK Gilts UCITS ETF", "Government bonds (gilts)", "FTSE Actuaries UK Conventional Gilts All Stocks", 0.07, "100", 1050, igl),
      mine("XEUM", "Xtrackers MSCI Europe Mid Cap UCITS ETF 1C", "Small-cap equity", null, null, "26", 4537, null, "missing"),
      mine(null, "Vanguard LifeStrategy 60% Equity Fund Acc", "Multi-asset", "Vanguard LifeStrategy 60% equity mix", 0.22, "12.5", 3120, null, "no_ticker"),
    ],
    trackersPlan: async (interval: string) => interval === "daily"
      ? { provider: "alpha_vantage", provider_name: "Alpha Vantage, then EODHD", supported: true, interval, to_fetch: ["IEEM", "IGLT"], fresh: 2, stale: 0, calls_needed: 2, calls_left_today: 20, via: [{ provider: "alpha_vantage", name: "Alpha Vantage", calls_left: 0 }, { provider: "eodhd", name: "EODHD", calls_left: 20 }] }
      : { provider: "alpha_vantage", provider_name: "Alpha Vantage, then EODHD", supported: true, interval, to_fetch: [], fresh: 4, stale: 0, calls_needed: 0, calls_left_today: 20, via: [{ provider: "alpha_vantage", name: "Alpha Vantage", calls_left: 0 }, { provider: "eodhd", name: "EODHD", calls_left: 20 }] },
    trackersTickers: async () => ["VUSA", "VHYL", "IEEM", "IGLT", "XEUM"],
    trackerAdd: async () => {},
    trackerRemove: async () => {},
  };
}
