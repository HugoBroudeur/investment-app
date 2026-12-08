import { For, Show, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { createStore } from "solid-js/store";
import { css } from "styled-system/css";
import { api, errText, type Backtest, type HistoryPlan, type HistoryStep, type Option as RefOption, type Strategy, type StrategyInput } from "./api";
import { Swatch, familyColor } from "./family";
import GrowthChart from "./GrowthChart";
import { Badge, Button, Checkbox, Input, Note, Panel, Select } from "./ui";
import { field, mono, muted, mutedSmall, row, spacer } from "./ui/styles";
import { store } from "./store";

const MAX_COMPARED = 4;
const SERIES = ["1", "2", "3", "4", "5"].map((n) => `var(--colors-series-${n})`);
const PORTFOLIO_COLOR = "var(--colors-fg)";

const ui = {
  page: css({ display: "grid", gridTemplateColumns: "260px minmax(0, 1fr)", gap: "3", alignItems: "start", "@media (max-width: 900px)": { gridTemplateColumns: "1fr" } }),
  list: css({
    display: "flex", flexDirection: "column", gap: "0.5",
    "& button": { all: "unset", cursor: "pointer", display: "flex", alignItems: "center", gap: "1.5", px: "2", py: "1.5", rounded: "md", fontSize: "sm" },
    "& button:hover": { bg: "bg.subtle" },
    "& button[data-picked]": { bg: "bg.subtle", fontWeight: "semibold" },
    "& h3": { fontSize: "xs", color: "fg.muted", textTransform: "uppercase", letterSpacing: "0.04em", m: "0", mt: "2", px: "2" },
  }),
  col: css({ display: "flex", flexDirection: "column", gap: "3", minW: "0" }),
  // the target weights as one bar: a segment per class in its family colour, 2px gaps
  split: css({ display: "flex", gap: "2px", h: "3", rounded: "sm", overflow: "hidden", "& > div": { h: "full" } }),
  targets: css({
    alignSelf: "flex-start", borderCollapse: "collapse", fontSize: "sm",
    "& th": { color: "fg.muted", fontSize: "xs", fontWeight: "normal", textAlign: "left" },
    "& td, & th": { py: "0.5", pr: "3" },
    "& [data-num]": { textAlign: "right", fontVariantNumeric: "tabular-nums" },
  }),
  metrics: css({
    w: "full", borderCollapse: "collapse", fontSize: "sm",
    "& th": { color: "fg.muted", fontSize: "xs", fontWeight: "normal", textAlign: "right", pb: "1" },
    "& th:first-child, & td:first-child": { textAlign: "left" },
    "& td": { textAlign: "right", fontVariantNumeric: "tabular-nums", py: "0.5", pl: "3" },
  }),
  key: css({ display: "inline-block", w: "3", h: "1", rounded: "full", mr: "1.5", verticalAlign: "middle" }),
  editRow: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) 6rem auto", gap: "1.5", alignItems: "center" }),
};

/** Strategies tab: the famous strategies and mine, the one I follow, and backtests. */
export default function StrategiesView() {
  const [list, { refetch }] = createResource(() => api.listStrategies().catch(() => [] as Strategy[]));
  const [picked, setPicked] = createSignal<string>(store.get("strategy", "lib:seven_twelve"));
  const pick = (id: string) => { setPicked(id); store.set("strategy", id); setEditing(null); };
  const current = () => list()?.find((s) => s.id === picked()) ?? list()?.[0];
  const [error, setError] = createSignal("");
  const [editing, setEditing] = createSignal<StrategyInput | null>(null);

  // compared in the backtest: id → colour slot, kept while it stays compared
  const [compared, setCompared] = createSignal<Record<string, number>>(store.get("compared", { "lib:seven_twelve": 0, "lib:sixty_forty": 1 }));
  const toggle = (id: string) => {
    const c = { ...compared() };
    if (id in c) delete c[id];
    else {
      const used = new Set(Object.values(c));
      const slot = [0, 1, 2, 3, 4].find((s) => !used.has(s));
      if (slot == null || Object.keys(c).length >= MAX_COMPARED) return;
      c[id] = slot;
    }
    setCompared(c);
    store.set("compared", c);
  };

  const act = async (f: () => Promise<unknown>) => {
    setError("");
    try { await f(); await refetch(); } catch (e) { setError(errText(e)); }
  };

  const startEdit = (s: Strategy, copy: boolean) => setEditing({
    id: copy ? null : s.id,
    name: copy ? `${s.name} (mine)` : s.name,
    author: copy ? s.author : s.author,
    description: s.description,
    links: s.links,
    targets: s.targets.map((t) => ({ asset_class: t.asset_class, weight_pct: t.weight_pct })),
    band_pct: s.band_pct,
  });
  const newStrategy = () => setEditing({ id: null, name: "My strategy", author: "", description: "", links: [], targets: [{ asset_class: "global_equity", weight_pct: "60" }, { asset_class: "government_bonds", weight_pct: "40" }], band_pct: "5" });

  return (
    <div class={ui.page}>
      <Panel title="Strategies" extra={<Button size="sm" onClick={newStrategy}>New</Button>}>
        <div class={ui.list}>
          <h3>Famous strategies</h3>
          <For each={list()?.filter((s) => !s.own)}>{(s) => <Item s={s} picked={current()?.id === s.id} onPick={pick} />}</For>
          <h3>Mine</h3>
          <For each={list()?.filter((s) => s.own)} fallback={<span class={`${mutedSmall} ${css({ px: "2" })}`}>None yet: copy one, or New.</span>}>
            {(s) => <Item s={s} picked={current()?.id === s.id} onPick={pick} />}
          </For>
        </div>
      </Panel>
      <div class={ui.col}>
        <Show when={error()}><Note tone="danger">{error()}</Note></Show>
        <Show when={editing()} fallback={
          <Show when={current()}>
            {(s) => (
              <Detail s={s()} compared={s().id in compared()} canCompare={Object.keys(compared()).length < MAX_COMPARED}
                onCompare={() => toggle(s().id)}
                onFollow={() => act(() => api.followStrategy(s().id))}
                onCopy={() => startEdit(s(), true)}
                onEdit={() => startEdit(s(), false)}
                onDelete={() => act(async () => { await api.deleteStrategy(s().id); pick("lib:seven_twelve"); })} />
            )}
          </Show>
        }>
          {(e) => <Editor initial={e()} onCancel={() => setEditing(null)} onSaved={async (s) => { setEditing(null); await refetch(); pick(s.id); }} />}
        </Show>
        <BacktestPanel strategies={list() ?? []} compared={compared()} onToggle={toggle} />
      </div>
    </div>
  );
}

function Item(props: { s: Strategy; picked: boolean; onPick: (id: string) => void }) {
  return (
    <button type="button" data-picked={props.picked || undefined} onClick={() => props.onPick(props.s.id)}>
      <span>{props.s.name}</span>
      <span class={spacer} />
      <Show when={props.s.followed}><Badge tone="accent" title="The strategy I follow: drift and alerts are measured against it">following</Badge></Show>
    </button>
  );
}

function Split(props: { targets: Strategy["targets"] }) {
  return (
    <div class={ui.split} role="img" aria-label={props.targets.map((t) => `${t.label} ${t.weight_pct}%`).join(", ")}>
      <For each={props.targets}>{(t) => <div style={{ width: `${t.weight_pct}%`, background: familyColor(t.family) }} title={`${t.label}: ${t.weight_pct}%`} />}</For>
    </div>
  );
}

function Detail(props: { s: Strategy; compared: boolean; canCompare: boolean; onCompare: () => void; onFollow: () => void; onCopy: () => void; onEdit: () => void; onDelete: () => void }) {
  const s = () => props.s;
  return (
    <Panel
      title={<span class={row}>{s().name}<Show when={s().followed}><Badge tone="accent">following</Badge></Show><Show when={s().own}><Badge plain>mine</Badge></Show></span>}
      extra={
        <div class={row}>
          <Checkbox checked={props.compared} disabled={!props.compared && !props.canCompare} onChange={props.onCompare} title={`Compare in the backtest below (up to ${MAX_COMPARED})`}>Compare</Checkbox>
          <Show when={!s().followed}><Button size="sm" variant="solid" onClick={props.onFollow} title="Drift on the Portfolio tab (and alerts) will be measured against it">Follow this strategy</Button></Show>
          <Show when={s().own} fallback={<Button size="sm" onClick={props.onCopy}>Copy and edit</Button>}>
            <Button size="sm" onClick={props.onEdit}>Edit</Button>
            <Button size="sm" variant="ghost" onClick={props.onDelete}>Delete</Button>
          </Show>
        </div>
      }
    >
      <Show when={s().author}><span class={mutedSmall}>{s().author}</span></Show>
      <Show when={s().description}><p class={css({ m: "0", fontSize: "sm", lineHeight: "1.5", maxW: "75ch" })}>{s().description}</p></Show>
      <Show when={s().links.length}>
        <div class={row}>
          <For each={s().links}>{(l) => <Button size="sm" variant="ghost" onClick={() => api.openUrl(l.url).catch(() => undefined)} title={l.url}>{l.label} ↗</Button>}</For>
        </div>
      </Show>
      <Split targets={s().targets} />
      <table class={ui.targets}>
        <thead><tr><th>Asset class</th><th data-num>Target</th><th>Example UK-listed fund (backtest proxy)</th></tr></thead>
        <tbody>
          <For each={s().targets}>
            {(t) => (
              <tr>
                <td><Swatch family={t.family} />{t.label}</td>
                <td data-num>{Number(t.weight_pct).toLocaleString("en-GB", { maximumFractionDigits: 2 })}%</td>
                <td><Show when={t.example_ticker} fallback={<span class={muted}>—</span>}><span class={mono}>{t.example_ticker}</span> <span class={muted}>{t.example_name}</span></Show></td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <span class={mutedSmall}>Rebalanced when an asset class is more than {s().band_pct} points from its target. The funds are examples, not advice.</span>
    </Panel>
  );
}

function Editor(props: { initial: StrategyInput; onCancel: () => void; onSaved: (s: Strategy) => void }) {
  const [e, setE] = createStore<StrategyInput>(structuredClone(props.initial));
  const [error, setError] = createSignal("");
  const [classes] = createResource(() => api.referenceData().then((r) => r.asset_classes.filter((c: RefOption) => c.id !== "unclassified")).catch(() => [] as RefOption[]));
  const total = () => e.targets.reduce((a, t) => a + (Number(t.weight_pct) || 0), 0);
  const save = async () => {
    setError("");
    try { props.onSaved(await api.saveStrategy(e)); } catch (err) { setError(errText(err)); }
  };
  return (
    <Panel title={e.id ? `Edit ${props.initial.name}` : "New strategy"} extra={<div class={row}><Button size="sm" variant="ghost" onClick={props.onCancel}>Cancel</Button><Button size="sm" variant="solid" onClick={save}>Save</Button></div>}>
      <div class={row}>
        <label class={`${field} ${css({ flex: "1" })}`}><span>Name</span><Input value={e.name} onInput={(ev) => setE("name", ev.currentTarget.value)} /></label>
        <label class={field}><span>Rebalancing band (points)</span><Input value={e.band_pct} onInput={(ev) => setE("band_pct", ev.currentTarget.value)} class={css({ w: "6rem" })} /></label>
      </div>
      <label class={field}><span>Notes</span><Input value={e.description} onInput={(ev) => setE("description", ev.currentTarget.value)} placeholder="Why this mix" /></label>
      <div class={css({ display: "flex", flexDirection: "column", gap: "1" })}>
        <For each={e.targets}>
          {(t, i) => (
            <div class={ui.editRow}>
              <Select value={t.asset_class} onChange={(v) => setE("targets", i(), "asset_class", v)} items={(classes() ?? []).map((c) => ({ value: c.id, label: c.label }))} />
              <Input value={t.weight_pct} onInput={(ev) => setE("targets", i(), "weight_pct", ev.currentTarget.value)} aria-label="weight %" />
              <Button size="sm" variant="ghost" onClick={() => setE("targets", (ts) => ts.filter((_, j) => j !== i()))} title="Remove">✕</Button>
            </div>
          )}
        </For>
        <div class={row}>
          <Button size="sm" onClick={() => setE("targets", (ts) => [...ts, { asset_class: (classes() ?? []).find((c) => !ts.some((x) => x.asset_class === c.id))?.id ?? "cash", weight_pct: "0" }])}>Add an asset class</Button>
          <span class={spacer} />
          <span class={Math.abs(total() - 100) > 0.1 ? css({ color: "danger", fontWeight: "semibold" }) : muted}>Total {total().toLocaleString("en-GB", { maximumFractionDigits: 2 })}%{Math.abs(total() - 100) > 0.1 ? " — must be 100%" : ""}</span>
        </div>
      </div>
      <Show when={error()}><Note tone="danger">{error()}</Note></Show>
    </Panel>
  );
}

const YEARS = [["", "As far back as possible"], ["2005", "Since 2005"], ["2010", "Since 2010"], ["2015", "Since 2015"], ["2020", "Since 2020"]] as const;

function BacktestPanel(props: { strategies: Strategy[]; compared: Record<string, number>; onToggle: (id: string) => void }) {
  const [withPortfolio, setWithPortfolio] = createSignal(store.get("bt-portfolio", true));
  const [from, setFrom] = createSignal<string>(store.get("bt-from", ""));
  const input = () => ({ strategies: Object.keys(props.compared), include_portfolio: withPortfolio(), from_year: from() ? Number(from()) : null });
  const [plan, { refetch: replan }] = createResource(() => JSON.stringify(input()), () => api.backtestPlan(input()).catch(() => null as HistoryPlan | null));
  const [result, { refetch: rerun }] = createResource(() => JSON.stringify(input()), () => api.runBacktest(input()).then((r) => ({ r, error: "" })).catch((e) => ({ r: null as Backtest | null, error: errText(e) })));
  const [running, setRunning] = createSignal(false);
  const [lines, setLines] = createSignal<string[]>([]);

  onMount(() => {
    const un = api.onHistory(({ step, running }: { step: HistoryStep; running: boolean }) => {
      setRunning(running);
      const line = step.kind === "fetched" ? `${step.ticker}: ${step.bars} months, ${step.from?.slice(0, 7)} to ${step.to?.slice(0, 7)}`
        : step.kind === "failed" ? `${step.ticker}: ${step.reason}`
        : step.kind === "stopped" ? (step.reason === "stopped" ? "Stopped." : step.reason)
        : step.kind === "wait" ? `Waiting ${Math.ceil(step.millis / 1000)} s for the API limits…` : "Done.";
      setLines((l) => [...l.slice(-8), line]);
      if (step.kind === "fetched" || !running) { void rerun(); void replan(); }
    }).catch(() => undefined);
    onCleanup(() => void un.then((u) => u?.()));
  });

  const fetchHistory = async () => {
    setLines([]);
    setRunning(true);
    try { await api.historyStart(await api.backtestTickers(input()), "monthly"); } catch (e) { setRunning(false); setLines([errText(e)]); }
  };

  const color = (id: string) => (id === "portfolio" ? PORTFOLIO_COLOR : SERIES[props.compared[id] ?? 0]);
  const chartLines = createMemo(() => (result()?.r?.series ?? []).map((s) => ({ id: s.id, name: s.name, values: s.values, color: color(s.id), strong: s.id === "portfolio" })));
  const pct = (x: number) => `${x.toLocaleString("en-GB", { minimumFractionDigits: 1, maximumFractionDigits: 1 })}%`;

  return (
    <Panel title="Backtest" extra={
      <div class={row}>
        <Checkbox checked={withPortfolio()} onChange={(v) => { setWithPortfolio(v); store.set("bt-portfolio", v); }}>My portfolio</Checkbox>
        <Select value={from()} onChange={(v) => { setFrom(v); store.set("bt-from", v); }} items={YEARS.map(([value, label]) => ({ value, label }))} />
      </div>
    }>
      <div class={row}>
        <For each={Object.keys(props.compared)}>
          {(id) => (
            <Badge plain>
              <span class={ui.key} style={{ background: color(id) }} />{props.strategies.find((s) => s.id === id)?.name ?? id}
              <button type="button" class={css({ all: "unset", cursor: "pointer", ml: "1", color: "fg.muted" })} onClick={() => props.onToggle(id)} title="Stop comparing">✕</button>
            </Badge>
          )}
        </For>
        <Show when={!Object.keys(props.compared).length}><span class={mutedSmall}>Tick "Compare" on up to {MAX_COMPARED} strategies.</span></Show>
        <span class={spacer} />
        <Show when={plan() && plan()!.to_fetch.length > 0 && !running()}>
          <Button variant="solid" size="sm" disabled={!plan()!.supported || plan()!.calls_left_today === 0} onClick={fetchHistory}
            title={`Monthly price history of ${plan()!.to_fetch.join(", ")} from ${plan()!.provider_name}: one call each. ${plan()!.calls_left_today} calls left today${plan()!.calls_needed > plan()!.calls_left_today ? " (the rest tomorrow)" : ""}. Kept for a week.`}>
            Fetch history · {Math.min(plan()!.calls_needed, plan()!.calls_left_today)} call{plan()!.calls_needed === 1 ? "" : "s"}
          </Button>
        </Show>
        <Show when={running()}><Button size="sm" onClick={() => api.historyStop()}>Stop</Button></Show>
      </div>
      <Show when={lines().length}><div class={`${mutedSmall} ${mono}`}><For each={lines()}>{(l) => <div>{l}</div>}</For></div></Show>
      <Show when={result()?.error}><Note>{result()!.error}</Note></Show>
      <Show when={result()?.r}>
        {(r) => (
          <>
            <Show when={r().series.length}>
              <span class={mutedSmall}>Growth of £10,000, {r().months[0]} to {r().months[r().months.length - 1]}, dividends reinvested, rebalanced at each strategy's band. Each asset class is stood for by its example fund; no fees or taxes (an ISA has none).</span>
              <GrowthChart months={r().months} lines={chartLines()} />
              <table class={ui.metrics}>
                <thead><tr><th>Strategy</th><th title="Compound annual growth">Per year</th><th title="Annualised standard deviation of monthly returns">Volatility</th><th title="Largest fall from a high">Worst fall</th><th title={`(return − ${r().risk_free_pct}% risk-free) / volatility`}>Sharpe</th><th>Rebalances</th><th>£10,000 became</th></tr></thead>
                <tbody>
                  <For each={r().series}>
                    {(s) => (
                      <tr>
                        <td><span class={ui.key} style={{ background: color(s.id) }} />{s.name}<Show when={s.left_out.length}><span class={mutedSmall} title="No fund stands for these: left out, the rest scaled up"> · without {s.left_out.join(", ")}</span></Show></td>
                        <td>{pct(s.cagr_pct)}</td>
                        <td>{pct(s.volatility_pct)}</td>
                        <td>−{pct(s.max_drawdown_pct)}</td>
                        <td>{s.sharpe == null ? "—" : s.sharpe.toFixed(2)}</td>
                        <td>{s.rebalances}</td>
                        <td>£{Math.round(s.values[s.values.length - 1] * 10_000).toLocaleString("en-GB")}</td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
              <span class={mutedSmall}>Sharpe uses {r().risk_free_from ? `the cash fund (${r().risk_free_from}, ${pct(r().risk_free_pct)} a year)` : "0%"} as the risk-free rate. Past returns say little about future ones.</span>
            </Show>
            <For each={r().skipped}>{(s) => <Note>{s.name}: {s.reason}{plan()?.to_fetch.length ? " (Fetch history above)." : "."}</Note>}</For>
          </>
        )}
      </Show>
    </Panel>
  );
}
