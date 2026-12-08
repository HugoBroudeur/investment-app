import { For, Show, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type HistoryStep, type Opportunity } from "./api";
import { Badge, Button, Checkbox, Input, Note, Panel } from "./ui";
import { mono, muted, mutedSmall, row, spacer, table } from "./ui/styles";
import { store } from "./store";

const ui = {
  page: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) 300px", gap: "3", alignItems: "start", "@media (max-width: 1000px)": { gridTemplateColumns: "1fr" } }),
  col: css({ display: "flex", flexDirection: "column", gap: "3", minW: "0" }),
  rowPick: css({ cursor: "pointer", "&:hover td": { bg: "bg.subtle" }, "&[data-picked] td": { bg: "bg.subtle" } }),
  score: css({ display: "inline-flex", alignItems: "center", gap: "1.5", "& > div": { w: "12", h: "1.5", rounded: "full", bg: "bg.muted", overflow: "hidden" }, "& > div > div": { h: "full", rounded: "full", bg: "fg.muted" } }),
  item: css({ display: "flex", alignItems: "center", gap: "1.5", fontSize: "sm", py: "0.5" }),
  reasons: css({ m: "0", pl: "4", fontSize: "sm", lineHeight: "1.6" }),
  chart: css({ w: "full", h: "auto", display: "block", overflow: "visible", "& text": { fill: "fg.muted", fontSize: "10px" } }),
};

const pct = (x: number, sign = false) => `${sign && x > 0 ? "+" : ""}${x.toLocaleString("en-GB", { minimumFractionDigits: 1, maximumFractionDigits: 1 })}%`;
const price = (x: number) => x.toLocaleString("en-GB", { maximumFractionDigits: x < 10 ? 3 : 2 });

/** Opportunity explorer: dips in normally calm instruments, with the reasons. */
export default function OpportunitiesView() {
  const [withHoldings, setWithHoldings] = createSignal<boolean>(store.get("opp-holdings", true));
  const [items, { refetch: refetchItems }] = createResource(withHoldings, (h) => api.watchlist(h).catch(() => []));
  const [suggestions, { refetch: refetchSugg }] = createResource(() => api.watchlistSuggestions().catch(() => []));
  const [plan, { refetch: replan }] = createResource(withHoldings, (h) => api.opportunitiesPlan(h).catch(() => null));
  const [scan, { refetch: rescan }] = createResource(withHoldings, (h) => api.scanOpportunities(h).then((r) => ({ r, error: "" })).catch((e) => ({ r: null, error: errText(e) })));
  const [picked, setPicked] = createSignal<string | null>(null);
  const [running, setRunning] = createSignal(false);
  const [lines, setLines] = createSignal<string[]>([]);
  const [error, setError] = createSignal("");
  const [ticker, setTicker] = createSignal("");
  const [name, setName] = createSignal("");

  const current = () => scan()?.r?.rows.find((r) => r.ticker === picked()) ?? scan()?.r?.rows[0];
  const refresh = () => { void refetchItems(); void refetchSugg(); void replan(); void rescan(); };

  onMount(() => {
    const un = api.onHistory(({ step, running }: { step: HistoryStep; running: boolean }) => {
      setRunning(running);
      const line = step.kind === "fetched" ? `${step.ticker}: ${step.bars} weeks, ${step.from} to ${step.to}`
        : step.kind === "failed" ? `${step.ticker}: ${step.reason}`
        : step.kind === "stopped" ? (step.reason === "stopped" ? "Stopped." : step.reason)
        : step.kind === "wait" ? `Waiting ${Math.ceil(step.millis / 1000)} s for the API limits…` : "Done.";
      setLines((l) => [...l.slice(-8), line]);
      if (step.kind === "fetched" || !running) { void rescan(); void replan(); }
    }).catch(() => undefined);
    onCleanup(() => void un.then((u) => u?.()));
  });

  const act = async (f: () => Promise<unknown>) => {
    setError("");
    try { await f(); refresh(); } catch (e) { setError(errText(e)); }
  };
  const add = () => act(async () => { await api.watchAdd(ticker(), name()); setTicker(""); setName(""); });
  const fetchHistory = async () => {
    setLines([]);
    setRunning(true);
    try { await api.historyStart(await api.opportunitiesTickers(withHoldings()), "weekly"); } catch (e) { setRunning(false); setLines([errText(e)]); }
  };

  return (
    <div class={ui.page}>
      <div class={ui.col}>
        <Panel title="Dips in stable instruments" extra={
          <div class={row}>
            <Checkbox checked={withHoldings()} onChange={(v) => { setWithHoldings(v); store.set("opp-holdings", v); }}>Include my holdings</Checkbox>
            <Show when={plan() && plan()!.to_fetch.length > 0 && !running()}>
              <Button variant="solid" size="sm" disabled={!plan()!.supported || plan()!.calls_left_today === 0} onClick={fetchHistory}
                title={`Weekly price history of ${plan()!.to_fetch.join(", ")} from ${plan()!.provider_name}: one call each. ${plan()!.calls_left_today} calls left today${plan()!.calls_needed > plan()!.calls_left_today ? " (the rest tomorrow)" : ""}. Kept for a day.`}>
                Fetch history · {Math.min(plan()!.calls_needed, plan()!.calls_left_today)} call{plan()!.calls_needed === 1 ? "" : "s"}
              </Button>
            </Show>
            <Show when={running()}><Button size="sm" onClick={() => api.historyStop()}>Stop</Button></Show>
          </div>
        }>
          <Show when={lines().length}><div class={`${mutedSmall} ${mono}`}><For each={lines()}>{(l) => <div>{l}</div>}</For></div></Show>
          <Show when={scan()?.error}><Note tone="danger">{scan()!.error}</Note></Show>
          <Show when={scan()?.r}>
            {(r) => (
              <>
                <table class={table}>
                  <thead>
                    <tr>
                      <th>Instrument</th><th>Score</th>
                      <th data-num title="Below the highest weekly close of the last 52 weeks">From 52w high</th>
                      <th data-num title="Below (−) or above the 40-week (≈ 200-day) average">vs 40w avg</th>
                      <th data-num title="Annualised volatility of weekly returns before the last quarter">Volatility</th>
                      <th data-num title="Share of its past weeks that were less far below their 52-week high">Rarer than</th>
                      <th data-num>4 weeks</th><th />
                    </tr>
                  </thead>
                  <tbody>
                    <For each={r().rows} fallback={<tr><td colspan={8} class={mutedSmall}>No histories yet: add instruments to the watchlist, then Fetch history.</td></tr>}>
                      {(o) => (
                        <tr class={ui.rowPick} data-picked={current()?.ticker === o.ticker || undefined} onClick={() => setPicked(o.ticker)}>
                          <td><span class={mono}>{o.ticker}</span> <span class={muted}>{o.name}</span>{o.held ? <> <Badge plain>held</Badge></> : null}</td>
                          <td><span class={ui.score}><div><div style={{ width: `${o.score}%`, background: o.flagged ? "var(--colors-accent)" : undefined }} /></div>{o.score}</span></td>
                          <td data-num>−{pct(o.drop_from_high_pct)}</td>
                          <td data-num>{pct(-o.below_ma_pct, true)}</td>
                          <td data-num>{pct(o.volatility_pct)}</td>
                          <td data-num>{pct(o.rarity_pct)}</td>
                          <td data-num>{pct(o.change_4w_pct, true)}</td>
                          <td>
                            <Show when={o.flagged} fallback={<Show when={!o.stable}><Badge plain title="Too volatile or too short a history to call a dip">not stable</Badge></Show>}>
                              <Badge tone="accent" title="Stable, well below its high, and rarely this low">dip</Badge>
                            </Show>
                          </td>
                        </tr>
                      )}
                    </For>
                  </tbody>
                </table>
                <Show when={r().missing.length}><span class={mutedSmall}>No weekly history yet for {r().missing.join(", ")}.</span></Show>
                <Show when={r().too_short.length}><span class={mutedSmall}>Less than two years of history: {r().too_short.join(", ")}.</span></Show>
                <div class={mutedSmall}><For each={r().rules}>{(l) => <div>{l}</div>}</For></div>
              </>
            )}
          </Show>
        </Panel>
        <Show when={current()}>{(o) => <Detail o={o()} />}</Show>
      </div>
      <div class={ui.col}>
        <Panel title="Watchlist">
          <Show when={error()}><Note tone="danger">{error()}</Note></Show>
          <form class={row} onSubmit={(e) => { e.preventDefault(); void add(); }}>
            <Input value={ticker()} placeholder="LSE ticker" onInput={(e) => setTicker(e.currentTarget.value)} class={`${mono} ${css({ w: "6rem" })}`} aria-label="ticker" />
            <Input value={name()} placeholder="name (optional)" onInput={(e) => setName(e.currentTarget.value)} class={css({ flex: "1", minW: "0" })} aria-label="name" />
            <Button type="submit" size="sm" disabled={!ticker().trim()}>Add</Button>
          </form>
          <For each={items()} fallback={<span class={mutedSmall}>Empty. Add tickers, or pick some suggestions below.</span>}>
            {(i) => (
              <div class={ui.item}>
                <span class={mono}>{i.ticker}</span><span class={muted}>{i.name}</span>
                <span class={spacer} />
                <Show when={i.watched} fallback={<Badge plain title="One of my holdings">held</Badge>}>
                  <Button size="sm" variant="ghost" onClick={() => act(() => api.watchRemove(i.ticker))} title="Remove from the watchlist">✕</Button>
                </Show>
              </div>
            )}
          </For>
        </Panel>
        <Show when={suggestions()?.length}>
          <Panel title="Suggestions">
            <span class={mutedSmall}>Large, long-established, steady payers and broad funds. A starting point, not a recommendation.</span>
            <For each={suggestions()}>
              {(s) => (
                <div class={ui.item} title={s.why}>
                  <span class={mono}>{s.ticker}</span><span class={muted}>{s.name}</span>
                  <span class={spacer} />
                  <Button size="sm" variant="ghost" onClick={() => act(() => api.watchAdd(s.ticker, s.name))} title={`Add: ${s.why}`}>+</Button>
                </div>
              )}
            </For>
          </Panel>
        </Show>
      </div>
    </div>
  );
}

const W = 760, H = 220, L = 44, R = 96, T = 10, B = 22;

function Detail(props: { o: Opportunity }) {
  const o = () => props.o;
  const [hover, setHover] = createSignal<number | null>(null);
  const data = createMemo(() => {
    const h = o().history;
    const ma = h.map((_, i) => (i >= 39 ? h.slice(i - 39, i + 1).reduce((a, [, p]) => a + p, 0) / 40 : null));
    const all = h.map(([, p]) => p).concat(ma.filter((x): x is number => x != null));
    const lo = Math.min(...all), hi = Math.max(...all), pad = (hi - lo) * 0.05 || 1;
    return { h, ma, lo: lo - pad, hi: hi + pad };
  });
  const x = (i: number) => L + (i / Math.max(1, data().h.length - 1)) * (W - L - R);
  const y = (v: number) => T + (1 - (v - data().lo) / (data().hi - data().lo)) * (H - T - B);
  const path = (vs: (number | null)[]) => vs.map((v, i) => (v == null ? "" : `${vs[i - 1] == null ? "M" : "L"}${x(i).toFixed(1)},${y(v).toFixed(1)}`)).join("");
  const ticks = createMemo(() => [0, 0.25, 0.5, 0.75, 1].map((f) => data().lo + f * (data().hi - data().lo)));
  const years = createMemo(() => data().h.map(([d], i) => [d, i] as const).filter(([d], i) => i > 0 && d.slice(0, 4) !== data().h[i - 1][0].slice(0, 4)));
  const lastMa = () => data().ma[data().ma.length - 1];
  const onMove = (e: MouseEvent) => {
    const r = (e.currentTarget as SVGSVGElement).getBoundingClientRect();
    const i = Math.round(((((e.clientX - r.left) / r.width) * W - L) / (W - L - R)) * (data().h.length - 1));
    setHover(i >= 0 && i < data().h.length ? i : null);
  };
  return (
    <Panel title={<span class={row}><span class={mono}>{o().ticker}</span>{o().name}<Show when={o().flagged}><Badge tone="accent">dip</Badge></Show></span>}
      extra={<span class={mutedSmall}>score {o().score} · last {price(o().last)} on {o().last_date}</span>}>
      <ul class={ui.reasons}><For each={o().reasons}>{(r) => <li>{r}</li>}</For></ul>
      <div class={css({ position: "relative" })}>
        <svg viewBox={`0 0 ${W} ${H}`} class={ui.chart} onMouseMove={onMove} onMouseLeave={() => setHover(null)} role="img" aria-label={`${o().ticker} weekly price, 3 years, with its 40-week average and 52-week high`}>
          <For each={ticks()}>{(t) => <><line x1={L} x2={W - R} y1={y(t)} y2={y(t)} stroke="currentColor" stroke-opacity="0.1" /><text x={L - 6} y={y(t) + 4} text-anchor="end">{price(t)}</text></>}</For>
          <For each={years()}>{([d, i]) => <text x={x(i)} y={H - 6} text-anchor="middle">{d.slice(0, 4)}</text>}</For>
          <line x1={x(Math.max(0, data().h.length - 52))} x2={W - R} y1={y(o().high_52w)} y2={y(o().high_52w)} stroke="currentColor" stroke-opacity="0.45" stroke-dasharray="3 3" />
          <path d={path(data().ma)} fill="none" stroke="var(--colors-fg-muted)" stroke-width="1.5" stroke-dasharray="5 3" />
          <path d={path(data().h.map(([, p]) => p))} fill="none" stroke="var(--colors-series-1)" stroke-width="2" stroke-linejoin="round" />
          <text x={W - R + 6} y={y(o().high_52w) + 4}>52w high {price(o().high_52w)}</text>
          <Show when={lastMa() != null}><text x={W - R + 6} y={y(lastMa()!) + (Math.abs(y(lastMa()!) - y(o().last)) < 12 ? (lastMa()! > o().last ? -4 : 12) : 4)}>40w avg</text></Show>
          <text x={W - R + 6} y={y(o().last) + 4} style={{ fill: "var(--colors-fg)" }}>{price(o().last)}</text>
          <Show when={hover() != null}>
            <line x1={x(hover()!)} x2={x(hover()!)} y1={T} y2={H - B} stroke="currentColor" stroke-opacity="0.4" />
            <circle cx={x(hover()!)} cy={y(data().h[hover()!][1])} r="4" fill="var(--colors-series-1)" stroke="var(--colors-bg-surface)" stroke-width="2" />
          </Show>
        </svg>
        <Show when={hover() != null}>
          <div class={css({ position: "absolute", top: "1", right: "28", bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "md", px: "2", py: "1", fontSize: "xs", boxShadow: "md", pointerEvents: "none" })}>
            {data().h[hover()!][0]}: <strong>{price(data().h[hover()!][1])}</strong>
            <Show when={data().ma[hover()!] != null}> · 40w avg {price(data().ma[hover()!]!)}</Show>
          </div>
        </Show>
      </div>
      <span class={mutedSmall}>Weekly closes adjusted for dividends and splits (so older prices are lower than quoted then). Solid: price; dashed: 40-week average; dotted: 52-week high. A fall can continue: check the news and the reason before buying.</span>
    </Panel>
  );
}
