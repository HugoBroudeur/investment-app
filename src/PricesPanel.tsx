import { Show } from "solid-js";
import { api, viaText, type RefreshPlan, type RefreshStep } from "./api";
import * as f from "./format";
import { RunProgress, commonLine, createRun, type Run } from "./run";
import { Button } from "./ui";
import { mono, mutedSmall, row, spacer } from "./ui/styles";

/**
 * Refreshing the holdings' prices: one call per looked-up ticker whose quote is due (quotes are
 * kept 6 hours), from EODHD first, or the next provider with a key when it is out of calls.
 * Holdings no provider lists keep their price.
 */
export function createPrices(props: { onChanged: () => void; onBudget: () => void }) {
  return createRun<RefreshPlan, RefreshStep>({
    plan: api.pricesPlan,
    start: api.pricesStart,
    stop: api.pricesStop,
    listen: api.onPrices,
    pending: (p) => p.to_refresh,
    isItem: (s) => s.kind === "priced" || s.kind === "failed",
    isProblem: (s) => s.kind === "failed" || (s.kind === "stopped" && s.reason !== "stopped"),
    onStep: (s, running) => {
      if (s.kind === "priced" && s.holdings_updated > 0) props.onChanged();
      if (s.kind === "priced" || s.kind === "failed" || !running) props.onBudget();
    },
  });
}

export type Prices = Run<RefreshPlan, RefreshStep>;

export const PROVIDER_NAMES: Record<string, string> = { alpha_vantage: "Alpha Vantage", eodhd: "EODHD", fmp: "FMP" };

/** "Refresh prices · N calls", only when some quote is due (`always`: also when none is, disabled). */
export function PricesButton(props: { run: Prices; variant?: "solid" | "outline"; size?: "sm"; always?: boolean }) {
  const r = props.run;
  return (
    <Show when={!r.running() && (props.always || r.pending().length > 0) ? r.plan() : null}>
      {(p) => {
        const n = () => Math.min(p().to_refresh.length, p().calls_left_today);
        const why = () =>
          !p().supported ? `No provider can do this yet.`
          : p().to_refresh.length === 0 ? [
              `Every looked-up price was fetched in the last 6 hours${p().fresh ? ` (${p().fresh})` : ""}: nothing to ask.`,
              p().not_looked_up.length ? `Not looked up yet (Portfolio → Look up tickers): ${p().not_looked_up.join(", ")}.` : "",
            ].filter(Boolean).join("\n")
          : p().calls_left_today === 0 ? `No API calls left today on any provider with a key (${viaText(p().via) || p().provider_name}): try again tomorrow, or add another provider's key in Settings.`
          : [
              `Latest prices of ${p().to_refresh.join(", ")} from ${p().provider_name}.`,
              `Costs ${p().calls_needed} call${p().calls_needed > 1 ? "s" : ""}; ${p().calls_left_today} left today` + (p().calls_needed > p().calls_left_today ? " (the rest tomorrow)" : "") + ".",
              p().via.length > 1 ? `Asked in turn, each until it's out of calls: ${viaText(p().via)}.` : "",
              p().fresh ? `${p().fresh} fetched in the last 6 hours: not asked again.` : "",
              p().not_looked_up.length ? `Not looked up yet (look the tickers up first): ${p().not_looked_up.join(", ")}.` : "",
              p().not_covered.length ? `Not covered by ${p().provider_name}, price kept: ${p().not_covered.join(", ")}.` : "",
            ].filter(Boolean).join("\n");
        return (
          <Button variant={props.variant ?? "solid"} size={props.size} disabled={!p().supported || n() === 0} onClick={r.start} title={why()}>
            {p().to_refresh.length === 0 ? "Prices up to date" : `Refresh prices · ${n()} call${n() === 1 ? "" : "s"}`}
          </Button>
        );
      }}
    </Show>
  );
}

function line(s: RefreshStep) {
  if (s.kind === "priced") {
    const change = s.change_pct == null ? "" : ` (${f.signedPct(s.change_pct)} on the day)`;
    return (
      <div>
        <span class={mono}>{s.ticker}</span> {f.price(s.price, s.currency)} <span data-dim>{f.date(s.as_of)}{change} · {PROVIDER_NAMES[s.provider] ?? s.provider}</span>
      </div>
    );
  }
  return commonLine(s, mono);
}

export function PricesProgress(props: { run: Prices }) {
  return (
    <RunProgress run={props.run} doing="Refreshing prices" name="Price refresh" line={line}
      again={<div class={row}><span class={mutedSmall}>{props.run.pending().length} price{props.run.pending().length > 1 ? "s" : ""} still due.</span><span class={spacer} /><PricesButton run={props.run} /></div>} />
  );
}
