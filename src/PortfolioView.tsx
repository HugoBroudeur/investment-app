import { For, Show, createResource, createSignal, onCleanup, onMount } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type HoldingRow, type PortfolioSort, type SortKey, type WatchMessage } from "./api";
import AllocationChart from "./AllocationChart";
import DriftPanel from "./DriftPanel";
import { Swatch } from "./family";
import HoldingForm from "./HoldingForm";
import { IdentifyButton, IdentifyProgress, createIdentify } from "./IdentifyPanel";
import { PricesButton, PricesProgress, createPrices } from "./PricesPanel";
import ImportPanel from "./ImportPanel";
import * as f from "./format";
import { store } from "./store";
import { Badge, Button, Note, Panel } from "./ui";
import { muted, mutedSmall, spacer, table } from "./ui/styles";

const ui = {
  head: css({ display: "flex", alignItems: "center", gap: "2", mb: "2.5", "& h2": { fontSize: "lg", fontWeight: "bold", m: "0" } }),
  tiles: css({ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: "2.5", mb: "2.5" }),
  tile: css({
    bg: "bg.surface", borderWidth: "1px", rounded: "lg", px: "3", py: "2.5", display: "flex", flexDirection: "column", gap: "0.5",
    "& > span": { fontSize: "xs", color: "fg.muted" },
    "& > strong": { fontSize: "xl", fontWeight: "bold", fontVariantNumeric: "tabular-nums" },
    "& > small": { fontSize: "xs", color: "fg.muted", fontVariantNumeric: "tabular-nums" },
    "& [data-tone=gain]": { color: "gain" }, "& [data-tone=loss]": { color: "loss" }, "& [data-stale]": { color: "warn" },
  }),
  grid: css({ display: "grid", gridTemplateColumns: "minmax(0, 1fr) 340px", gap: "2.5", alignItems: "start", "@media (max-width: 1150px)": { gridTemplateColumns: "minmax(0, 1fr)" } }),
  stack: css({ display: "flex", flexDirection: "column", gap: "2.5", minW: "0" }),
  tableWrap: css({ overflowX: "auto" }),
  empty: css({ textAlign: "center", py: "10", color: "fg.muted", "& p": { my: "1" }, "& div": { display: "flex", gap: "2", justifyContent: "center", mt: "3" } }),
};

const COLS: { key: SortKey; label: string; num?: boolean; title?: string }[] = [
  { key: "name", label: "Holding" },
  { key: "asset_class", label: "Asset class" },
  { key: "units", label: "Units", num: true },
  { key: "price", label: "Price", num: true, title: "Unit price, with its date" },
  { key: "value", label: "Value", num: true },
  { key: "value", label: "Weight", num: true, title: "Share of the valued total" },
  { key: "book_cost", label: "Book cost", num: true, title: "What the units cost in total" },
  { key: "gain", label: "Gain", num: true },
  { key: "gain_pct", label: "Gain %", num: true },
];

/** Prices older than this many days are shown as stale. */
const STALE_DAYS = 7;

export default function PortfolioView(props: { onBudget: () => void }) {
  const [sort, setSort] = createSignal<PortfolioSort>(store.get("portfolio.sort", { key: "value", desc: true }));
  const [error, setError] = createSignal("");
  const [portfolio, { refetch }] = createResource(sort, (s) => api.getPortfolio(s).catch((e) => { setError(errText(e)); return null; }));
  const [refs] = createResource(() => api.referenceData());
  // null = closed, "new" = add, a row = edit
  const [editing, setEditing] = createSignal<HoldingRow | "new" | null>(null);
  const [importing, setImporting] = createSignal(false);
  // The downloads watch: its state, the files it ignored, and the export it found (which opens
  // the import preview).
  const [watch, setWatch] = createSignal<{ folder: string; until: number } | null>(null);
  const [ignored, setIgnored] = createSignal<{ file_name: string; reason: string }[]>([]);
  const [incoming, setIncoming] = createSignal<{ text: string; fileName: string } | undefined>();
  onMount(() => {
    const stop = api.onDownloadWatch((m: WatchMessage) => {
      if (m.kind === "watching") { setWatch({ folder: m.folder, until: m.until_ms }); setIgnored([]); }
      else if (m.kind === "ignored") setIgnored([...ignored(), { file_name: m.file_name, reason: m.reason }]);
      else if (m.kind === "found") { setWatch(null); setEditing(null); setIncoming({ text: m.text, fileName: m.file_name }); setImporting(true); }
      else if (m.kind === "stopped") { setWatch(null); if (!["found", "stopped", "timeout"].includes(m.reason)) setError(`Watching the downloads folder stopped: ${m.reason}`); }
    }).catch(() => undefined);
    onCleanup(() => { stop.then((s) => s?.()); api.stopDownloadWatch().catch(() => undefined); });
  });

  /** Opens the Scottish Widows site in the browser, the import panel, and watches the downloads folder for the export. */
  const importSW = () => {
    setEditing(null);
    setIncoming(undefined);
    setImporting(true);
    api.openBrokerInBrowser().catch((e) => setError(errText(e)));
    api.startDownloadWatch().catch((e) => setError(errText(e)));
  };
  const closeImport = () => {
    setImporting(false);
    setIncoming(undefined);
    if (watch()) api.stopDownloadWatch().catch(() => undefined);
  };

  const sortBy = (key: SortKey) => {
    const cur = sort();
    // text columns start A→Z, numbers largest first
    const next = { key, desc: cur.key === key ? !cur.desc : !(key === "name" || key === "asset_class") };
    setSort(next);
    store.set("portfolio.sort", next);
  };
  const reload = () => { setError(""); refetch(); props.onBudget(); identify.refresh(); prices.refresh(); };
  const identify = createIdentify({ onChanged: () => reload(), onBudget: props.onBudget });
  const prices = createPrices({ onChanged: () => { setError(""); refetch(); }, onBudget: props.onBudget });
  const stale = () => { const a = f.ageDays(portfolio()?.oldest_price); return a != null && a > STALE_DAYS; };
  /** Share of an asset family, in % ("0" when none). */
  const fam = (id: string) => portfolio()?.families.find((s) => s.family === id)?.weight_pct ?? "0";

  return (
    <div>
      <div class={ui.head}>
        <h2>Portfolio</h2>
        <span class={mutedSmall}>Scottish Widows Stocks &amp; Shares ISA</span>
        <span class={spacer} />
        <PricesButton run={prices} variant="outline" />
        <Button pressed={importing()} variant="outline" onClick={importSW} title="Opens the Scottish Widows site in your browser: export your valuation, then pick the file here">Import Scottish Widows portfolio…</Button>
        <Button variant="solid" onClick={() => { setEditing("new"); setImporting(false); }}>Add holding</Button>
      </div>

      <Show when={error()}><Note tone="danger" class={css({ mb: "2.5" })}>{error()}</Note></Show>

      <Show when={importing()}>
        <div class={css({ mb: "2.5" })}>
          {/* keyed: an export found in the downloads re-creates the panel with its text */}
          <Show when={incoming() ?? true} keyed>
            {(init) => (
              <ImportPanel initial={init === true ? undefined : init} watch={watch()} ignored={ignored()}
                onStopWatch={() => api.stopDownloadWatch().catch(() => undefined)} onOpenSite={importSW}
                onClose={closeImport} onImported={reload} />
            )}
          </Show>
        </div>
      </Show>
      <Show when={editing() && refs()}>
        <div class={css({ mb: "2.5" })}>
          <HoldingForm holding={editing() === "new" ? null : (editing() as HoldingRow)} refs={refs()!} onClose={() => setEditing(null)} onSaved={() => { setEditing(null); reload(); }} />
        </div>
      </Show>

      <Show when={portfolio()} fallback={<Show when={!error()}><p class={muted}>Loading…</p></Show>}>
        {(p) => (
          <Show
            when={p().holdings > 0}
            fallback={
              <Panel>
                <div class={ui.empty}>
                  <p><strong>No holdings yet.</strong></p>
                  <p>Import your Scottish Widows share dealing valuation (export it from the site, then pick the file), or add your holdings by hand.</p>
                  <div>
                    <Button variant="outline" onClick={importSW}>Import Scottish Widows portfolio…</Button>
                    <Button variant="solid" onClick={() => setEditing("new")}>Add holding</Button>
                  </div>
                </div>
              </Panel>
            }
          >
            <div class={ui.tiles}>
              <div class={ui.tile}>
                <span>Total value</span>
                <strong>{f.money(p().total_value)}</strong>
                <small>{p().holdings} holdings{p().unvalued ? ` · ${p().unvalued} without a value` : ""}</small>
              </div>
              <div class={ui.tile}>
                <span>Gain / loss</span>
                <strong data-tone={f.tone(p().total_gain)}>{f.signedMoney(p().total_gain)}</strong>
                <small>
                  <Show when={p().total_gain != null} fallback="add book costs to see gains">
                    <span data-tone={f.tone(p().total_gain_pct)}>{f.signedPct(p().total_gain_pct)}</span> on {f.money(p().costed_book_cost)} invested
                    {p().without_cost ? ` · ${p().without_cost} without a cost` : ""}
                  </Show>
                </small>
              </div>
              <div class={ui.tile}>
                <span>Equity / bonds</span>
                <strong>{f.pct(fam("equity"))} / {f.pct(fam("bonds"))}</strong>
                <small>{p().allocation[0] ? `largest class: ${p().allocation[0].label} ${f.pct(p().allocation[0].weight_pct)}` : "—"}</small>
              </div>
              <div class={ui.tile}>
                <span>Prices as of</span>
                <strong data-stale={stale() || undefined}>{f.date(p().newest_price)}</strong>
                <small data-stale={stale() || undefined}>
                  {p().oldest_price && p().oldest_price !== p().newest_price ? `oldest ${f.date(p().oldest_price)}` : "entered or imported prices"}
                  {stale() ? " · some prices are over a week old" : ""}
                </small>
              </div>
            </div>

            <div class={ui.grid}>
              <div class={ui.stack}>
                <PricesProgress run={prices} />
                <IdentifyProgress id={identify} />
                <Panel title="Holdings" extra={<><IdentifyButton id={identify} /><span class={mutedSmall}>click a row to edit</span></>} bare>
                  <div class={ui.tableWrap}>
                    <table class={table}>
                      <thead>
                        <tr>
                          <For each={COLS}>
                            {(c) => (
                              <th data-num={c.num || undefined} data-sort data-sorted={(sort().key === c.key && c.label !== "Weight") || undefined} title={(c.title ? c.title + "\n" : "") + "Click to sort"} onClick={() => sortBy(c.key)}>
                                {c.label}{sort().key === c.key && c.label !== "Weight" ? (sort().desc ? " ↓" : " ↑") : ""}
                              </th>
                            )}
                          </For>
                        </tr>
                      </thead>
                      <tbody>
                        <For each={p().rows}>
                          {(r) => (
                            <tr data-click data-picked={(editing() as HoldingRow | null)?.id === r.id || undefined} data-dim={r.value == null || undefined} onClick={() => { setEditing(r); setImporting(false); }}>
                              <td data-wrap>
                                {r.name}
                                <Show when={r.coverage === "not_listed" || r.coverage === "no_ticker"}>
                                  {" "}<Badge plain title={r.coverage_note ?? undefined}>manual price</Badge>
                                </Show>
                                <small>{[r.isin, r.ticker, r.kind_label].filter(Boolean).join(" · ")}</small>
                              </td>
                              <td data-wrap><Swatch family={r.asset_family} />{r.asset_class_label}</td>
                              <td data-num>{r.kind === "cash" ? "" : f.units(r.units)}</td>
                              <td data-num title={r.price_source ? `from ${r.price_source === "import" ? "an import" : r.price_source === "manual" ? "manual entry" : r.price_source === "alpha_vantage" ? "Alpha Vantage" : r.price_source === "fmp" ? "FMP" : r.price_source === "eodhd" ? "EODHD" : r.price_source}` : undefined}>
                                {f.price(r.price, r.price_currency)}
                                <Show when={r.price_date && r.kind !== "cash"}><small data-stale={(f.ageDays(r.price_date) ?? 0) > STALE_DAYS || undefined}>{f.date(r.price_date)}</small></Show>
                              </td>
                              <td data-num>
                                {f.money(r.value)}
                                <Show when={r.unvalued_reason}><small>{r.unvalued_reason}</small></Show>
                              </td>
                              <td data-num>{f.pct(r.weight_pct)}</td>
                              <td data-num>{f.money(r.book_cost)}</td>
                              <td data-num data-tone={f.tone(r.gain)}>{f.signedMoney(r.gain)}</td>
                              <td data-num data-tone={f.tone(r.gain_pct)}>{f.signedPct(r.gain_pct)}</td>
                            </tr>
                          )}
                        </For>
                      </tbody>
                    </table>
                  </div>
                </Panel>
                <DriftPanel version={p()} />
                <Show when={p().unvalued > 0}>
                  <Note>{p().unvalued} holding{p().unvalued > 1 ? "s have" : " has"} no value (no price yet) and {p().unvalued > 1 ? "are" : "is"} left out of the totals. Click {p().unvalued > 1 ? "them" : "it"} to add a price.</Note>
                </Show>
              </div>
              <div class={ui.stack}>
                <Panel title="Allocation by asset class" extra={<Badge plain>{f.money(p().total_value)}</Badge>}>
                  <AllocationChart slices={p().allocation} families={p().families} />
                </Panel>
              </div>
            </div>
          </Show>
        )}
      </Show>
    </div>
  );
}
