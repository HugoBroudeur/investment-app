/**
 * Accent colour themes: "classic" is the app's own blue (the default tokens); the others
 * are Panda's colour palettes. Read by panda.config.ts (to generate each theme) and by the
 * Settings tab (to pick one). Plain data only: the config bundles this file.
 */
export const PALETTES = [
  "red", "orange", "amber", "yellow", "lime", "green", "emerald", "teal", "cyan", "sky", "blue", "indigo",
  "violet", "purple", "fuchsia", "pink", "rose",
  "slate", "gray", "zinc", "neutral", "stone", "mauve", "olive", "mist", "taupe",
] as const;

export type ThemeId = "classic" | (typeof PALETTES)[number];

export const THEMES: { id: ThemeId; label: string }[] = [
  { id: "classic", label: "Classic (blue)" },
  ...PALETTES.map((p) => ({ id: p, label: p[0].toUpperCase() + p.slice(1) })),
];
