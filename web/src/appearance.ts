// Display preferences belong to the device, independently of the signed-in reader.
import palettes from "./palettes.json";

export const storageKey = "riscontro.appearance.1";
export const choices = {
  mode: ["system", "light", "dark", "oled"],
  day: ["edicola", "riviera", "aegean-light"],
  night: ["vespro", "fondale", "aegean-dark"],
  typeface: ["editorial", "sans", "device"],
  contrast:["standard","high"],
  spacing:["standard","spaced"],
  targets:["standard","generous"],
  scale: ["small", "normal", "large"],
  measure: ["narrow", "regular", "wide"],
  density: ["relaxed", "compact"],
} as const;

export type Appearance = {
  [K in keyof typeof choices]: (typeof choices)[K][number];
};
export const defaults: Appearance = {
  day: "edicola",
  contrast:"standard", spacing:"standard", targets:"standard",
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
    contrast:read("contrast"), spacing:read("spacing"), targets:read("targets"),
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
  const dark=scheme==="dark";
  const bg=dark?"#000000":"#FFFFFF";
  const ink=dark?"#FFFFFF":"#000000";
  const accent=dark?"#68FFE2":"#002D65";
  const roles = theme.contrast==="high"?{
    ...palettes[palette],paper:bg,raised:bg,sunken:bg,ink,"ink-2":ink,accent,
    "secondary-accent":accent,"on-accent":bg,"accent-soft":dark?"#00332E":"#E4F0FF",
    "on-accent-soft":ink,"accent-strong":accent,rule:ink,"rule-strong":ink,field:ink,
    mark:accent,danger:dark?"#FFBDBD":"#650000"
  }:palettes[palette];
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
  for (const meta of doc.querySelectorAll('meta[name="theme-color"]'))
    meta.setAttribute("content", p.paper);
}

export function typography({ typeface, scale, measure, density }: Appearance) {
  return { typeface, scale, measure, density };
}

export const styles = {
  scan: { typeface: "sans", scale: "small", measure: "regular", density: "compact" },
  longRead: { typeface: "editorial", scale: "normal", measure: "regular", density: "relaxed" },
  largePrint: { typeface: "sans", scale: "large", measure: "narrow", density: "relaxed" },
} as const satisfies Record<string, ReturnType<typeof typography>>;

export const styleNames = Object.keys(styles) as (keyof typeof styles)[];

export function matchedStyle(theme: Appearance) {
  return styleNames.find(name => sameLook(theme, { ...theme, ...styles[name] }));
}

export function resetColors(theme: Appearance) {
  return { ...defaults, ...typography(theme),spacing:theme.spacing,targets:theme.targets };
}

export function sameLook(a: Appearance, b: Appearance) {
  return (Object.keys(choices) as (keyof Appearance)[]).every(k => a[k] === b[k]);
}

export function session(start: Appearance) {
  return { start, current: start, past: [] as Appearance[], future: [] as Appearance[] };
}

export function edit(state: ReturnType<typeof session>, value: Appearance | "undo" | "redo") {
  const { current, past, future } = state;
  if (value === "undo") {
    const previous = past.at(-1);
    return previous
      ? { ...state, current: previous, past: past.slice(0, -1), future: [current, ...future] }
      : state;
  }
  const next = value === "redo" ? future[0] : value;
  if (!next || sameLook(next, current)) return state;
  return {
    ...state,
    current: next,
    past: [...past.slice(-31), current],
    future: value === "redo" ? future.slice(1) : [],
  };
}
