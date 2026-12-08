import { For, Show, createResource, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { css } from "styled-system/css";
import { errText } from "./api";
import { Button, Note, Panel } from "./ui";

/** The steps every background job shares (application `market_data::run`). */
export type CommonStep = { kind: "failed"; ticker: string; reason: string } | { kind: "wait"; millis: number } | { kind: "done" } | { kind: "stopped"; reason: string };

/**
 * A background job against the data provider (ticker lookups, price refresh): its plan (what
 * it would cost), whether it runs, its steps. Out of the way when there's nothing to do: its
 * button shows only when `pending(plan)` isn't empty, its panel only while it runs, and
 * afterwards only if something needs me (`isProblem`), until dismissed.
 */
export function createRun<P, S extends { kind: string }>(o: {
  plan: () => Promise<P>;
  start: () => Promise<void>;
  stop: () => Promise<void>;
  listen: (cb: (e: { step: S; running: boolean }) => void) => Promise<() => void>;
  pending: (p: P) => string[];
  /** A step that finishes one item (for "3 of 15"). */
  isItem: (s: S) => boolean;
  /** A step worth showing once the run is over. */
  isProblem: (s: S) => boolean;
  onStep?: (s: S, running: boolean) => void;
}) {
  const [plan, { refetch }] = createResource(() => o.plan().catch(() => null));
  const [running, setRunning] = createSignal(false);
  const [log, setLog] = createSignal<S[]>([]);
  const [error, setError] = createSignal("");
  const [total, setTotal] = createSignal(0);

  onMount(() => {
    const unlisten = o.listen(({ step, running }) => {
      setRunning(running);
      setLog([...log(), step]);
      o.onStep?.(step, running);
      if (!running) refetch();
    }).catch(() => undefined);
    onCleanup(() => unlisten.then((u) => u?.()));
  });

  const pending = () => { const p = plan(); return p ? o.pending(p) : []; };
  const start = async () => {
    setLog([]);
    setError("");
    setTotal(pending().length);
    try {
      setRunning(true);
      await o.start();
    } catch (e) {
      setRunning(false);
      setError(errText(e));
    }
  };
  const done = () => log().filter(o.isItem).length;
  const problems = () => log().filter(o.isProblem);
  return {
    plan, running, log, error, total, pending, done, problems, start,
    stop: () => o.stop().catch(() => undefined),
    dismiss: () => { setLog([]); setError(""); },
    /** After holdings change (an import, an edit): the plan may change. */
    refresh: () => { if (!running()) refetch(); },
    showPanel: () => running() || !!error() || problems().length > 0,
  };
}

export type Run<P, S extends { kind: string }> = ReturnType<typeof createRun<P, S>>;

const ui = {
  log: css({ maxH: "32", overflow: "auto", fontSize: "xs", display: "flex", flexDirection: "column", gap: "0.5", "& [data-dim]": { color: "fg.muted" }, "& [data-bad]": { color: "danger" } }),
};

/** The lines every job shares; `line` renders the job's own steps. */
export function commonLine(s: CommonStep, mono: string): JSX.Element {
  switch (s.kind) {
    case "failed": return <div data-bad><span class={mono}>{s.ticker}</span>: {s.reason}</div>;
    case "wait": return <div data-dim>Waiting {Math.ceil(s.millis / 1000)} s for the API limits (calls are spaced out, at most a few a minute)…</div>;
    case "done": return <div data-dim>Done.</div>;
    case "stopped": return <div data-bad>{s.reason === "stopped" ? "Stopped." : s.reason}</div>;
  }
}

/** Progress while running; afterwards only what needs attention, until dismissed. */
export function RunProgress<P, S extends { kind: string }>(props: {
  run: Run<P, S>;
  /** e.g. "Refreshing prices" */
  doing: string;
  /** e.g. "Price refresh" */
  name: string;
  line: (s: S) => JSX.Element;
  /** Shown under the problems when items are left (usually the job's button). */
  again?: JSX.Element;
}) {
  const r = props.run;
  return (
    <Show when={r.showPanel()}>
      <Panel
        title={r.running() ? `${props.doing}… ${r.done()} of ${r.total()}` : `${props.name}: needs a look`}
        extra={
          <Show when={r.running()} fallback={<Button size="sm" variant="ghost" onClick={r.dismiss} title="Hide">✕</Button>}>
            <Button size="sm" onClick={r.stop}>Stop</Button>
          </Show>
        }
      >
        <Show when={r.error()}><Note tone="danger">{r.error()}</Note></Show>
        <div class={ui.log}>
          <For each={r.running() ? r.log() : r.problems()}>{props.line}</For>
        </div>
        <Show when={!r.running() && r.pending().length > 0 && props.again}>{props.again}</Show>
      </Panel>
    </Show>
  );
}
