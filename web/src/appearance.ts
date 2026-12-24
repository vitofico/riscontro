// Display preferences belong to the device, independently of the signed-in reader.
import palettes from "./palettes.json";

export const storageKey = "riscontro.appearance.1";
export const choices = {
  mode: ["system", "light", "dark", "oled"],
  day: ["edicola", "riviera", "aegean-light"],
  night: ["vespro", "fondale", "aegean-dark"],
  typeface: ["editorial", "sans"],
  scale: ["small", "normal", "large"],
  measure: ["narrow", "regular", "wide"],
  density: ["relaxed", "compact"],
} as const;

export type Appearance = {
  [K in keyof typeof choices]: (typeof choices)[K][number];
};
export const defaults: Appearance = {
  day: "edicola",
  night: "vespro",
  mode: "system",
  typeface: "editorial",
  scale: "normal",
  measure: "regular",
  density: "relaxed",
};

export function parseAppearance(raw: string | null): Appearance {
  let obj: unknown;
  try {
    obj = raw && JSON.parse(raw);
  } catch {
    return defaults;
  }
  if (!obj || typeof obj !== "object") return defaults;
  function read<K extends keyof Appearance>(key: K): Appearance[K] {
    const value = (obj as Record<string, unknown>)[key];
    return typeof value === "string" &&
      (choices[key] as readonly string[]).includes(value)
      ? (value as Appearance[K])
      : defaults[key];
  }
  return {
    day: read("day"),
    night: read("night"),
    mode: read("mode"),
    typeface: read("typeface"),
    scale: read("scale"),
    measure: read("measure"),
    density: read("density"),
  };
}

// Aegean is the shared palette. The other reading palettes are specific to Riscontro.
export function aegeanPair(theme: Appearance): Appearance {
  return {
    ...theme,
    mode: "system",
    day: "aegean-light",
    night: "aegean-dark",
  };
}

export function colors(theme: Appearance, prefersDark: boolean) {
  const scheme =
    theme.mode === "system"
      ? prefersDark
        ? "dark"
        : "light"
      : theme.mode === "oled"
        ? "dark"
        : theme.mode;
  const palette = scheme === "dark" ? theme.night : theme.day;
  const roles = palettes[palette];
  return {
    ...roles,
    palette,
    scheme,
    paper: theme.mode === "oled" ? "#000000" : roles.paper,
  };
}

export function applyAppearance(
  doc: Document,
  theme: Appearance,
  prefersDark: boolean,
) {
  const p = colors(theme, prefersDark);
  const root = doc.documentElement;
  Object.assign(root.dataset, theme, { theme: p.scheme, palette: p.palette });
  root.style.colorScheme = p.scheme;
  const tokens = {
    paper: p.paper,
    raised: p.raised,
    sunken: p.sunken,
    ink: p.ink,
    fade: p["ink-2"],
    rule: p.rule,
    "rule-strong": p["rule-strong"],
    field: p.field,
    green: p.accent,
    mint: p["accent-soft"],
    "on-accent": p["on-accent"],
    "secondary-accent": p["secondary-accent"],
    "on-accent-soft": p["on-accent-soft"],
    mark: p.mark,
    danger: p.danger,
    focus: p["accent-strong"],
    shadow: p.sh,
  };
  for (const [role, value] of Object.entries(tokens))
    root.style.setProperty("--" + role, value);
  doc
    .querySelector('meta[name="theme-color"]')
    ?.setAttribute("content", p.paper);
}
