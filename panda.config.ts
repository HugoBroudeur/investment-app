import { defineConfig, defineRecipe, defineSlotRecipe } from "@pandacss/dev";
import {
  checkboxAnatomy,
  collapsibleAnatomy,
  comboboxAnatomy,
  numberInputAnatomy,
  radioGroupAnatomy,
  segmentGroupAnatomy,
  selectAnatomy,
  sliderAnatomy,
  tabsAnatomy,
} from "@ark-ui/solid/anatomy";
import { PALETTES } from "./src/themes";

/** One accent theme per palette: only the accent changes (data-panda-theme on <html>). */
const themes = Object.fromEntries([
  // the default look, also as a theme so a swatch can show it inside another theme
  ["classic", { semanticTokens: { colors: { accent: { DEFAULT: { value: { base: "#2f6fb3", _dark: "#5d9de0" } }, fg: { value: { base: "#ffffff", _dark: "#0b1420" } } } } } }],
  ...PALETTES.map((p) => [
    p,
    {
      semanticTokens: {
        colors: {
          accent: {
            DEFAULT: { value: { base: `{colors.${p}.600}`, _dark: `{colors.${p}.400}` } },
            fg: { value: { base: "#ffffff", _dark: `{colors.${p}.950}` } },
          },
        },
      },
    },
  ]),
]);

/* ------------------------------------------------------------------ recipes */

const control = {
  fontFamily: "inherit",
  fontSize: "inherit",
  color: "fg",
  bg: "bg.subtle",
  borderWidth: "1px",
  borderColor: "border",
  rounded: "md",
  outline: "none",
  transition: "border-color 0.12s, background 0.12s",
  _hover: { borderColor: "fg.muted" },
  _focusVisible: { borderColor: "accent", boxShadow: "0 0 0 1px {colors.accent}" },
  _disabled: { opacity: 0.5, cursor: "default", _hover: { borderColor: "border" } },
} as const;

const button = defineRecipe({
  className: "button",
  jsx: ["Button"],
  base: {
    ...control,
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    gap: "1.5",
    cursor: "pointer",
    whiteSpace: "nowrap",
    userSelect: "none",
  },
  variants: {
    variant: {
      /** default action */
      subtle: {},
      /** the one main action of a screen */
      solid: { bg: "accent", color: "accent.fg", borderColor: "transparent", fontWeight: "semibold", _hover: { borderColor: "transparent", filter: "brightness(1.08)" } },
      danger: { bg: "danger", color: "white", borderColor: "transparent", fontWeight: "semibold", _hover: { borderColor: "transparent", filter: "brightness(1.08)" } },
      /** icon or text button without a frame (×, ★, ⚙) */
      ghost: { bg: "transparent", borderColor: "transparent", color: "fg.muted", _hover: { borderColor: "transparent", color: "fg", bg: "bg.subtle" } },
      /** a toggle among several (filter chips, groups) */
      toggle: {
        bg: "bg.subtle",
        _pressed: { bg: "accent", color: "accent.fg", borderColor: "transparent", _hover: { borderColor: "transparent" } },
      },
      /** a choice outlined in the accent colour when picked */
      outline: { bg: "bg.surface", _pressed: { borderColor: "accent", color: "accent", boxShadow: "inset 0 0 0 1px {colors.accent}" } },
    },
    size: {
      xs: { h: "5", px: "1.5", fontSize: "xs" },
      sm: { h: "6", px: "2", fontSize: "xs" },
      md: { h: "7", px: "2.5" },
      tile: { flexDirection: "column", h: "auto", p: "1.5", gap: "1", fontSize: "xs", whiteSpace: "normal", textAlign: "center" },
    },
  },
  defaultVariants: { variant: "subtle", size: "md" },
});

const badge = defineRecipe({
  className: "badge",
  jsx: ["Badge"],
  base: {
    display: "inline-flex",
    alignItems: "center",
    gap: "1",
    rounded: "full",
    px: "2",
    fontSize: "2xs",
    fontWeight: "semibold",
    textTransform: "uppercase",
    letterSpacing: "wide",
    borderWidth: "1px",
    whiteSpace: "nowrap",
  },
  variants: {
    tone: {
      neutral: { bg: "bg.subtle", borderColor: "border", color: "fg" },
      ok: { bg: "ok", color: "ok.fg", borderColor: "transparent" },
      accent: { bg: "accent", color: "accent.fg", borderColor: "transparent" },
      danger: { bg: "danger", color: "white", borderColor: "transparent" },
      info: { bg: "info", color: "white", borderColor: "transparent" },
      /** coloured text and border on the surface */
      okOutline: { bg: "transparent", borderColor: "ok", color: "ok" },
      warnOutline: { bg: "transparent", borderColor: "warn", color: "warn" },
      dangerOutline: { bg: "transparent", borderColor: "danger", color: "danger" },
    },
    plain: { true: { textTransform: "none", letterSpacing: "normal", fontWeight: "normal", fontSize: "xs" } },
  },
  defaultVariants: { tone: "neutral" },
});

const input = defineRecipe({
  className: "input",
  jsx: ["Input"],
  base: { ...control, h: "7", px: "2", minW: "0", _placeholder: { color: "fg.muted" } },
  variants: { size: { sm: { h: "6", fontSize: "xs" }, md: {} } },
  defaultVariants: { size: "md" },
});

const panel = defineSlotRecipe({
  className: "panel",
  jsx: ["Panel"],
  slots: ["root", "header", "title", "body"],
  base: {
    root: { bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "lg", display: "flex", flexDirection: "column", minH: "0" },
    header: { display: "flex", alignItems: "center", gap: "2", px: "2.5", py: "1.5", borderBottomWidth: "1px", borderColor: "border", "&:last-child": { borderBottomWidth: "0" } },
    title: { flex: "1", minW: "0", fontWeight: "semibold" },
    body: { px: "2.5", py: "2", display: "flex", flexDirection: "column", gap: "2", minH: "0" },
  },
});

const tabs = defineSlotRecipe({
  className: "tabs",
  jsx: ["Tabs"],
  slots: tabsAnatomy.keys(),
  base: {
    root: { display: "flex", flexDirection: "column" },
    list: { display: "flex", gap: "0.5", borderBottomWidth: "1px", borderColor: "border", position: "relative", px: "3", pt: "1.5", bg: "bg.surface" },
    trigger: {
      fontFamily: "inherit", fontSize: "inherit", cursor: "pointer", bg: "transparent", color: "fg.muted",
      px: "4", py: "1.5", borderWidth: "1px", borderColor: "transparent", borderBottomWidth: "0", roundedTop: "md", mb: "-1px",
      _hover: { color: "fg" },
      _selected: { color: "fg", bg: "bg.canvas", borderColor: "border", fontWeight: "semibold" },
      _focusVisible: { outline: "2px solid {colors.accent}", outlineOffset: "-2px" },
    },
  },
});

const checkbox = defineSlotRecipe({
  className: "checkbox",
  jsx: ["Checkbox"],
  slots: checkboxAnatomy.keys(),
  base: {
    root: { display: "inline-flex", alignItems: "flex-start", gap: "1.5", cursor: "pointer", _disabled: { opacity: 0.5, cursor: "default" } },
    control: {
      flex: "none", w: "3.5", h: "3.5", mt: "0.5", rounded: "sm", borderWidth: "1px", borderColor: "fg.muted", bg: "bg.surface",
      display: "grid", placeItems: "center", color: "accent.fg", fontSize: "2xs", lineHeight: "1",
      _checked: { bg: "accent", borderColor: "accent" },
      _focusVisible: { boxShadow: "0 0 0 2px {colors.accent}" },
    },
    label: { color: "fg" },
  },
});

const radioGroup = defineSlotRecipe({
  className: "radio-group",
  jsx: ["RadioGroup"],
  slots: radioGroupAnatomy.keys(),
  base: {
    root: { display: "flex", flexDirection: "column", gap: "1" },
    label: { color: "fg.muted", fontSize: "xs" },
    item: { display: "flex", alignItems: "flex-start", gap: "1.5", cursor: "pointer", _disabled: { opacity: 0.5, cursor: "default" } },
    itemControl: {
      flex: "none", w: "3.5", h: "3.5", mt: "0.5", rounded: "full", borderWidth: "1px", borderColor: "fg.muted", bg: "bg.surface",
      _checked: { borderColor: "accent", borderWidth: "4px" },
      _focusVisible: { boxShadow: "0 0 0 2px {colors.accent}" },
    },
    itemText: { color: "fg" },
  },
});

const segmentGroup = defineSlotRecipe({
  className: "segment-group",
  jsx: ["SegmentGroup"],
  slots: segmentGroupAnatomy.keys(),
  base: {
    root: { display: "inline-flex", position: "relative", borderWidth: "1px", borderColor: "border", rounded: "md", overflow: "hidden", bg: "bg.surface", fontWeight: "normal" },
    item: {
      px: "2.5", py: "0.5", cursor: "pointer", color: "fg.muted", position: "relative", zIndex: "1", userSelect: "none",
      _hover: { color: "fg" },
      _checked: { color: "accent.fg", fontWeight: "semibold" },
    },
    indicator: { bg: "accent", w: "var(--width)", h: "var(--height)", top: "var(--top)", left: "var(--left)" },
  },
});

const slider = defineSlotRecipe({
  className: "slider",
  jsx: ["Slider"],
  slots: sliderAnatomy.keys(),
  base: {
    root: { display: "flex", alignItems: "center", gap: "2", color: "fg.muted", minW: "0" },
    control: { position: "relative", display: "flex", alignItems: "center", flex: "1", minW: "20", h: "4" },
    track: { flex: "1", h: "1", rounded: "full", bg: "bg.subtle", borderWidth: "1px", borderColor: "border" },
    range: { h: "full", bg: "accent", rounded: "full" },
    thumb: {
      w: "3.5", h: "3.5", rounded: "full", bg: "bg.surface", borderWidth: "2px", borderColor: "accent", cursor: "grab", outline: "none",
      _focusVisible: { boxShadow: "0 0 0 2px {colors.accent}" },
    },
    valueText: { color: "fg", fontVariantNumeric: "tabular-nums", minW: "10" },
  },
});

const numberInput = defineSlotRecipe({
  className: "number-input",
  jsx: ["NumberInput"],
  slots: numberInputAnatomy.keys(),
  base: {
    root: { display: "inline-flex", alignItems: "center", gap: "1.5" },
    control: { ...control, display: "inline-flex", alignItems: "stretch", h: "7", overflow: "hidden", _focusWithin: { borderColor: "accent" } },
    input: { w: "var(--w, 4.5rem)", bg: "transparent", border: "0", outline: "none", px: "2", color: "fg", fontVariantNumeric: "tabular-nums", font: "inherit", _placeholder: { color: "fg.muted" } },
    incrementTrigger: { display: "none" },
    decrementTrigger: { display: "none" },
  },
  variants: { size: { sm: { control: { h: "6", fontSize: "xs" } }, md: {} } },
  defaultVariants: { size: "md" },
});

const select = defineSlotRecipe({
  className: "select",
  jsx: ["Select"],
  slots: selectAnatomy.keys(),
  base: {
    root: { display: "inline-flex", flexDirection: "column", minW: "0" },
    control: { display: "flex", minW: "0" },
    trigger: {
      ...control, display: "inline-flex", alignItems: "center", gap: "2", h: "7", px: "2.5", cursor: "pointer", w: "full", minW: "0", textAlign: "left",
      _placeholderShown: { color: "fg.muted" },
    },
    valueText: { flex: "1", minW: "0", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
    indicator: { color: "fg.muted", fontSize: "2xs" },
    positioner: { zIndex: "dropdown" },
    content: {
      bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "md", boxShadow: "lg", p: "1", maxH: "72", overflow: "auto", outline: "none",
      minW: "var(--reference-width)",
      _open: { animation: "fadeIn 0.1s" },
    },
    item: {
      display: "flex", alignItems: "center", gap: "2", px: "2", py: "1", rounded: "sm", cursor: "pointer",
      _highlighted: { bg: "bg.subtle" },
      _selected: { fontWeight: "semibold" },
      _disabled: { opacity: 0.5 },
    },
    itemText: { flex: "1" },
    itemIndicator: { color: "accent" },
  },
  variants: { size: { sm: { trigger: { h: "6", fontSize: "xs" } }, md: {} } },
  defaultVariants: { size: "md" },
});

const combobox = defineSlotRecipe({
  className: "combobox",
  jsx: ["Combobox", "FilterCombo"],
  slots: comboboxAnatomy.keys(),
  base: {
    root: { display: "inline-flex", flexDirection: "column", minW: "0" },
    control: { ...control, display: "flex", alignItems: "center", h: "7", pl: "2.5", pr: "1", minW: "0", _focusWithin: { borderColor: "accent" } },
    input: { flex: "1", minW: "0", bg: "transparent", border: "none", outline: "none", color: "fg", fontFamily: "inherit", fontSize: "inherit", _placeholder: { color: "fg.muted" } },
    trigger: { color: "fg.muted", fontSize: "2xs", px: "1.5", cursor: "pointer", bg: "transparent", border: "none" },
    positioner: { zIndex: "dropdown" },
    content: {
      bg: "bg.surface", borderWidth: "1px", borderColor: "border", rounded: "md", boxShadow: "lg", p: "1", maxH: "72", overflow: "auto", outline: "none",
      minW: "var(--reference-width)",
      _open: { animation: "fadeIn 0.1s" },
    },
    item: {
      display: "flex", alignItems: "center", gap: "2", px: "2", py: "1", rounded: "sm", cursor: "pointer",
      _highlighted: { bg: "bg.subtle" },
      _disabled: { opacity: 0.5 },
    },
    itemText: { flex: "1" },
  },
  variants: { size: { sm: { control: { h: "6", fontSize: "xs" } }, md: {} } },
  defaultVariants: { size: "md" },
});

const collapsible = defineSlotRecipe({
  className: "collapsible",
  jsx: ["Collapsible"],
  slots: collapsibleAnatomy.keys(),
  base: {
    trigger: { display: "inline-flex", alignItems: "center", gap: "1", cursor: "pointer", color: "fg.muted", bg: "transparent", border: "0", p: "0", font: "inherit", _hover: { color: "fg" } },
    indicator: { transition: "transform 0.15s", _open: { transform: "rotate(90deg)" } },
    content: { pt: "1" },
  },
});

/* ------------------------------------------------------------------ config */

export default defineConfig({
  presets: ["@pandacss/preset-base", "@pandacss/preset-panda"],
  preflight: true,
  include: ["./src/**/*.{js,jsx,ts,tsx}"],
  exclude: [],
  outdir: "styled-system",
  jsxFramework: "solid",
  // Variants are passed as props through the src/ui wrappers: emit them all.
  staticCss: { recipes: "*", themes: ["classic", ...PALETTES] },
  themes,
  // The app follows the OS colour scheme.
  conditions: { extend: { dark: "@media (prefers-color-scheme: dark)" } },
  globalCss: {
    "html, body, #root": { h: "full", m: "0" },
    body: { bg: "bg.canvas", color: "fg", fontFamily: "body", fontSize: "13px", lineHeight: "1.4", overflow: "hidden", colorScheme: "light dark" },
    "*": { borderColor: "border" },
  },
  theme: {
    extend: {
      tokens: {
        fonts: {
          body: { value: 'system-ui, -apple-system, "Segoe UI", Inter, sans-serif' },
          mono: { value: 'ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", monospace' },
        },
        fontSizes: { "2xs": { value: "11px" }, xs: { value: "12px" }, sm: { value: "13px" }, md: { value: "15px" }, lg: { value: "18px" }, xl: { value: "20px" } },
      },
      keyframes: { fadeIn: { from: { opacity: 0 }, to: { opacity: 1 } } },
      semanticTokens: {
        colors: {
          bg: {
            canvas: { value: { base: "#f4f5f7", _dark: "#14161a" } },
            surface: { value: { base: "#ffffff", _dark: "#1b1e23" } },
            subtle: { value: { base: "#eceef2", _dark: "#23272e" } },
          },
          border: { value: { base: "#d8dbe2", _dark: "#2e333b" } },
          fg: {
            DEFAULT: { value: { base: "#1b1d22", _dark: "#e6e8ec" } },
            muted: { value: { base: "#6b7180", _dark: "#8a909c" } },
          },
          accent: {
            DEFAULT: { value: { base: "#2f6fb3", _dark: "#5d9de0" } },
            fg: { value: { base: "#ffffff", _dark: "#0b1420" } },
          },
          danger: {
            DEFAULT: { value: { base: "#c23b3b", _dark: "#e25c5c" } },
            subtle: { value: { base: "#fde8e8", _dark: "#3a1d1f" } },
          },
          warn: {
            DEFAULT: { value: { base: "#d97706", _dark: "#f0a640" } },
            subtle: { value: { base: "#fff4e0", _dark: "#3a2c14" } },
          },
          ok: {
            DEFAULT: { value: { base: "#3fd18a", _dark: "#4fe39b" } },
            fg: { value: "#06140c" },
            subtle: { value: { base: "#e3f7ec", _dark: "#14301f" } },
          },
          info: { value: "#4f8fd6" },
          /**
           * Asset families (equity, bonds…): the data-viz reference palette, ordered so that
           * neighbours stay apart for colour-blind readers (checked with the palette validator,
           * light and dark). Always shown next to a label.
           */
          family: {
            equity: { value: { base: "#257de0", _dark: "#338ced" } },
            bonds: { value: { base: "#f47230", _dark: "#e76624" } },
            cash: { value: { base: "#00b894", _dark: "#00a888" } },
            "real-assets": { value: { base: "#f2a600", _dark: "#d28e05" } },
            property: { value: { base: "#ee7fac", _dark: "#e24d8b" } },
            "multi-asset": { value: { base: "#6a4ce2", _dark: "#9887ef" } },
            unclassified: { value: { base: "#a3a8b3", _dark: "#5a606b" } },
          },
          /**
           * Chart series (strategies compared in a backtest): slots 1–5 of the same reference
           * palette, validated light and dark. Each strategy keeps its slot while it is shown;
           * "My portfolio" is drawn in the text colour.
           */
          series: {
            "1": { value: { base: "#257de0", _dark: "#338ced" } },
            "2": { value: { base: "#f47230", _dark: "#e76624" } },
            "3": { value: { base: "#00b894", _dark: "#00a888" } },
            "4": { value: { base: "#f2a600", _dark: "#d28e05" } },
            "5": { value: { base: "#ee7fac", _dark: "#e24d8b" } },
          },
          /** Gains and losses. */
          gain: { value: { base: "#1f9d5c", _dark: "#4fe39b" } },
          loss: { value: { base: "#c23b3b", _dark: "#e25c5c" } },
        },
      },
      recipes: { button, badge, input },
      slotRecipes: { panel, tabs, checkbox, radioGroup, segmentGroup, slider, numberInput, select, combobox, collapsible },
    },
  },
});
