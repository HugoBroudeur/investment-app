import { For, Show, createSignal, onMount } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type ColumnMapping, type ImportPreview, type ImportResult } from "./api";
import * as f from "./format";
import { Badge, Button, Checkbox, Note, Panel, Segment, Select } from "./ui";
import { field, mono, mutedSmall, row, spacer, table, textarea } from "./ui/styles";

const FIELDS: { key: Exclude<keyof ColumnMapping, "price_in_pence">; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "units", label: "Units" },
  { key: "price", label: "Price" },
  { key: "value", label: "Value" },
  { key: "book_cost", label: "Book cost" },
  { key: "isin", label: "ISIN" },
  { key: "sedol", label: "SEDOL" },
  { key: "ticker", label: "Ticker" },
  { key: "price_date", label: "Price date" },
];

const ui = {
  mapping: css({ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))", gap: "2" }),
  rows: css({ maxH: "80", overflow: "auto", borderWidth: "1px", rounded: "md" }),
};

/**
 * Import a statement / export of the ISA saved as CSV: pick or paste the file, check how its
 * columns were understood, preview what changes, then import.
 */
export default function ImportPanel(props: {
  onClose: () => void;
  onImported: () => void;
  /** An export found in the downloads folder: previewed straight away. */
  initial?: { text: string; fileName: string };
  /** The downloads watch, while it runs. */
  watch: { folder: string; until: number } | null;
  /** CSV files the watch looked at and refused. */
  ignored: { file_name: string; reason: string }[];
  onStopWatch: () => void;
  onOpenSite: () => void;
}) {
  const [text, setText] = createSignal(props.initial?.text ?? "");
  const [fileName, setFileName] = createSignal(props.initial?.fileName ?? "");
  const [mapping, setMapping] = createSignal<ColumnMapping | null>(null);
  const [preview, setPreview] = createSignal<ImportPreview | null>(null);
  const [removeMissing, setRemoveMissing] = createSignal(false);
  const [error, setError] = createSignal("");
  const [done, setDone] = createSignal<ImportResult | null>(null);

  const run = async (m: ColumnMapping | null) => {
    setError("");
    setDone(null);
    if (!text().trim()) return setPreview(null);
    try {
      const p = await api.importPreview({ text: text(), mapping: m, remove_missing: false });
      setPreview(p);
      setMapping(p.mapping);
    } catch (e) {
      setPreview(null);
      setError(errText(e));
    }
  };
  const load = async (file: File | undefined) => {
    if (!file) return;
    setFileName(file.name);
    setText(await file.text());
    setMapping(null);
    run(null);
  };
  const remap = (key: keyof ColumnMapping, v: string) => {
    const m = { ...mapping()!, [key]: key === "price_in_pence" ? (v === "auto" ? null : v === "pence") : v === "" ? null : Number(v) };
    setMapping(m);
    run(m);
  };
  const apply = async () => {
    try {
      const r = await api.importApply({ text: text(), mapping: mapping(), remove_missing: removeMissing() });
      setDone(r);
      setPreview(null);
      setText("");
      props.onImported();
    } catch (e) {
      setError(errText(e));
    }
  };

  onMount(() => { if (props.initial) run(null); });
  const until = () => props.watch ? new Date(props.watch.until).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" }) : "";

  const columns = () => [{ value: "", label: "— not in the file" }, ...(preview()?.headers ?? []).map((h, i) => ({ value: String(i), label: h || `column ${i + 1}` }))];
  const ok = () => (preview()?.rows ?? []).filter((r) => r.action !== "skip").length;

  return (
    <Panel title="Import a statement" extra={<Button variant="ghost" size="sm" onClick={props.onClose} title="Close">✕</Button>}>
      <Show when={!props.initial}>
        <ol class={css({ m: "0", pl: "5", fontSize: "xs", color: "fg.muted", "& li": { my: "0.5" } })}>
          <li>In your browser (<Button size="xs" variant="ghost" onClick={props.onOpenSite}>open Scottish Widows again</Button>): log in, open the account valuation and click its export.</li>
          <li>The export is picked up from your downloads folder by itself. Or pick a CSV below: any table of holdings with the names and the units or the value works too.</li>
          <li>Check the preview and import. Matching holdings are updated (the name, asset class, kind and notes you set are kept), new ones are added.</li>
        </ol>
      </Show>
      <Show when={props.watch}>
        {(w) => (
          <div class={row}>
            <Badge tone="info">watching</Badge>
            <span class={mutedSmall}>Waiting for the Scottish Widows export in <span class={mono}>{w().folder}</span> (until {until()}). Only new .csv files with the export's columns are taken.</span>
            <span class={spacer} />
            <Button size="sm" variant="ghost" onClick={props.onStopWatch}>Stop watching</Button>
          </div>
        )}
      </Show>
      <For each={props.ignored}>
        {(i) => <div class={mutedSmall}>Ignored <span class={mono}>{i.file_name}</span>: {i.reason}</div>}
      </For>
      <Show when={props.initial}>
        <Note>Found <strong>{props.initial!.fileName}</strong> in your downloads: a Scottish Widows valuation export. Check it and import.</Note>
      </Show>
      <div class={row}>
        <label class={css({ display: "inline-flex" })}>
          <input type="file" accept=".csv,.txt,text/csv" class={css({ fontSize: "xs" })} onChange={(e) => load(e.currentTarget.files?.[0])} />
        </label>
        <Show when={fileName()}><span class={mutedSmall}>{fileName()}</span></Show>
      </div>
      <details>
        <summary class={css({ cursor: "pointer", fontSize: "xs", color: "fg.muted" })}>…or paste the CSV text</summary>
        <textarea class={textarea} style={{ width: "100%", "margin-top": "6px" }} value={text()} placeholder={"Fund name,ISIN,Units,Price (p),Value (£),Book cost (£)\n…"}
          onInput={(e) => setText(e.currentTarget.value)} onBlur={() => { setMapping(null); run(null); }} />
      </details>

      <Show when={error()}><Note tone="danger">{error()}</Note></Show>
      <Show when={done()}>
        {(d) => <Note>Imported: {d().added} added, {d().updated} updated{d().removed ? `, ${d().removed} removed` : ""}{d().kept ? `, ${d().kept} not in the file kept` : ""}.</Note>}
      </Show>

      <Show when={preview()}>
        {(p) => (
          <>
            <div class={row}>
              <Show when={p().format}><Badge tone="accent">{p().format}</Badge></Show>
              <span class={mutedSmall}>Header found on line {p().header_line}. Check the columns:</span>
            </div>
            <div class={ui.mapping}>
              <For each={FIELDS}>
                {(fd) => (
                  <label class={field}>
                    <span>{fd.label}</span>
                    <Select size="sm" value={mapping()?.[fd.key] == null ? "" : String(mapping()![fd.key])} onChange={(v) => remap(fd.key, v)} items={columns()} />
                  </label>
                )}
              </For>
              <label class={field}>
                <span>Prices are in</span>
                <Segment value={mapping()?.price_in_pence == null ? "auto" : mapping()!.price_in_pence ? "pence" : "pounds"} onChange={(v) => remap("price_in_pence", v)}
                  items={[{ value: "auto", label: "auto" }, { value: "pounds", label: "£" }, { value: "pence", label: "p" }]} />
              </label>
            </div>
            <For each={p().warnings}>{(w) => <Note>{w}</Note>}</For>
            <div class={ui.rows}>
              <table class={table}>
                <thead>
                  <tr><th>Line</th><th>Holding</th><th>Asset class (guess)</th><th data-num>Units</th><th data-num>Price</th><th data-num>Value</th><th data-num>Book cost</th><th /></tr>
                </thead>
                <tbody>
                  <For each={p().rows}>
                    {(r) => (
                      <tr data-dim={r.action === "skip" || undefined}>
                        <td data-num>{r.line}</td>
                        <td data-wrap>{r.name}<Show when={r.isin}><small>{r.isin}</small></Show><Show when={r.error}><small class={css({ color: "danger!" })}>{r.error}</small></Show></td>
                        <td>{r.asset_class_label}</td>
                        <td data-num>{f.units(r.units)}</td>
                        <td data-num>{f.price(r.price, r.price_currency)}</td>
                        <td data-num>{f.money(r.value)}</td>
                        <td data-num>{f.money(r.book_cost)}</td>
                        <td><Badge tone={r.action === "new" ? "okOutline" : r.action === "update" ? "neutral" : "dangerOutline"}>{r.action}</Badge></td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
            </div>
            <Show when={p().missing.length}>
              <Checkbox checked={removeMissing()} onChange={setRemoveMissing}>
                Remove the {p().missing.length} holding{p().missing.length > 1 ? "s" : ""} not in this file ({p().missing.join(", ")})
              </Checkbox>
            </Show>
            <div class={row}>
              <span class={mutedSmall}>{p().added} new, {p().updated} updated{p().rows.length - ok() ? `, ${p().rows.length - ok()} skipped` : ""}</span>
              <span class={spacer} />
              <Button onClick={props.onClose}>Cancel</Button>
              <Button variant="solid" disabled={ok() === 0} onClick={apply}>Import {ok()} holding{ok() === 1 ? "" : "s"}</Button>
            </div>
          </>
        )}
      </Show>
    </Panel>
  );
}
