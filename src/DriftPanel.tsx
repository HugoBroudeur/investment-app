import { For, Show, createResource } from "solid-js";
import { css } from "styled-system/css";
import { api, type Drift } from "./api";
import { Swatch } from "./family";
import * as f from "./format";
import { Badge, Note, Panel } from "./ui";
import { mutedSmall } from "./ui/styles";

const ui = {
  table: css({
    alignSelf: "flex-start", minW: "min(100%, 40rem)", borderCollapse: "collapse", fontSize: "sm",
    "& th": { color: "fg.muted", fontSize: "xs", fontWeight: "normal", textAlign: "left", pb: "1" },
    "& td, & th": { py: "0.5", pr: "2" },
    "& [data-num]": { textAlign: "right", fontVariantNumeric: "tabular-nums", whiteSpace: "nowrap" },
    "& tr[data-out] td": { fontWeight: "semibold" },
  }),
  // drift as a bar from the centre line: right = over target, left = under; the band is shaded
  bar: css({ position: "relative", h: "2.5", w: "24", bg: "bg.subtle", rounded: "sm", "& > [data-band]": { position: "absolute", top: "0", bottom: "0", bg: "border", opacity: "0.6" }, "& > [data-mid]": { position: "absolute", left: "50%", top: "-1px", bottom: "-1px", w: "1px", bg: "fg.muted" }, "& > [data-v]": { position: "absolute", top: "1px", bottom: "1px", rounded: "1px", bg: "fg.muted" }, "& > [data-v][data-out]": { bg: "warn" } }),
};

/** How far the portfolio is from the strategy I follow (Strategies tab), and the trades back. */
export default function DriftPanel(props: { version: unknown }) {
  const [d] = createResource(() => props.version, () => api.getDrift().catch(() => null));
  // ±20 points across the bar
  const SCALE = 20;
  const pos = (x: number) => 50 + (Math.max(-SCALE, Math.min(SCALE, x)) / SCALE) * 50;
  return (
    <Show when={d()}>
      {(d: () => Drift) => (
        <Panel
          title={`Drift from ${d().strategy_name}`}
          extra={d().needs_rebalancing
            ? <Badge plain tone="warnOutline" title={`At least one asset class is more than ${d().band_pct} points from its target`}>rebalance</Badge>
            : <Badge plain tone="okOutline">within ±{d().band_pct} pts</Badge>}
        >
          <table class={ui.table}>
            <thead><tr><th>Asset class</th><th data-num>Target</th><th data-num>Now</th><th>Drift</th><th data-num title="To be back on target: buy (+) or sell (−)">Trade</th></tr></thead>
            <tbody>
              <For each={d().rows}>
                {(r) => {
                  const x = () => Number(r.drift_pct);
                  return (
                    <tr data-out={r.outside_band || undefined}>
                      <td><Swatch family={r.family} />{r.label}</td>
                      <td data-num>{f.pct(r.target_pct)}</td>
                      <td data-num>{f.pct(r.actual_pct)}</td>
                      <td title={`${x() > 0 ? "+" : ""}${x().toFixed(1)} points${r.outside_band ? ", outside the band" : ""}`}>
                        <div class={ui.bar} role="img" aria-label={`${x().toFixed(1)} points`}>
                          <div data-band style={{ left: `${pos(-Number(d().band_pct))}%`, right: `${100 - pos(Number(d().band_pct))}%` }} />
                          <div data-v data-out={r.outside_band || undefined} style={{ left: `${Math.min(50, pos(x()))}%`, right: `${100 - Math.max(50, pos(x()))}%` }} />
                          <div data-mid />
                        </div>
                      </td>
                      <td data-num>{Math.abs(Number(r.trade)) < 1 ? "—" : `${Number(r.trade) > 0 ? "buy" : "sell"} ${f.money(String(Math.abs(Number(r.trade))))}`}</td>
                    </tr>
                  );
                }}
              </For>
            </tbody>
          </table>
          <span class={mutedSmall}>Shaded: the ±{d().band_pct}-point band. Change the strategy you follow on the Strategies tab.</span>
          <Show when={Number(d().unclassified_pct) > 0}>
            <Note>{f.pct(d().unclassified_pct)} of the portfolio has no asset class, so it can't be matched to a target: give those holdings a class.</Note>
          </Show>
        </Panel>
      )}
    </Show>
  );
}
