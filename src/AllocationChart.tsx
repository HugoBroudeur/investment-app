import { For, Show } from "solid-js";
import { css } from "styled-system/css";
import type { Allocation, FamilySlice } from "./api";
import { Swatch, familyColor } from "./family";
import * as f from "./format";

/**
 * Share of the portfolio: first the split by asset family (one stacked strip, equity / bonds /
 * …, with a legend), then each asset class as a thin bar in its family's colour on a 0–100%
 * scale. Every bar is labelled, so colour groups the classes but never identifies them alone.
 * Hover anything for its numbers.
 */
const ui = {
  strip: css({ display: "flex", gap: "2px", h: "3", rounded: "sm", overflow: "hidden", mb: "2", "& > div": { h: "full", minW: "2px", cursor: "default" } }),
  legend: css({
    display: "flex", flexWrap: "wrap", columnGap: "3", rowGap: "1", fontSize: "xs", mb: "3", pb: "3", borderBottomWidth: "1px",
    "& > span": { display: "inline-flex", alignItems: "center", whiteSpace: "nowrap", cursor: "default" },
    "& b": { fontWeight: "semibold", fontVariantNumeric: "tabular-nums", ml: "1" },
  }),
  list: css({ display: "flex", flexDirection: "column", gap: "1", m: "0", p: "0", listStyle: "none" }),
  row: css({
    display: "grid", gridTemplateColumns: "minmax(0, 1fr) auto", columnGap: "2", rowGap: "0.5", px: "1", py: "1", rounded: "sm", cursor: "default",
    _hover: { bg: "bg.subtle" },
    "& > span:first-child": { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
    "& > span:nth-child(2)": { fontVariantNumeric: "tabular-nums", fontWeight: "semibold" },
  }),
  track: css({ gridColumn: "1 / -1", h: "2", bg: "bg.subtle", rounded: "sm", overflow: "hidden" }),
  bar: css({ h: "full", roundedRight: "4px", minW: "2px" }),
  sub: css({ gridColumn: "1 / -1", fontSize: "2xs", color: "fg.muted", fontVariantNumeric: "tabular-nums" }),
};

export default function AllocationChart(props: { slices: Allocation[]; families: FamilySlice[] }) {
  const tip = (label: string, value: string, pct: string, extra = "") => `${label}\n${f.money(value)} · ${f.pct(pct)} of the portfolio${extra}`;
  return (
    <Show when={props.slices.length} fallback={<p class={css({ color: "fg.muted", m: "0" })}>Nothing valued yet.</p>}>
      <div class={ui.strip} role="img" aria-label={props.families.map((s) => `${s.label} ${f.pct(s.weight_pct)}`).join(", ")}>
        <For each={props.families}>
          {(s) => <div style={{ width: `${Number(s.weight_pct)}%`, background: familyColor(s.family) }} title={tip(s.label, s.value, s.weight_pct)} />}
        </For>
      </div>
      <div class={ui.legend}>
        <For each={props.families}>
          {(s) => <span title={tip(s.label, s.value, s.weight_pct)}><Swatch family={s.family} />{s.label}<b>{f.pct(s.weight_pct)}</b></span>}
        </For>
      </div>
      <ul class={ui.list} aria-label="Allocation by asset class">
        <For each={props.slices}>
          {(s) => (
            <li class={ui.row} title={tip(s.label, s.value, s.weight_pct, `\n${s.holdings} holding${s.holdings > 1 ? "s" : ""}`)}>
              <span><Swatch family={s.family} />{s.label}</span>
              <span>{f.pct(s.weight_pct)}</span>
              <div class={ui.track}><div class={ui.bar} style={{ width: `${Number(s.weight_pct)}%`, background: familyColor(s.family) }} /></div>
              <span class={ui.sub}>{f.money(s.value)} · {s.holdings} holding{s.holdings > 1 ? "s" : ""}</span>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}
