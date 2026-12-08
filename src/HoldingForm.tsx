import { Show, createSignal } from "solid-js";
import { css } from "styled-system/css";
import { api, errText, type HoldingInput, type HoldingRow, type ReferenceData } from "./api";
import { Button, Input, Note, Panel, Select } from "./ui";
import { field, spacer, textarea } from "./ui/styles";

const ui = {
  grid: css({ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(190px, 1fr))", gap: "2.5" }),
  wide: css({ gridColumn: "span 2" }),
  price: css({ display: "flex", gap: "1", "& > input": { flex: "1" } }),
  actions: css({ display: "flex", gap: "2", alignItems: "center", mt: "1" }),
};

const empty = (): HoldingInput => ({
  id: null, name: "", isin: null, sedol: null, ticker: null, kind: "fund", asset_class: "unclassified",
  units: "", book_cost: null, price: null, price_currency: "GBP", price_date: null, notes: "",
});

const fromRow = (r: HoldingRow): HoldingInput => ({
  id: r.id, name: r.name, isin: r.isin, sedol: r.sedol, ticker: r.ticker, kind: r.kind, asset_class: r.asset_class,
  units: r.units, book_cost: r.book_cost, price: r.price, price_currency: r.price_currency ?? "GBP", price_date: r.price_date, notes: r.notes,
});

/** Add or edit one holding. */
export default function HoldingForm(props: { holding: HoldingRow | null; refs: ReferenceData; onClose: () => void; onSaved: () => void }) {
  const [h, setH] = createSignal<HoldingInput>(props.holding ? fromRow(props.holding) : empty());
  const [error, setError] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [confirmDelete, setConfirmDelete] = createSignal(false);
  const set = <K extends keyof HoldingInput>(k: K, v: HoldingInput[K]) => setH({ ...h(), [k]: v });
  const text = (k: "isin" | "sedol" | "ticker" | "book_cost" | "price" | "price_date") => (e: InputEvent & { currentTarget: HTMLInputElement }) =>
    set(k, e.currentTarget.value.trim() === "" ? null : e.currentTarget.value);
  const cash = () => h().kind === "cash";
  const opts = (o: { id: string; label: string }[]) => o.map((x) => ({ value: x.id, label: x.label }));

  const save = async (e: Event) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await api.saveHolding(cash() ? { ...h(), price: null, asset_class: "cash" } : h());
      props.onSaved();
    } catch (err) {
      setError(errText(err));
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    if (!confirmDelete()) return setConfirmDelete(true);
    try {
      await api.deleteHolding(h().id!);
      props.onSaved();
    } catch (err) {
      setError(errText(err));
    }
  };

  return (
    <Panel title={props.holding ? `Edit ${props.holding.name}` : "Add a holding"} extra={<Button variant="ghost" size="sm" onClick={props.onClose} title="Close">✕</Button>}>
      <form onSubmit={save} class={css({ display: "flex", flexDirection: "column", gap: "2.5" })}>
        <div class={ui.grid}>
          <label class={`${field} ${ui.wide}`}>
            <span>Name</span>
            <Input value={h().name} onInput={(e) => set("name", e.currentTarget.value)} placeholder="e.g. Scottish Widows UK Index Fund A Acc" required />
          </label>
          <label class={field}>
            <span>Kind</span>
            <Select value={h().kind} onChange={(v) => set("kind", v)} items={opts(props.refs.kinds)} />
          </label>
          <Show when={!cash()}>
            <label class={field}>
              <span>Asset class</span>
              <Select value={h().asset_class} onChange={(v) => set("asset_class", v)} items={opts(props.refs.asset_classes)} />
            </label>
          </Show>
          <label class={field}>
            <span>{cash() ? "Amount (£)" : "Units"}</span>
            <Input value={h().units} onInput={(e) => set("units", e.currentTarget.value)} inputmode="decimal" placeholder={cash() ? "1250.00" : "1000.1234"} required />
          </label>
          <Show when={!cash()}>
            <label class={field}>
              <span>Unit price</span>
              <div class={ui.price}>
                <Input value={h().price ?? ""} onInput={text("price")} inputmode="decimal" placeholder="250.5" />
                <Select value={h().price_currency} onChange={(v) => set("price_currency", v)} items={opts(props.refs.currencies)} class={css({ w: "32" })} />
              </div>
            </label>
            <label class={field}>
              <span>Price date</span>
              <Input type="date" value={h().price_date ?? ""} onInput={text("price_date")} />
              <small>empty = today</small>
            </label>
            <label class={field}>
              <span>Book cost (£, total)</span>
              <Input value={h().book_cost ?? ""} onInput={text("book_cost")} inputmode="decimal" placeholder="what the units cost" />
            </label>
            <label class={field}>
              <span>ISIN</span>
              <Input value={h().isin ?? ""} onInput={text("isin")} placeholder="GB00B3X7QG63" maxLength={12} />
            </label>
            <label class={field}>
              <span>SEDOL</span>
              <Input value={h().sedol ?? ""} onInput={text("sedol")} maxLength={7} />
            </label>
            <label class={field}>
              <span>Ticker</span>
              <Input value={h().ticker ?? ""} onInput={text("ticker")} placeholder="VWRL" />
            </label>
          </Show>
        </div>
        <label class={field}>
          <span>Notes</span>
          <textarea class={textarea} style={{ "min-height": "3rem" }} value={h().notes} onInput={(e) => set("notes", e.currentTarget.value)} />
        </label>
        <Show when={error()}><Note tone="danger">{error()}</Note></Show>
        <div class={ui.actions}>
          <Button type="submit" variant="solid" disabled={busy()}>{props.holding ? "Save" : "Add"}</Button>
          <Button onClick={props.onClose}>Cancel</Button>
          <span class={spacer} />
          <Show when={props.holding}>
            <Button variant={confirmDelete() ? "danger" : "ghost"} onClick={remove}>{confirmDelete() ? "Click again to delete" : "Delete"}</Button>
          </Show>
        </div>
      </form>
    </Panel>
  );
}
