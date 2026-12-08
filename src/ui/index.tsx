/**
 * The UI kit: Ark UI (headless, accessible) components styled with the Panda recipes from
 * panda.config.ts. Views use these instead of raw form elements, so every control looks
 * and behaves the same.
 */
import { Checkbox as ArkCheckbox } from "@ark-ui/solid/checkbox";
import { Collapsible as ArkCollapsible } from "@ark-ui/solid/collapsible";
import { Combobox as ArkCombobox, createListCollection as comboCollection } from "@ark-ui/solid/combobox";
import { NumberInput as ArkNumberInput } from "@ark-ui/solid/number-input";
import { RadioGroup as ArkRadioGroup } from "@ark-ui/solid/radio-group";
import { SegmentGroup as ArkSegmentGroup } from "@ark-ui/solid/segment-group";
import { Select as ArkSelect, createListCollection } from "@ark-ui/solid/select";
import { Slider as ArkSlider } from "@ark-ui/solid/slider";
import { Tabs as ArkTabs } from "@ark-ui/solid/tabs";
import { For, Show, createEffect, createMemo, createSignal, splitProps, type JSX, type ParentProps } from "solid-js";
import { Portal } from "solid-js/web";
import { css, cx } from "styled-system/css";
import {
  badge, button, checkbox, collapsible, combobox, input, numberInput, panel, radioGroup, segmentGroup, select, slider, tabs,
  type BadgeVariantProps, type ButtonVariantProps,
} from "styled-system/recipes";

/* ------------------------------------------------------------------ button */

type ButtonProps = JSX.ButtonHTMLAttributes<HTMLButtonElement> & ButtonVariantProps & {
  /** For `toggle` / `outline`: shown as picked (aria-pressed). */
  pressed?: boolean;
};
export function Button(props: ButtonProps) {
  const [v, rest] = splitProps(props, ["variant", "size", "pressed", "class"]);
  return <button type="button" {...rest} aria-pressed={v.pressed === undefined ? undefined : v.pressed} class={cx(button({ variant: v.variant, size: v.size }), v.class)} />;
}

/* ------------------------------------------------------------------ badge */

export function Badge(props: ParentProps<BadgeVariantProps & { class?: string; title?: string }>) {
  return <span class={cx(badge({ tone: props.tone, plain: props.plain }), props.class)} title={props.title}>{props.children}</span>;
}

/* ------------------------------------------------------------------ input */

type InputProps = Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "size"> & { size?: "sm" | "md" };
export function Input(props: InputProps) {
  const [v, rest] = splitProps(props, ["size", "class"]);
  return <input {...rest} class={cx(input({ size: v.size }), v.class)} />;
}

/* ------------------------------------------------------------------ panel */

/** A card: optional header (title + `extra` on the right), then the body. */
export function Panel(props: ParentProps<{ title?: JSX.Element; extra?: JSX.Element; class?: string; bodyClass?: string; bare?: boolean }>) {
  const p = panel();
  return (
    <div class={cx(p.root, props.class)}>
      <Show when={props.title !== undefined || props.extra !== undefined}>
        <div class={p.header}>
          <span class={p.title}>{props.title}</span>
          {props.extra}
        </div>
      </Show>
      <Show when={props.children !== undefined}>
        {props.bare ? props.children : <div class={cx(p.body, props.bodyClass)}>{props.children}</div>}
      </Show>
    </div>
  );
}

/** A section title inside a pane (bold, underlined), with something on the right. */
export function Section(props: ParentProps<{ extra?: JSX.Element }>) {
  return (
    <div class={css({ display: "flex", justifyContent: "space-between", alignItems: "baseline", gap: "2", mt: "1.5", pb: "0.5", borderBottomWidth: "1px" })}>
      <span class={css({ fontWeight: "semibold" })}>{props.children}</span>
      {props.extra}
    </div>
  );
}

/** A warning or error line. */
export function Note(props: ParentProps<{ tone?: "warn" | "danger"; class?: string }>) {
  return (
    <div class={cx(css({ rounded: "sm", px: "2", py: "1", fontSize: "xs", bg: props.tone === "danger" ? "danger.subtle" : "warn.subtle", color: "fg" }), props.class)}>
      {props.children}
    </div>
  );
}

/* ------------------------------------------------------------------ tabs */

export function Tabs<T extends string>(props: { value: T; onChange: (v: T) => void; items: readonly (readonly [T, string])[]; class?: string }) {
  const t = tabs();
  return (
    <ArkTabs.Root class={cx(t.root, props.class)} value={props.value} onValueChange={(d) => props.onChange(d.value as T)} activationMode="manual">
      <ArkTabs.List class={t.list}>
        <For each={props.items}>{([id, label]) => <ArkTabs.Trigger class={t.trigger} value={id}>{label}</ArkTabs.Trigger>}</For>
      </ArkTabs.List>
    </ArkTabs.Root>
  );
}

/* ------------------------------------------------------------------ checkbox */

export function Checkbox(props: ParentProps<{ checked: boolean; onChange: (v: boolean) => void; disabled?: boolean; title?: string; class?: string }>) {
  const c = checkbox();
  return (
    <ArkCheckbox.Root class={cx(c.root, props.class)} checked={props.checked} disabled={props.disabled} title={props.title} onCheckedChange={(d) => props.onChange(d.checked === true)}>
      <ArkCheckbox.Control class={c.control}>
        <ArkCheckbox.Indicator>✓</ArkCheckbox.Indicator>
      </ArkCheckbox.Control>
      <Show when={props.children}><ArkCheckbox.Label class={c.label}>{props.children}</ArkCheckbox.Label></Show>
      <ArkCheckbox.HiddenInput />
    </ArkCheckbox.Root>
  );
}

/* ------------------------------------------------------------------ radio group */

export type Choice<T extends string> = { value: T; label: JSX.Element; title?: string };

export function RadioGroup<T extends string>(props: { value: T; onChange: (v: T) => void; items: Choice<T>[]; label?: string; disabled?: boolean; class?: string }) {
  const r = radioGroup();
  return (
    <ArkRadioGroup.Root class={cx(r.root, props.class)} value={props.value} disabled={props.disabled} onValueChange={(d) => d.value && props.onChange(d.value as T)}>
      <Show when={props.label}><ArkRadioGroup.Label class={r.label}>{props.label}</ArkRadioGroup.Label></Show>
      <For each={props.items}>
        {(it) => (
          <ArkRadioGroup.Item class={r.item} value={it.value} title={it.title}>
            <ArkRadioGroup.ItemControl class={r.itemControl} />
            <ArkRadioGroup.ItemText class={r.itemText}>{it.label}</ArkRadioGroup.ItemText>
            <ArkRadioGroup.ItemHiddenInput />
          </ArkRadioGroup.Item>
        )}
      </For>
    </ArkRadioGroup.Root>
  );
}

/* ------------------------------------------------------------------ segment group */

export function Segment<T extends string>(props: { value: T; onChange: (v: T) => void; items: Choice<T>[]; class?: string }) {
  const s = segmentGroup();
  return (
    <ArkSegmentGroup.Root class={cx(s.root, props.class)} value={props.value} onValueChange={(d) => d.value && props.onChange(d.value as T)}>
      <ArkSegmentGroup.Indicator class={s.indicator} />
      <For each={props.items}>
        {(it) => (
          <ArkSegmentGroup.Item class={s.item} value={it.value} title={it.title}>
            <ArkSegmentGroup.ItemText>{it.label}</ArkSegmentGroup.ItemText>
            <ArkSegmentGroup.ItemControl />
            <ArkSegmentGroup.ItemHiddenInput />
          </ArkSegmentGroup.Item>
        )}
      </For>
    </ArkSegmentGroup.Root>
  );
}

/* ------------------------------------------------------------------ slider */

/**
 * One-thumb slider. `live` calls onChange while dragging; otherwise once on release
 * (for values saved to disk).
 */
export function Slider(props: {
  value: number; onChange: (v: number) => void; min: number; max: number; step?: number;
  label?: JSX.Element; format?: (v: number) => string; live?: boolean; title?: string; class?: string; id?: string;
}) {
  const s = slider();
  const [v, setV] = createSignal(props.value);
  createEffect(() => setV(props.value));
  return (
    <ArkSlider.Root
      class={cx(s.root, props.class)} id={props.id} title={props.title}
      min={props.min} max={props.max} step={props.step ?? 1} value={[v()]}
      onValueChange={(d) => { setV(d.value[0]); if (props.live) props.onChange(d.value[0]); }}
      onValueChangeEnd={(d) => { if (!props.live) props.onChange(d.value[0]); }}
    >
      <Show when={props.label}><ArkSlider.Label>{props.label}</ArkSlider.Label></Show>
      <ArkSlider.Control class={s.control}>
        <ArkSlider.Track class={s.track}><ArkSlider.Range class={s.range} /></ArkSlider.Track>
        <ArkSlider.Thumb index={0} class={s.thumb}><ArkSlider.HiddenInput /></ArkSlider.Thumb>
      </ArkSlider.Control>
      <Show when={props.format}><span class={s.valueText}>{props.format!(v())}</span></Show>
    </ArkSlider.Root>
  );
}

/* ------------------------------------------------------------------ number input */

/** A number field; empty gives null when `optional`, else the minimum. */
export function NumberField(props: {
  value: number | null; onChange: (v: number | null) => void; min?: number; max?: number; step?: number;
  optional?: boolean; placeholder?: string; width?: string; size?: "sm" | "md"; disabled?: boolean; title?: string; class?: string;
  /** Change on every keystroke (default) or when the field is left. */
  onBlurOnly?: boolean; label?: JSX.Element; onClick?: (e: MouseEvent) => void;
}) {
  const n = numberInput({ size: props.size });
  const emit = (raw: string, num: number) => {
    if (raw.trim() === "" || !Number.isFinite(num)) return props.onChange(props.optional ? null : props.min ?? 0);
    props.onChange(num);
  };
  return (
    <ArkNumberInput.Root
      class={cx(n.root, props.class)} title={props.title} disabled={props.disabled}
      min={props.min} max={props.max} step={props.step ?? 1} value={props.value == null ? "" : String(props.value)}
      allowMouseWheel={false} clampValueOnBlur formatOptions={{ useGrouping: false, maximumFractionDigits: 2 }}
      onValueChange={(d) => { if (!props.onBlurOnly) emit(d.value, d.valueAsNumber); }}
      onFocusChange={(d) => { if (!d.focused && props.onBlurOnly) emit(d.value, d.valueAsNumber); }}
      onClick={props.onClick}
    >
      <Show when={props.label}><ArkNumberInput.Label>{props.label}</ArkNumberInput.Label></Show>
      <ArkNumberInput.Control class={n.control}>
        <ArkNumberInput.Input class={n.input} placeholder={props.placeholder} style={props.width ? { "--w": props.width } : undefined} />
      </ArkNumberInput.Control>
    </ArkNumberInput.Root>
  );
}

/* ------------------------------------------------------------------ select */

export type Option = { value: string; label: string; disabled?: boolean };

export function Select(props: {
  value: string; onChange: (v: string) => void; items: Option[]; placeholder?: string;
  disabled?: boolean; title?: string; class?: string; size?: "sm" | "md";
}) {
  const s = select({ size: props.size });
  const collection = createMemo(() => createListCollection({ items: props.items, itemToValue: (i) => i.value, itemToString: (i) => i.label, isItemDisabled: (i) => !!i.disabled }));
  return (
    <ArkSelect.Root
      class={cx(s.root, props.class)} collection={collection()} disabled={props.disabled}
      value={props.value === "" && !props.items.some((i) => i.value === "") ? [] : [props.value]}
      onValueChange={(d) => props.onChange(d.value[0] ?? "")}
      positioning={{ sameWidth: false, gutter: 4 }}
    >
      <ArkSelect.Control class={s.control}>
        <ArkSelect.Trigger class={s.trigger} title={props.title}>
          <ArkSelect.ValueText class={s.valueText} placeholder={props.placeholder} />
          <ArkSelect.Indicator class={s.indicator}>▾</ArkSelect.Indicator>
        </ArkSelect.Trigger>
      </ArkSelect.Control>
      <Portal>
        <ArkSelect.Positioner class={s.positioner}>
          <ArkSelect.Content class={s.content}>
            <For each={props.items}>
              {(it) => (
                <ArkSelect.Item class={s.item} item={it}>
                  <ArkSelect.ItemText class={s.itemText}>{it.label}</ArkSelect.ItemText>
                  <ArkSelect.ItemIndicator class={s.itemIndicator}>✓</ArkSelect.ItemIndicator>
                </ArkSelect.Item>
              )}
            </For>
          </ArkSelect.Content>
        </ArkSelect.Positioner>
      </Portal>
      <ArkSelect.HiddenSelect />
    </ArkSelect.Root>
  );
}

/* ------------------------------------------------------------------ filter combobox */

/** A text field that searches `items` (any part of the name, any case) with the matches in a
 *  dropdown; picking one calls `onPick` and clears the field (for adding filter chips). */
export function FilterCombo(props: { items: string[]; onPick: (v: string) => void; placeholder?: string; title?: string; class?: string; size?: "sm" | "md" }) {
  const s = combobox({ size: props.size });
  const [query, setQuery] = createSignal("");
  const matches = createMemo(() => {
    const q = query().trim().toLowerCase();
    return q ? props.items.filter((i) => i.toLowerCase().includes(q)) : props.items;
  });
  const collection = createMemo(() => comboCollection({ items: matches() }));
  return (
    <ArkCombobox.Root
      class={cx(s.root, props.class)}
      collection={collection()}
      value={[]}
      inputValue={query()}
      onInputValueChange={(d) => setQuery(d.inputValue)}
      onValueChange={(d) => { const v = d.value[0]; if (v) { props.onPick(v); setQuery(""); } }}
      openOnClick
      selectionBehavior="clear"
      positioning={{ sameWidth: false, gutter: 4 }}
    >
      <ArkCombobox.Control class={s.control} title={props.title}>
        <ArkCombobox.Input class={s.input} placeholder={props.placeholder} />
        <ArkCombobox.Trigger class={s.trigger}>▾</ArkCombobox.Trigger>
      </ArkCombobox.Control>
      <Portal>
        <ArkCombobox.Positioner class={s.positioner}>
          <ArkCombobox.Content class={s.content}>
            <Show when={matches().length} fallback={<div class={css({ px: "2", py: "1", color: "fg.muted", fontSize: "xs" })}>No match</div>}>
              <For each={matches()}>
                {(it) => (
                  <ArkCombobox.Item class={s.item} item={it}>
                    <ArkCombobox.ItemText class={s.itemText}>{it}</ArkCombobox.ItemText>
                  </ArkCombobox.Item>
                )}
              </For>
            </Show>
          </ArkCombobox.Content>
        </ArkCombobox.Positioner>
      </Portal>
    </ArkCombobox.Root>
  );
}

/** A filter chip: click it to turn it on or off (off: grey, not applied), × to remove it. */
export function FilterChip(props: { label: JSX.Element; on: boolean; onToggle: () => void; onRemove: () => void; title?: string }) {
  return (
    <span
      role="button"
      aria-pressed={props.on}
      data-on={props.on || undefined}
      title={props.title ?? (props.on ? "On: click to turn off" : "Off: click to turn on")}
      onClick={() => props.onToggle()}
      class={css({
        display: "inline-flex", alignItems: "center", gap: "1", h: "6", pl: "2", pr: "0.5", rounded: "full", borderWidth: "1px", fontSize: "xs",
        cursor: "pointer", userSelect: "none", whiteSpace: "nowrap",
        bg: "bg.subtle", borderColor: "border", color: "fg.muted", textDecoration: "line-through",
        "&[data-on]": { bg: "accent", borderColor: "accent", color: "accent.fg", textDecoration: "none" },
      })}
    >
      {props.label}
      <button
        type="button"
        title="Remove"
        onClick={(e) => { e.stopPropagation(); props.onRemove(); }}
        class={css({ display: "inline-flex", alignItems: "center", justifyContent: "center", w: "4.5", h: "4.5", rounded: "full", border: "none", bg: "transparent", color: "inherit", cursor: "pointer", fontSize: "sm", lineHeight: "1", _hover: { bg: "rgba(0,0,0,0.2)" } })}
      >
        ×
      </button>
    </span>
  );
}

/* ------------------------------------------------------------------ collapsible */

export function Collapsible(props: ParentProps<{ label: JSX.Element; defaultOpen?: boolean; class?: string }>) {
  const c = collapsible();
  return (
    <ArkCollapsible.Root class={cx(c.root, props.class)} defaultOpen={props.defaultOpen}>
      <ArkCollapsible.Trigger class={c.trigger}>
        <ArkCollapsible.Indicator class={c.indicator}>▸</ArkCollapsible.Indicator>
        {props.label}
      </ArkCollapsible.Trigger>
      <ArkCollapsible.Content class={c.content}>{props.children}</ArkCollapsible.Content>
    </ArkCollapsible.Root>
  );
}
