import { For, Show, createSignal, onCleanup, onMount } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type ApiJob, type ApiLogEntry, type ApiStatus, type ProviderStatus } from "./api";
import { Badge, Button, Note, Panel } from "./ui";
import { big, mono, muted, mutedSmall, nums, row, spacer } from "./ui/styles";

const MAX_LOG = 300;
const DAY = 86_400_000;

/** Colour per budget feature: the series follow the feature, never its rank. */
const FEATURE_COLOR: Record<string, string> = {
  prices: "var(--colors-accent)",
  identify: "var(--colors-fg-muted)",
};
const featureColor = (f: string) => FEATURE_COLOR[f] ?? "var(--colors-border)";

const ui = {
  page: css({ display: "flex", flexDirection: "column", gap: "2.5" }),
  grid: css({ display: "grid", gridTemplateColumns: "minmax(0, 1.3fr) minmax(0, 1fr)", gap: "4", "@media (max-width: 900px)": { gridTemplateColumns: "1fr" } }),
  block: css({ display: "flex", flexDirection: "column", gap: "1.5", minW: "0", "& h3": { fontSize: "xs", fontWeight: "semibold", color: "fg.muted", textTransform: "uppercase", letterSpacing: "0.04em", m: "0" } }),
  // the day's budget: one segment per feature, 2px surface gap between them
  meter: css({ display: "flex", gap: "2px", h: "3", rounded: "sm", overflow: "hidden", bg: "bg.subtle", position: "relative", "& > div": { h: "full" } }),
  reserve: css({ position: "absolute", top: "0", bottom: "0", borderLeftWidth: "2px", borderStyle: "dashed", borderColor: "fg" }),
  swatch: css({ display: "inline-block", w: "2.5", h: "2.5", rounded: "sm", mr: "1", verticalAlign: "middle" }),
  facts: css({ display: "grid", gridTemplateColumns: "auto 1fr", gap: "0.5 3", fontSize: "sm", "& > span:nth-child(odd)": { color: "fg.muted" }, "& > span:nth-child(even)": { fontVariantNumeric: "tabular-nums" } }),
  features: css({
    borderCollapse: "collapse", fontSize: "sm", alignSelf: "flex-start", minW: "22rem",
    "& td, & th": { py: "0.5", pr: "6", textAlign: "left", fontWeight: "normal" },
    "& th": { color: "fg.muted", fontSize: "xs" },
    "& [data-num]": { textAlign: "right", fontVariantNumeric: "tabular-nums" },
  }),
  log: css({
    fontFamily: "mono", fontSize: "xs", overflow: "auto", maxH: "420px",
    "& > div": { display: "grid", gridTemplateColumns: "88px 68px 72px 1fr", gap: "2", px: "2", py: "0.5", borderBottomWidth: "1px", borderColor: "bg.subtle" },
    "& [data-kind]": { fontWeight: "semibold" },
    "& [data-kind=CALL]": { color: "fg" },
    "& [data-kind=CACHE]": { color: "ok" },
    "& [data-kind=WAIT], & [data-kind=BUSY], & [data-kind=REFUSED]": { color: "warn" },
    "& [data-kind=ERROR]": { color: "danger" },
    "& [data-msg]": { wordBreak: "break-word" },
  }),
};

const time = (ms: number) => new Date(ms).toLocaleTimeString("en-GB", { hour12: false });
const utcTime = (ms: number) => new Date(ms).toISOString().slice(11, 19) + " UTC";
function span(ms: number) {
  const s = Math.max(0, Math.ceil(ms / 1000));
  if (s < 60) return `${s} s`;
  const m = Math.floor(s / 60);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
}

/** The day's calls on a 24 h UTC strip: one tick per call, a line for now. */
function DayStrip(props: { p: ProviderStatus; now: number }) {
  const x = (t: number) => Math.max(0, Math.min(100, ((t - props.p.day_start) / DAY) * 100));
  return (
    <div>
      <svg viewBox="0 0 100 12" preserveAspectRatio="none" class={css({ w: "full", h: "28px", display: "block", bg: "bg.subtle", rounded: "sm" })} role="img"
        aria-label={`${props.p.calls_today.length} calls today`}>
        <For each={[25, 50, 75]}>{(g) => <line x1={g} x2={g} y1="0" y2="12" stroke="currentColor" stroke-opacity="0.15" stroke-width="0.2" vector-effect="non-scaling-stroke" />}</For>
        <rect x={0} width={x(props.now)} y="0" height="12" fill="currentColor" fill-opacity="0.04" />
        <line x1={x(props.now)} x2={x(props.now)} y1="0" y2="12" stroke="var(--colors-fg-muted)" stroke-width="1" vector-effect="non-scaling-stroke" />
        <For each={props.p.calls_today}>
          {(t) => (
            <g>
              {/* the hit target is wider than the mark */}
              <rect x={x(t) - 0.6} y="0" width="1.2" height="12" fill="transparent"><title>{`Call at ${time(t)} (${utcTime(t)})`}</title></rect>
              <rect x={x(t) - 0.15} y="2" width="0.3" height="8" rx="0.15" fill="var(--colors-accent)" pointer-events="none" />
            </g>
          )}
        </For>
      </svg>
      <div class={`${row} ${mutedSmall} ${nums}`}>
        <span>00:00</span><span class={spacer} /><span>06:00</span><span class={spacer} /><span>12:00</span><span class={spacer} /><span>18:00</span><span class={spacer} /><span>24:00 UTC</span>
      </div>
    </div>
  );
}

function Budget(props: { p: ProviderStatus; now: number }) {
  const b = () => props.p.budget;
  const pct = (n: number) => `${(100 * n) / Math.max(1, b().calls_per_day)}%`;
  const used = () => props.p.features.filter((f) => f.used_today > 0);
  return (
    <div class={ui.block}>
      <h3>Today's budget</h3>
      <div class={row}>
        <span class={big}>{b().left_today}</span>
        <span class={muted}>of {b().calls_per_day} calls left{b().calls_per_minute ? ` · at most ${b().calls_per_minute} a minute` : ""}</span>
      </div>
      <div class={ui.meter} role="img" aria-label={`${b().used_today} of ${b().calls_per_day} calls used today`}>
        <For each={used()}>
          {(f) => <div style={{ width: pct(f.used_today), background: featureColor(f.feature) }} title={`${f.label}: ${f.used_today} call${f.used_today === 1 ? "" : "s"}`} />}
        </For>
        <Show when={b().reserved_for_prices > 0}>
          <div class={ui.reserve} style={{ left: pct(b().calls_per_day - b().reserved_for_prices) }}
            title={`The last ${b().reserved_for_prices} calls of the day are kept for price refreshes: lookups stop here.`} />
        </Show>
      </div>
      <table class={ui.features}>
        <thead><tr><th>Feature</th><th data-num>Used today</th><th data-num>May still use</th></tr></thead>
        <tbody>
          <For each={props.p.features}>
            {(f) => (
              <tr>
                <td><span class={ui.swatch} style={{ background: featureColor(f.feature) }} />{f.label}</td>
                <td data-num>{f.used_today}</td>
                <td data-num>{f.left_today}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
      <Show when={b().reserved_for_prices > 0}>
        <span class={mutedSmall}>The dashed line: lookups stop {b().reserved_for_prices} calls before the end, so prices can always be refreshed.</span>
      </Show>
      <DayStrip p={props.p} now={props.now} />
    </div>
  );
}

function jobLine(j: ApiJob, now: number) {
  if (!j.running) return <Badge plain>idle</Badge>;
  if (j.wait_until && j.wait_until > now) return <Badge plain tone="warnOutline">waiting its turn · {span(j.wait_until - now)}</Badge>;
  return <Badge plain tone="accent">running</Badge>;
}

/** `lead`: the jobs (shared by all the providers) are listed on this one. */
function Queue(props: { p: ProviderStatus; jobs: ApiJob[]; now: number; lead: boolean }) {
  const q = () => props.p.queue;
  const lane = () => {
    if (q().in_flight) return <Badge plain tone="accent">sending a request</Badge>;
    if (q().blocked_until && q().blocked_until! > props.now) return <Badge plain tone="warnOutline">backing off ("too fast") · {span(q().blocked_until! - props.now)}</Badge>;
    if (q().next_call_at && q().next_call_at! > props.now) return <span>next call in {span(q().next_call_at! - props.now)}</span>;
    return <span>ready</span>;
  };
  return (
    <div class={ui.block}>
      <h3>Queue</h3>
      <div class={ui.facts}>
        <span>Requests</span><span>{lane()}</span>
        <span>Last minute</span><span>{q().calls_last_minute}{props.p.budget.calls_per_minute ? ` of ${props.p.budget.calls_per_minute}` : ""} calls</span>
        <Show when={props.lead}>
          <For each={props.jobs}>{(j) => <><span>{j.label}</span><span>{jobLine(j, props.now)}</span></>}</For>
        </Show>
      </div>
    </div>
  );
}

function Cache(props: { p: ProviderStatus }) {
  const c = () => props.p.cache;
  const s = () => props.p.session;
  return (
    <div class={ui.block}>
      <h3>Cache</h3>
      <div class={ui.facts}>
        <span>Tickers looked up</span><span>{c().tickers_found + c().tickers_not_listed} ({c().tickers_found} found, {c().tickers_not_listed} not listed)</span>
        <span>Quotes kept</span><span>{c().quotes} ({c().quotes_fresh} fresh, under {c().quote_fresh_hours} h)</span>
      </div>
      <h3>Since the app started</h3>
      <div class={ui.facts}>
        <span>Calls</span><span>{s().calls}{s().errors ? ` · ${s().errors} failed` : ""}{s().busy ? ` · ${s().busy} "too fast"` : ""}{s().refused ? ` · ${s().refused} refused` : ""}</span>
        <span>From the cache</span><span>{s().cache_hits}{s().hit_rate_pct != null ? ` (${s().hit_rate_pct}% of requests)` : ""}</span>
      </div>
    </div>
  );
}

function ProviderPanel(props: { p: ProviderStatus; jobs: ApiJob[]; now: number; lead: boolean }) {
  const resets = () => props.p.day_start + DAY - props.now;
  return (
    <Panel
      title={<span class={row}>{props.p.provider_name}<Show when={!props.p.has_key}><Badge tone="dangerOutline">no key</Badge></Show></span>}
      extra={<span class={mutedSmall} title="The provider's day starts at midnight UTC">resets in {span(resets())}</span>}
    >
      <div class={ui.grid}>
        <Budget p={props.p} now={props.now} />
        <div class={css({ display: "flex", flexDirection: "column", gap: "3" })}>
          <Queue p={props.p} jobs={props.jobs} now={props.now} lead={props.lead} />
          <Cache p={props.p} />
        </div>
      </div>
    </Panel>
  );
}

/** API tab: each provider's budget, queue and caches, and the request log (also in the log file). */
export default function ApiView() {
  const [st, setSt] = createSignal<ApiStatus | null>(null);
  const [log, setLog] = createSignal<ApiLogEntry[]>([]);
  const [error, setError] = createSignal("");
  const [now, setNow] = createSignal(Date.now());

  const read = () =>
    api.apiStatus().then((s) => {
      setSt(s);
      setLog(s.log.slice(-MAX_LOG));
      setError("");
    }).catch((e) => setError(errText(e)));

  let pending: ReturnType<typeof setTimeout> | undefined;
  onMount(() => {
    void read();
    const un = api.onApiLog((e) => {
      setLog((l) => [...l.slice(-(MAX_LOG - 1)), e]);
      // a burst of entries: one read
      clearTimeout(pending);
      pending = setTimeout(() => void read(), 300);
    }).catch(() => undefined);
    // countdowns tick every second; jobs and the minute window are re-read every 5 s
    let n = 0;
    const t = setInterval(() => {
      setNow(Date.now());
      if (++n % 5 === 0) void read();
    }, 1000);
    onCleanup(() => {
      clearInterval(t);
      clearTimeout(pending);
      void un.then((u) => u?.());
    });
  });

  const shown = () => (st()?.providers ?? []).filter((p) => p.implemented || p.calls_today.length > 0);
  const hidden = () => (st()?.providers ?? []).filter((p) => !p.implemented && p.calls_today.length === 0);

  return (
    <div class={ui.page}>
      <div class={row}>
        <h2 class={css({ fontSize: "lg", fontWeight: "bold", m: "0" })}>API</h2>
        <span class={mutedSmall}>What the market data calls are spent on. Every call goes through one queue: spaced out, within the per-minute and daily budget, answered from the cache when it can.</span>
      </div>
      <Show when={error()}><Note tone="danger">{error()}</Note></Show>
      <Show when={st()} fallback={<span class={muted}>Loading…</span>}>
        {(s) => (
          <>
            <For each={shown()}>{(p) => <ProviderPanel p={p} jobs={s().jobs} now={now()} lead={p.provider === shown().find((x) => x.has_key)?.provider} />}</For>
            <Show when={hidden().length}>
              <span class={mutedSmall}>{hidden().map((p) => p.provider_name).join(", ")}: no adapter yet (next steps in the plan).</span>
            </Show>
            <Panel
              title="Log"
              extra={
                <div class={row}>
                  <span class={`${mutedSmall} ${mono}`} title="Every call, error, wait, refusal and cache hit is appended to this file">{s().log_path}</span>
                  <Button size="sm" onClick={() => navigator.clipboard.writeText(s().log_path).catch(() => {})}>Copy path</Button>
                </div>
              }
            >
              <div class={ui.log}>
                <For each={[...log()].reverse()}>
                  {(e) => (
                    <div>
                      <span class={muted} title={utcTime(e.at)}>{time(e.at)}</span>
                      <span data-kind={e.kind}>{e.kind}</span>
                      <span class={muted}>{e.feature}</span>
                      <span data-msg>{e.message}</span>
                    </div>
                  )}
                </For>
                <Show when={!log().length}><div class={muted}>No request since the app started.</div></Show>
              </div>
            </Panel>
          </>
        )}
      </Show>
    </div>
  );
}
