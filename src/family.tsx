import { css } from "styled-system/css";

/**
 * Asset family colours (theme tokens `family.*` in panda.config.ts). Colour is never the only
 * cue: a swatch always sits next to its label.
 */
export const familyColor = (family: string) => `var(--colors-family-${family.replace(/_/g, "-")})`;

const swatch = css({ display: "inline-block", w: "2.5", h: "2.5", rounded: "2px", flexShrink: 0, mr: "1.5", verticalAlign: "baseline" });

export function Swatch(props: { family: string; title?: string }) {
  return <span class={swatch} style={{ background: familyColor(props.family) }} title={props.title} aria-hidden="true" />;
}
