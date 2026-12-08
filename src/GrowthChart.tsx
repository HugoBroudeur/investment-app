import { For, Show, createMemo, createSignal } from "solid-js";
import { css } from "styled-system/css";

export type GrowthLine = { id: string; name: string; color: string; values: number[]; strong?: boolean };

const W = 760, H = 300, L = 48, R = 150, T = 12, B = 26;

const ui = {
  wrap: css({ position: "relative", w: "full" }),
  svg: css({ w: "full", h: "auto", display: "block", overflow: "visible", "& text": { fill: "fg.muted", fontSize: "10px" } }),
  tip: css({
    position: "absolute", pointerEvents: "none", bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "md", px: "2", py: "1.5",
    fontSize: "xs", boxShadow: "md", minW: "44", zIndex: "1",
    "& > div": { display: "flex", alignItems: "center", gap: "1.5", justifyContent: "space-between" },
    "& [data-v]": { fontVariantNumeric: "tabular-nums", fontWeight: "semibold" },
  }),
  key: css({ display: "inline-block", w: "3", h: "0.5", rounded: "full", mr: "1", verticalAlign: "middle" }),
};

const fmtMoney = (v: number) => `£${Math.round(v).toLocaleString("en-GB")}`;
const monthLabel = (m: string) => new Date(`${m}-01T00:00:00`).toLocaleDateString("en-GB", { month: "short", year: "numeric" });

/** Growth of £10,000 over time, one line per strategy; hover for the values on a month. */
export default function GrowthChart(props: { months: string[]; lines: GrowthLine[]; start?: number }) {
  const start = () => props.start ?? 10_000;
  const [hover, setHover] = createSignal<number | null>(null);
  const n = () => props.months.length;
  const x = (i: number) => L + (i / Math.max(1, n() - 1)) * (W - L - R);
  const scale = createMemo(() => {
    const all = props.lines.flatMap((l) => l.values).map((v) => v * start());
    const lo = Math.min(...all, start()), hi = Math.max(...all, start());
    // round the axis to "nice" steps
    const raw = (hi - lo) / 4 || 1;
    const p = 10 ** Math.floor(Math.log10(raw));
    const step = [1, 2, 2.5, 5, 10].map((k) => k * p).find((s) => s >= raw) ?? raw;
    const min = Math.floor(lo / step) * step, max = Math.ceil(hi / step) * step;
    const ticks: number[] = [];
    for (let t = min; t <= max + step / 2; t += step) ticks.push(t);
    return { min, max, ticks };
  });
  const y = (v: number) => T + (1 - (v - scale().min) / (scale().max - scale().min || 1)) * (H - T - B);
  const path = (l: GrowthLine) => l.values.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v * start()).toFixed(1)}`).join("");
  const years = createMemo(() => {
    const every = Math.max(1, Math.ceil(n() / 12 / 8));
    return props.months.map((m, i) => [m, i] as const).filter(([m, i]) => m.endsWith("-01") && Number(m.slice(0, 4)) % every === 0 || i === 0);
  });
  // end labels, nudged apart so they don't overlap
  const ends = createMemo(() => {
    const items = props.lines.map((l) => ({ l, y: y(l.values[l.values.length - 1] * start()) })).sort((a, b) => a.y - b.y);
    for (let i = 1; i < items.length; i++) items[i].y = Math.max(items[i].y, items[i - 1].y + 13);
    return items;
  });
  const onMove = (e: MouseEvent) => {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const px = ((e.clientX - r.left) / r.width) * W;
    const i = Math.round(((px - L) / (W - L - R)) * (n() - 1));
    setHover(i >= 0 && i < n() ? i : null);
  };
  return (
    <div class={ui.wrap}>
      <svg viewBox={`0 0 ${W} ${H}`} class={ui.svg} onMouseMove={onMove} onMouseLeave={() => setHover(null)} role="img" aria-label="Growth of £10,000 per strategy">
        <For each={scale().ticks}>
          {(t) => (
            <>
              <line x1={L} x2={W - R} y1={y(t)} y2={y(t)} stroke="currentColor" stroke-opacity={t === start() ? 0.35 : 0.1} stroke-dasharray={t === start() ? "3 3" : undefined} />
              <text x={L - 6} y={y(t) + 4} text-anchor="end">{t >= 1000 ? `£${(t / 1000).toLocaleString("en-GB")}k` : `£${t}`}</text>
            </>
          )}
        </For>
        <For each={years()}>{([m, i]) => <text x={x(i)} y={H - 6} text-anchor="middle">{m.slice(0, 4)}</text>}</For>
        <For each={props.lines}>
          {(l) => <path d={path(l)} fill="none" stroke={l.color} stroke-width={l.strong ? 2.5 : 2} stroke-linejoin="round" stroke-linecap="round" />}
        </For>
        <For each={ends()}>
          {(e) => (
            <text x={W - R + 8} y={e.y + 4} style={{ fill: "var(--colors-fg)" }}>
              <tspan style={{ fill: e.l.color }}>■ </tspan>{e.l.name.length > 20 ? e.l.name.slice(0, 19) + "…" : e.l.name}
            </text>
          )}
        </For>
        <Show when={hover() != null}>
          <line x1={x(hover()!)} x2={x(hover()!)} y1={T} y2={H - B} stroke="currentColor" stroke-opacity="0.4" />
          <For each={props.lines}>{(l) => <circle cx={x(hover()!)} cy={y(l.values[hover()!] * start())} r="4" fill={l.color} stroke="var(--colors-bg-surface)" stroke-width="2" />}</For>
        </Show>
      </svg>
      <Show when={hover() != null}>
        <div class={ui.tip} style={{ left: `${(x(hover()!) / W) * 100}%`, top: "8px", transform: hover()! > n() / 2 ? "translateX(calc(-100% - 12px))" : "translateX(12px)" }}>
          <div><strong>{monthLabel(props.months[hover()!])}</strong></div>
          <For each={[...props.lines].sort((a, b) => b.values[hover()!] - a.values[hover()!])}>
            {(l) => <div><span><span class={ui.key} style={{ background: l.color }} />{l.name}</span><span data-v>{fmtMoney(l.values[hover()!] * start())}</span></div>}
          </For>
        </div>
      </Show>
    </div>
  );
}
