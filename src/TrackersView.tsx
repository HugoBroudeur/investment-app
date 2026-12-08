import { For, Show, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { createStore } from "solid-js/store";
import { css } from "styled-system/css";
import { api, errText, viaText, type HistoryPlan, type HistoryStep, type MyTracker, type Tracker } from "./api";
import { PricesButton, PricesProgress, PROVIDER_NAMES, createPrices } from "./PricesPanel";
import { Badge, Button, Collapsible, Input, Note, NumberField, Panel, Segment, Select } from "./ui";
import { field, mono, muted, mutedSmall, row, spacer, table, toned } from "./ui/styles";
import { store } from "./store";

const ui = {
  page: css({ display: "flex", flexDirection: "column", gap: "3", minW: "0" }),
  rowPick: css({ cursor: "pointer", "&:hover td": { bg: "bg.subtle" }, "&[data-picked] td": { bg: "bg.subtle" } }),
  chart: css({ w: "full", h: "auto", display: "block", overflow: "visible", "& text": { fill: "fg.muted", fontSize: "10px" } }),
  stats: css({ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(8.5rem, 1fr))", gap: "2", "& > div": { display: "flex", flexDirection: "column", gap: "0.5" }, "& strong": { fontSize: "md", fontVariantNumeric: "tabular-nums" } }),
  scroll: css({ maxH: "32rem", overflowY: "auto", "& td": { verticalAlign: "middle" } }),
  grid: css({ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(12rem, 1fr))", gap: "2", alignItems: "end" }),
};

const pct = (x: number | null | undefined, sign = true) =>
  x == null ? "—" : `${sign && x > 0 ? "+" : ""}${x.toLocaleString("en-GB", { minimumFractionDigits: 1, maximumFractionDigits: 1 })}%`;
const tone = (x: number | null | undefined) => (x == null || x === 0 ? undefined : x > 0 ? "gain" : "loss");
const gbp = (x: number) => x.toLocaleString("en-GB", { style: "currency", currency: "GBP", maximumFractionDigits: x >= 1000 ? 0 : 2 });
const STATUS: Record<MyTracker["status"], string> = {
  ok: "",
  missing: "no history yet",
  short: "history too short",
  no_ticker: "a fund: no market data",
};

type Plan = { p: HistoryPlan | null; error: string };
const planOf = (interval: "weekly" | "daily") => api.trackersPlan(interval).then((p) => ({ p, error: "" })).catch((e) => ({ p: null, error: errText(e) }));

/** Trackers: how mine have done (history: one call each, from whichever provider has calls left), and what else can be bought (no calls). */
export default function TrackersView() {
  const [mine, { refetch: refetchMine }] = createResource(() => api.myTrackers().then((r) => ({ r, error: "" })).catch((e) => ({ r: [] as MyTracker[], error: errText(e) })));
  const [weekly, { refetch: replanWeekly }] = createResource(() => planOf("weekly"));
  const [daily, { refetch: replanDaily }] = createResource(() => planOf("daily"));
  const [catalog, { refetch: refetchCatalog }] = createResource(() => api.trackerCatalog().catch(() => [] as Tracker[]));
  const [picked, setPicked] = createSignal<string | null>(null);
  const [running, setRunning] = createSignal(false);
  const [lines, setLines] = createSignal<string[]>([]);
  const replan = () => { void replanWeekly(); void replanDaily(); };
  const prices = createPrices({ onChanged: () => void refetchMine(), onBudget: replan });

  const key = (t: MyTracker) => t.ticker ?? t.name;
  const current = () => mine()?.r.find((t) => key(t) === picked()) ?? mine()?.r.find((t) => t.status === "ok");

  onMount(() => {
    const un = api.onHistory(({ step, running }: { step: HistoryStep; running: boolean }) => {
      setRunning(running);
      const line = step.kind === "fetched" ? `${step.ticker}: ${step.bars} ${step.interval === "daily" ? "days" : "weeks"}, ${step.from} to ${step.to} · ${PROVIDER_NAMES[step.provider] ?? step.provider}`
        : step.kind === "failed" ? step.reason
        : step.kind === "stopped" ? (step.reason === "stopped" ? "Stopped." : step.reason)
        : step.kind === "wait" ? `Waiting ${Math.ceil(step.millis / 1000)} s for the API limits…` : "Done.";
      setLines((l) => [...l.slice(-8), line]);
      if (step.kind === "fetched" || !running) { void refetchMine(); replan(); }
    }).catch(() => undefined);
    onCleanup(() => void un.then((u) => u?.()));
  });

  const fetchHistory = async (interval: "weekly" | "daily") => {
    setLines([]);
    setRunning(true);
    try { await api.historyStart(await api.trackersTickers(), interval); } catch (e) { setRunning(false); setLines([errText(e)]); }
  };

  return (
    <div class={ui.page}>
      <Panel title="My trackers" extra={
        <div class={row}>
          <PricesButton run={prices} size="sm" variant="outline" always />
          <Show when={!running()} fallback={<Button size="sm" onClick={() => api.historyStop()}>Stop</Button>}>
            <HistoryButton plan={daily()} label="Daily prices" what="Daily closes of the last year or less (for the 1 week to 6 months charts)" onClick={() => fetchHistory("daily")} />
            <HistoryButton plan={weekly()} label="Fetch history" what="Whole weekly price history (returns, volatility, the long charts)" onClick={() => fetchHistory("weekly")} solid />
          </Show>
        </div>
      }>
        <PricesProgress run={prices} />
        <Show when={lines().length}><div class={`${mutedSmall} ${mono}`}><For each={lines()}>{(l) => <div>{l}</div>}</For></div></Show>
        <Show when={mine()?.error}><Note tone="danger">{mine()!.error}</Note></Show>
        <table class={table}>
          <thead>
            <tr>
              <th>Tracker</th><th data-num>Value</th>
              <th data-num title="Total return over the last year, dividends included">1 year</th>
              <th data-num title="A year, on average (annualised), dividends included">3 years</th>
              <th data-num title="A year, on average">5 years</th>
              <th data-num title="A year, on average">10 years</th>
              <th data-num title="Annualised volatility of weekly returns, last 3 years">Volatility</th>
              <th data-num title="Worst fall from a high, over the whole history">Worst fall</th>
              <th data-num title="Ongoing charge a year (approximate, from the catalogue)">Cost</th>
              <th />
            </tr>
          </thead>
          <tbody>
            <For each={mine()?.r} fallback={<tr><td colspan={10} class={mutedSmall}>No trackers among my holdings (ETFs and index funds count).</td></tr>}>
              {(t) => {
                const p = () => t.performance;
                return (
                  <tr class={ui.rowPick} data-picked={(current() && key(current()!) === key(t)) || undefined} onClick={() => setPicked(key(t))}>
                    <td><Show when={t.ticker}><span class={mono}>{t.ticker}</span> </Show><span class={muted}>{t.name}</span></td>
                    <td data-num>{t.value_gbp == null ? "—" : gbp(t.value_gbp)}</td>
                    <td data-num class={toned} data-tone={tone(p()?.return_1y_pct)}>{pct(p()?.return_1y_pct)}</td>
                    <td data-num class={toned} data-tone={tone(p()?.return_3y_pa_pct)}>{pct(p()?.return_3y_pa_pct)}</td>
                    <td data-num class={toned} data-tone={tone(p()?.return_5y_pa_pct)}>{pct(p()?.return_5y_pa_pct)}</td>
                    <td data-num class={toned} data-tone={tone(p()?.return_10y_pa_pct)}>{pct(p()?.return_10y_pa_pct)}</td>
                    <td data-num>{pct(p()?.volatility_pct, false)}</td>
                    <td data-num>{p() ? pct(p()!.max_drawdown_pct) : "—"}</td>
                    <td data-num>{t.ocf_pct == null ? "—" : `${t.ocf_pct.toFixed(2)}%`}</td>
                    <td><Show when={t.status !== "ok"}><Badge plain>{STATUS[t.status]}</Badge></Show></td>
                  </tr>
                );
              }}
            </For>
          </tbody>
        </table>
        <span class={mutedSmall}>
          Returns use weekly closes adjusted for dividends and splits, so they include the dividends. Only my trackers' histories are fetched, from the
          providers with a key, each in its turn (Alpha Vantage first for the whole history); index funds (OEICs) have no exchange price, so no history.
        </span>
      </Panel>
      <Show when={current()}>{(t) => <Detail t={t()} dailyPlan={daily()?.p ?? null} onDaily={() => fetchHistory("daily")} running={running()} />}</Show>
      <Catalog items={catalog() ?? []} onChange={() => { void refetchCatalog(); void refetchMine(); replan(); }} />
    </div>
  );
}

/** A history fetch button, always there: disabled with the reason when there's nothing to fetch or no call left. */
function HistoryButton(props: { plan: Plan | undefined; label: string; what: string; onClick: () => void; solid?: boolean }) {
  const p = () => props.plan?.p ?? null;
  const n = () => (p() ? Math.min(p()!.calls_needed, p()!.calls_left_today) : 0);
  const text = () => {
    const x = p();
    if (!x) return props.label;
    if (x.to_fetch.length === 0) return `${props.label}: up to date`;
    if (x.calls_left_today === 0) return `${props.label} · no calls left`;
    return `${props.label} · ${n()} call${n() === 1 ? "" : "s"}`;
  };
  const title = () => {
    const x = p();
    if (!x) return props.plan?.error ? `Can't tell what it costs: ${props.plan.error}` : "Loading…";
    if (!x.supported) return `No provider can do this yet.`;
    if (x.to_fetch.length === 0) return `${props.what}: all ${x.fresh} fetched recently, nothing to ask.`;
    return [
      `${props.what} of ${x.to_fetch.join(", ")}: one call each.`,
      `Asked in turn, each until it's out of calls: ${viaText(x.via) || x.provider_name}.`,
      x.calls_left_today === 0 ? "No calls left today on any provider with a key: tomorrow, or add another provider's key in Settings."
        : `${x.calls_left_today} calls left today${x.calls_needed > x.calls_left_today ? " (the rest tomorrow)" : ""}. Kept for a day.`,
    ].join("\n");
  };
  return (
    <Button size="sm" variant={props.solid ? "solid" : "outline"} disabled={!p() || !p()!.supported || n() === 0} onClick={props.onClick} title={title()}>
      {text()}
    </Button>
  );
}

/* ------------------------------------------------------------------ one tracker's history */

/** The chart ranges: days back from the last price (0: all). Up to 6 months, the daily closes are used when they cover the range. */
const RANGES = [["all", "All", 0], ["10y", "10y", 3653], ["5y", "5y", 1827], ["1y", "1y", 366], ["6m", "6m", 183], ["1m", "1m", 31], ["1w", "1w", 7]] as const;
const DAILY_UP_TO = 183;
const W = 1240, H = 300, L = 64, R = 84, T = 10, B = 22;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

const minus = (iso: string, days: number) => { const d = new Date(iso + "T00:00:00Z"); d.setUTCDate(d.getUTCDate() - days); return d.toISOString().slice(0, 10); };

/** Labels along the x axis: years, months or days, depending on the span; ten at most. */
function axisLabels(pts: readonly (readonly [string, number])[]) {
  if (pts.length < 2) return [];
  const span = (Date.parse(pts[pts.length - 1][0]) - Date.parse(pts[0][0])) / 86_400_000;
  const unit = span > 3 * 365 ? "year" : span > 60 ? "month" : "day";
  const keyOf = (d: string) => (unit === "year" ? d.slice(0, 4) : unit === "month" ? d.slice(0, 7) : d);
  const label = (d: string) => {
    if (unit === "year") return d.slice(0, 4);
    const m = MONTHS[Number(d.slice(5, 7)) - 1];
    if (unit === "month") return d.slice(5, 7) === "01" ? d.slice(0, 4) : m;
    return `${Number(d.slice(8, 10))} ${m}`;
  };
  const changes = pts.map(([d], i) => [d, i] as const).filter(([d], i) => i > 0 && keyOf(d) !== keyOf(pts[i - 1][0]));
  const every = Math.ceil(changes.length / 10);
  return changes.filter((_, k) => k % every === 0).map(([d, i]) => [label(d), i] as const);
}

function Detail(props: { t: MyTracker; dailyPlan: HistoryPlan | null; onDaily: () => void; running: boolean }) {
  const t = () => props.t;
  const [range, setRange] = createSignal<string>(store.get("tracker-range-2", "5y"));
  const [hover, setHover] = createSignal<number | null>(null);
  const spec = () => RANGES.find((r) => r[0] === range()) ?? RANGES[2];
  // the value of my current units at each price (else the price)
  const asValue = () => t().value_gbp != null && t().history.length > 0;
  const data = createMemo(() => {
    const days = spec()[2];
    const weekly = t().history, daily = t().daily;
    const cut = (s: [string, number][]) => (days > 0 && s.length ? s.filter(([d]) => d >= minus(s[s.length - 1][0], days)) : s);
    // daily when the range is short and the daily closes reach back to its start
    const useDaily = days > 0 && days <= DAILY_UP_TO && daily.length > 1 && daily[0][0] <= minus(daily[daily.length - 1][0], days);
    const series = useDaily ? daily : weekly;
    const h = cut(series);
    const lastPrice = series.length ? series[series.length - 1][1] : 1;
    const pts = h.map(([d, p]) => [d, asValue() ? (t().value_gbp! * p) / lastPrice : p] as const);
    const vs = pts.map(([, v]) => v);
    const lo = Math.min(...vs), hi = Math.max(...vs), pad = (hi - lo) * 0.05 || 1;
    return { pts, lo: lo - pad, hi: hi + pad, daily: useDaily };
  });
  const n = () => data().pts.length;
  const x = (i: number) => L + (i / Math.max(1, n() - 1)) * (W - L - R);
  const y = (v: number) => T + (1 - (v - data().lo) / (data().hi - data().lo)) * (H - T - B);
  const fmt = (v: number) => (asValue() ? gbp(v) : v.toLocaleString("en-GB", { maximumFractionDigits: 2 }));
  const ticks = createMemo(() => [0, 0.25, 0.5, 0.75, 1].map((f) => data().lo + f * (data().hi - data().lo)));
  const labels = createMemo(() => axisLabels(data().pts));
  const change = () => (n() > 1 ? (data().pts[n() - 1][1] / data().pts[0][1] - 1) * 100 : null);
  const onMove = (e: MouseEvent) => {
    const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    const i = Math.round(((((e.clientX - r.left) / r.width) * W - L) / (W - L - R)) * (n() - 1));
    setHover(i >= 0 && i < n() ? i : null);
  };
  const p = () => t().performance;
  const short = () => spec()[2] > 0 && spec()[2] <= DAILY_UP_TO;
  const dailyCalls = () => props.dailyPlan ? Math.min(props.dailyPlan.calls_needed, props.dailyPlan.calls_left_today) : 0;

  return (
    <Panel title={<span class={row}><Show when={t().ticker}><span class={mono}>{t().ticker}</span></Show>{t().name}</span>}
      extra={<Show when={t().history.length || t().daily.length}><Segment value={range()} onChange={(v) => { setRange(v); store.set("tracker-range-2", v); setHover(null); }} items={RANGES.map(([value, label]) => ({ value, label }))} /></Show>}>
      <Show when={t().index || t().issuer}>
        <span class={mutedSmall}>
          {t().issuer}{t().index ? ` · tracks ${t().index}` : ""}{t().income ? ` · ${t().income === "acc" ? "accumulating" : "distributing"}` : ""}{t().ocf_pct != null ? ` · about ${t().ocf_pct!.toFixed(2)}% a year` : ""}
        </span>
      </Show>
      <Show when={short() && !data().daily && t().ticker}>
        <Note>
          <span class={row}>
            {t().daily.length > 1 ? "The daily closes don't reach back that far: weekly prices shown." : "No daily closes yet: weekly prices shown, so few points."}
            <span class={spacer} />
            <Show when={!props.running && props.dailyPlan && props.dailyPlan.to_fetch.length > 0}>
              <Button size="sm" disabled={dailyCalls() === 0} onClick={props.onDaily} title={props.dailyPlan ? `Daily closes of my trackers, one call each: ${viaText(props.dailyPlan.via)}` : undefined}>
                Daily prices · {dailyCalls()} call{dailyCalls() === 1 ? "" : "s"}
              </Button>
            </Show>
          </span>
        </Note>
      </Show>
      <Show when={n() > 1} fallback={
        <Note>{t().status === "no_ticker"
          ? "This is an index fund (OEIC): it has no exchange ticker, and the market data providers have no UK fund prices."
          : t().history.length > 1 ? "Not enough prices in this range yet." : "No history yet: Fetch history above (one call)."}</Note>
      }>
        <div class={ui.stats}>
          <div><span class={mutedSmall}>{spec()[0] === "all" ? "Since " + data().pts[0][0].slice(0, 4) : `Over ${spec()[1]}`}</span><strong class={toned} data-tone={tone(change())}>{pct(change())}</strong></div>
          <Show when={p()}>
            <div><span class={mutedSmall}>A year since {p()!.first_date.slice(0, 4)}</span><strong>{pct(p()!.since_start_pa_pct)}</strong></div>
            <div><span class={mutedSmall}>Volatility (3y)</span><strong>{pct(p()!.volatility_pct, false)}</strong></div>
            <div><span class={mutedSmall}>Worst fall ({p()!.max_drawdown_date.slice(0, 7)})</span><strong>{pct(p()!.max_drawdown_pct)}</strong></div>
            <div><span class={mutedSmall}>Below its high now</span><strong>{pct(p()!.from_high_pct)}</strong></div>
          </Show>
        </div>
        <div class={css({ position: "relative" })}>
          <svg viewBox={`0 0 ${W} ${H}`} class={ui.chart} onMouseMove={onMove} onMouseLeave={() => setHover(null)} role="img"
            aria-label={`${t().ticker ?? t().name}: ${asValue() ? "value of my current units" : "price"} over ${spec()[1]}`}>
            <For each={ticks()}>{(v) => <><line x1={L} x2={W - R} y1={y(v)} y2={y(v)} stroke="currentColor" stroke-opacity="0.1" /><text x={L - 6} y={y(v) + 4} text-anchor="end">{fmt(v)}</text></>}</For>
            <For each={labels()}>{([label, i]) => <text x={x(i)} y={H - 6} text-anchor="middle">{label}</text>}</For>
            <path d={data().pts.map(([, v], i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`).join("")} fill="none" stroke="var(--colors-series-1)" stroke-width="2" stroke-linejoin="round" />
            <Show when={n() <= 40}>
              <For each={data().pts}>{([, v], i) => <circle cx={x(i())} cy={y(v)} r="2.5" fill="var(--colors-series-1)" />}</For>
            </Show>
            <text x={W - R + 6} y={y(data().pts[n() - 1][1]) + 4} style={{ fill: "var(--colors-fg)" }}>{fmt(data().pts[n() - 1][1])}</text>
            <Show when={hover() != null}>
              <line x1={x(hover()!)} x2={x(hover()!)} y1={T} y2={H - B} stroke="currentColor" stroke-opacity="0.4" />
              <circle cx={x(hover()!)} cy={y(data().pts[hover()!][1])} r="4" fill="var(--colors-series-1)" stroke="var(--colors-bg-surface)" stroke-width="2" />
            </Show>
          </svg>
          <Show when={hover() != null}>
            <div class={css({ position: "absolute", top: "1", left: "16", bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "md", px: "2", py: "1", fontSize: "xs", boxShadow: "md", pointerEvents: "none" })}>
              {data().pts[hover()!][0]}: <strong>{fmt(data().pts[hover()!][1])}</strong>
              <span class={muted}> · {pct((data().pts[n() - 1][1] / data().pts[hover()!][1] - 1) * 100)} since</span>
            </div>
          </Show>
        </div>
        <span class={mutedSmall}>
          {asValue()
            ? `What my ${t().units} units would have been worth each ${data().daily ? "day" : "week"}, at today's number of units (not what I actually held then).`
            : `${data().daily ? "Daily" : "Weekly"} price.`}
          {data().daily ? " Daily closes: adjusted for dividends when from EODHD; as traded when from Alpha Vantage (a payout may then show as a drop)." : " Adjusted for dividends and splits."} Past returns don't predict future ones.
        </span>
      </Show>
    </Panel>
  );
}

/* ------------------------------------------------------------------ the catalogue */

const blank = (): Partial<Tracker> => ({ ticker: "", name: "", issuer: "", index: "", asset_class: "global_equity", kind: "etf", income: "acc", ocf_pct: null });

function Catalog(props: { items: Tracker[]; onChange: () => void }) {
  const [q, setQ] = createSignal("");
  const [kind, setKind] = createSignal<string>("all");
  const [cls, setCls] = createSignal("");
  const [issuer, setIssuer] = createSignal("");
  const [error, setError] = createSignal("");
  const [draft, setDraft] = createStore<Partial<Tracker>>(blank());

  const classes = createMemo(() => [...new Map(props.items.map((t) => [t.asset_class, t.asset_class_label])).entries()].map(([value, label]) => ({ value, label })));
  const issuers = createMemo(() => [...new Set(props.items.map((t) => t.issuer))].sort().map((v) => ({ value: v, label: v })));
  const shown = createMemo(() => {
    const words = q().toLowerCase().split(/\s+/).filter(Boolean);
    return props.items.filter((t) => {
      if (kind() !== "all" && t.kind !== kind()) return false;
      if (cls() && t.asset_class !== cls()) return false;
      if (issuer() && t.issuer !== issuer()) return false;
      const hay = `${t.ticker ?? ""} ${t.name} ${t.index} ${t.issuer}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  });
  const act = async (f: () => Promise<unknown>) => {
    setError("");
    try { await f(); props.onChange(); return true; } catch (e) { setError(errText(e)); return false; }
  };
  const add = async () => {
    const t = { ...draft, ticker: draft.kind === "fund" ? null : draft.ticker };
    if (await act(() => api.trackerAdd(t))) setDraft(blank());
  };

  return (
    <Panel title="What I can buy" extra={<span class={mutedSmall}>{shown().length} of {props.items.length} · no API calls</span>}>
      <Note>
        Tracker ETFs listed on the London Stock Exchange and common index funds. Not checked against the Scottish Widows platform: its full range
        is only visible when logged in, so search for a fund there before relying on this list. Costs are approximate: check the factsheet.
      </Note>
      <div class={row}>
        <Input value={q()} placeholder="Search: ticker, name, index (e.g. s&p 500, gilt, VWRL)" onInput={(e) => setQ(e.currentTarget.value)} class={css({ flex: "1", minW: "14rem" })} aria-label="search" />
        <Segment value={kind()} onChange={setKind} items={[{ value: "all", label: "All" }, { value: "etf", label: "ETFs" }, { value: "fund", label: "Index funds" }]} />
        <Select value={cls()} onChange={setCls} items={[{ value: "", label: "Any asset class" }, ...classes()]} />
        <Select value={issuer()} onChange={setIssuer} items={[{ value: "", label: "Any issuer" }, ...issuers()]} />
      </div>
      <Show when={error()}><Note tone="danger">{error()}</Note></Show>
      <div class={ui.scroll}>
        <table class={table}>
          <thead>
            <tr><th>Ticker</th><th>Name</th><th>Tracks</th><th>Asset class</th><th title="Accumulating (dividends reinvested) or distributing (paid out)">Income</th><th data-num title="Ongoing charge a year (approximate)">Cost</th><th /></tr>
          </thead>
          <tbody>
            <For each={shown()} fallback={<tr><td colspan={7} class={mutedSmall}>Nothing matches. Add it below if you found it on the platform.</td></tr>}>
              {(t) => (
                <tr>
                  <td class={mono}>{t.ticker ?? <span class={muted}>fund</span>}</td>
                  <td>{t.name} <span class={mutedSmall}>{t.issuer}</span></td>
                  <td class={muted}>{t.index}</td>
                  <td class={muted}>{t.asset_class_label}</td>
                  <td class={muted}>{t.income}</td>
                  <td data-num>{t.ocf_pct == null ? "—" : `${t.ocf_pct.toFixed(2)}%`}</td>
                  <td>
                    <div class={row}>
                      <span class={spacer} />
                      <Show when={t.held}><Badge tone="okOutline">held</Badge></Show>
                      <Show when={t.custom}><Badge plain>mine</Badge></Show>
                      <Show when={t.ticker && !t.held}>
                        <Show when={t.watched} fallback={<Button size="sm" variant="ghost" onClick={() => act(() => api.watchAdd(t.ticker!, t.name))} title="Add to the Opportunities watchlist (no call until you fetch its history there)">Watch</Button>}>
                          <Badge plain>watched</Badge>
                        </Show>
                      </Show>
                      <Show when={t.custom}><Button size="sm" variant="ghost" onClick={() => act(() => api.trackerRemove(t.ticker ?? t.name))} title="Remove from my additions">✕</Button></Show>
                    </div>
                  </td>
                </tr>
              )}
            </For>
          </tbody>
        </table>
      </div>
      <Collapsible label="Add a tracker that's missing">
        <form class={ui.grid} onSubmit={(e) => { e.preventDefault(); void add(); }}>
          <label class={field}><span>Kind</span><Select value={draft.kind!} onChange={(v) => setDraft("kind", v as Tracker["kind"])} items={[{ value: "etf", label: "ETF" }, { value: "fund", label: "Index fund (OEIC)" }]} /></label>
          <Show when={draft.kind === "etf"}>
            <label class={field}><span>LSE ticker</span><Input value={draft.ticker ?? ""} placeholder="e.g. XDEW" class={mono} onInput={(e) => setDraft("ticker", e.currentTarget.value)} /></label>
          </Show>
          <label class={field}><span>Name</span><Input value={draft.name!} onInput={(e) => setDraft("name", e.currentTarget.value)} /></label>
          <label class={field}><span>Issuer</span><Input value={draft.issuer!} placeholder="e.g. Vanguard" onInput={(e) => setDraft("issuer", e.currentTarget.value)} /></label>
          <label class={field}><span>Index tracked</span><Input value={draft.index!} placeholder="e.g. MSCI World" onInput={(e) => setDraft("index", e.currentTarget.value)} /></label>
          <label class={field}><span>Asset class</span><Select value={draft.asset_class!} onChange={(v) => setDraft("asset_class", v)} items={classes()} /></label>
          <label class={field}><span>Income</span><Select value={draft.income!} onChange={(v) => setDraft("income", v as Tracker["income"])} items={[{ value: "acc", label: "Accumulating" }, { value: "dist", label: "Distributing" }]} /></label>
          <label class={field}><span>Cost (% a year)</span><NumberField value={draft.ocf_pct ?? null} optional min={0} max={5} step={0.01} width="6rem" onChange={(v) => setDraft("ocf_pct", v ?? null)} /></label>
          <div><Button type="submit" size="sm" variant="solid" disabled={!draft.name?.trim() || (draft.kind === "etf" && !draft.ticker?.trim())}>Add</Button></div>
        </form>
      </Collapsible>
    </Panel>
  );
}
