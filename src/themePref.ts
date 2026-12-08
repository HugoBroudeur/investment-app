import { createEffect, createRoot, createSignal } from "solid-js";
import { THEMES, type ThemeId } from "./themes";

/** The accent theme (per machine, in localStorage), applied as data-panda-theme on <html>. */
const KEY = "ui.theme";
const read = (): ThemeId => {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return THEMES.some((t) => t.id === v) ? v : "classic";
  } catch {
    return "classic";
  }
};

export const themePref = createRoot(() => {
  const [theme, setTheme] = createSignal<ThemeId>(read());
  createEffect(() => {
    const t = theme();
    if (t === "classic") delete document.documentElement.dataset.pandaTheme;
    else document.documentElement.dataset.pandaTheme = t;
    try {
      localStorage.setItem(KEY, JSON.stringify(t));
    } catch {
      /* storage unavailable */
    }
  });
  return { theme, setTheme };
});
