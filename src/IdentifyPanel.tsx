import { Show } from "solid-js";
import { api, type IdentifyPlan, type IdentifyStep } from "./api";
import { RunProgress, commonLine, createRun, type Run } from "./run";
import { Button } from "./ui";
import { mono, mutedSmall, row, spacer } from "./ui/styles";

/**
 * Looking up the holdings' tickers (VUSA, VHYL… from the Scottish Widows export) on the active
 * provider for their full names, kinds and a first guess of their asset classes. Each ticker is
 * asked once.
 */
export function createIdentify(props: { onChanged: () => void; onBudget: () => void }) {
  return createRun<IdentifyPlan, IdentifyStep>({
    plan: api.identifyPlan,
    start: api.identifyStart,
    stop: api.identifyStop,
    listen: api.onIdentify,
    pending: (p) => p.to_look_up,
    isItem: (s) => s.kind === "looked" || s.kind === "failed",
    isProblem: (s) => (s.kind === "looked" && !s.name) || s.kind === "failed" || (s.kind === "stopped" && s.reason !== "stopped"),
    onStep: (s, running) => {
      if (s.kind === "looked" && s.holdings_updated > 0) props.onChanged();
      if (s.kind === "looked" || s.kind === "failed" || !running) props.onBudget();
    },
  });
}

export type Identify = Run<IdentifyPlan, IdentifyStep>;

/** The "Look up N tickers" button, only while some ticker needs it. */
export function IdentifyButton(props: { id: Identify }) {
  const id = props.id;
  return (
    <Show when={!id.running() && id.pending().length > 0 ? id.plan() : null}>
      {(p) => {
        const n = () => Math.min(p().to_look_up.length, p().calls_left_today);
        const why = () =>
          !p().supported ? `No provider can do this yet.`
          : p().calls_left_today === 0 ? "No API calls left today for lookups: try again tomorrow."
          : `Get the full names, kinds and asset classes of ${p().to_look_up.join(", ")} from ${p().provider_name}.\n` +
            `Costs ${p().calls_needed} call${p().calls_needed > 1 ? "s" : ""}; ${p().calls_left_today} left today for lookups` +
            (p().calls_needed > p().calls_left_today ? ` (the rest tomorrow)` : "") + `.\nNames and classes you've set yourself are kept.`;
        return (
          <Button size="sm" variant="solid" disabled={!p().supported || n() === 0} onClick={id.start} title={why()}>
            Look up {Math.max(n(), 1)} ticker{n() === 1 ? "" : "s"} · {n()} call{n() === 1 ? "" : "s"}
          </Button>
        );
      }}
    </Show>
  );
}

function line(s: IdentifyStep) {
  if (s.kind === "looked") {
    return s.name
      ? <div><span class={mono}>{s.ticker}</span> → {s.name} <span data-dim>({s.symbol})</span></div>
      : <div data-dim><span class={mono}>{s.ticker}</span>: not listed on the LSE by this provider; set its name by hand</div>;
  }
  return commonLine(s, mono);
}

export function IdentifyProgress(props: { id: Identify }) {
  return (
    <RunProgress run={props.id} doing="Looking up tickers" name="Ticker lookup" line={line}
      again={<div class={row}><span class={mutedSmall}>{props.id.pending().length} ticker{props.id.pending().length > 1 ? "s" : ""} still to look up.</span><span class={spacer} /><IdentifyButton id={props.id} /></div>} />
  );
}
