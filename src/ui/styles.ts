/** Small shared style classes (Panda extracts css() calls from this file). */
import { css } from "styled-system/css";

export const muted = css({ color: "fg.muted" });
export const small = css({ fontSize: "xs" });
export const mutedSmall = css({ color: "fg.muted", fontSize: "xs" });
export const mono = css({ fontFamily: "mono" });
export const spacer = css({ flex: "1" });
export const nums = css({ fontVariantNumeric: "tabular-nums" });
/** A wrapping row of controls. */
export const row = css({ display: "flex", alignItems: "center", gap: "1.5", flexWrap: "wrap" });
/** A vertical stack. */
export const col = css({ display: "flex", flexDirection: "column", gap: "2", minH: "0" });
/** A big number with its caption below. */
export const big = css({ fontSize: "xl", fontWeight: "bold", fontVariantNumeric: "tabular-nums" });
/** Gains in green, losses in red: put data-tone="gain" | "loss" on the element. */
export const toned = css({ "&[data-tone=gain]": { color: "gain" }, "&[data-tone=loss]": { color: "loss" } });

/** Text area matching the inputs. */
export const textarea = css({
  fontFamily: "mono", fontSize: "xs", color: "fg", bg: "bg.subtle", borderWidth: "1px", borderColor: "border", rounded: "md",
  p: "2", minH: "24", resize: "vertical", outline: "none", _focusVisible: { borderColor: "accent" },
});

/** A labelled form field: <label class={field}><span>Label</span><input/></label> */
export const field = css({
  display: "flex", flexDirection: "column", gap: "0.5", minW: "0",
  "& > span": { fontSize: "xs", color: "fg.muted" },
  "& > small": { fontSize: "2xs", color: "fg.muted" },
});

/**
 * Data tables: sortable headers (`th[data-sorted]`), right-aligned
 * numbers (`data-num`), clickable rows (`tr[data-click]`), picked row (`tr[data-picked]`).
 */
export const table = css({
  borderCollapse: "collapse", w: "full", fontSize: "xs",
  "& th": { textAlign: "left", color: "fg.muted", fontWeight: "medium", borderBottomWidth: "1px", px: "1.5", py: "1", position: "sticky", top: "0", bg: "bg.surface", whiteSpace: "nowrap", zIndex: "1" },
  "& th[data-sort]": { cursor: "pointer", userSelect: "none", _hover: { color: "fg" } },
  "& th[data-sorted]": { color: "fg" },
  "& td": { px: "1.5", py: "1", borderBottomWidth: "1px", whiteSpace: "nowrap", verticalAlign: "top" },
  "& td[data-wrap]": { whiteSpace: "normal" },
  "& [data-num]": { textAlign: "right", fontVariantNumeric: "tabular-nums", fontFamily: "mono" },
  "& td[data-num], & th[data-num]": { pl: "4" },
  "& [data-tone=gain]": { color: "gain" },
  "& [data-tone=loss]": { color: "loss" },
  "& td small": { display: "block", color: "fg.muted", fontSize: "2xs", fontFamily: "body" },
  "& tr[data-click]": { cursor: "pointer" },
  "& tbody tr:hover td": { bg: "bg.subtle" },
  "& tr[data-picked] td": { bg: "bg.subtle", boxShadow: "inset 0 -1px 0 {colors.accent}" },
  "& tr[data-dim] td": { color: "fg.muted" },
});
