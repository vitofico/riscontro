import { expect, it } from "vitest";
import {
  aegeanPair,
  choices,
  colors,
  defaults,
  edit,
  matchedStyle,
  resetColors,
  session,
  styles,
  styleNames,
  typography,
  parseAppearance,
} from "./appearance";

it("uses the system preference until a mode is explicitly selected", () => {
  expect(colors(defaults, false).scheme).toBe("light");
  expect(colors(defaults, true).scheme).toBe("dark");
  expect(colors({ ...defaults, mode: "dark" }, false).scheme).toBe("dark");
  expect(colors({ ...defaults, mode: "light" }, true).scheme).toBe("light");
  expect(colors({ ...defaults, mode: "oled" }, false)).toMatchObject({
    scheme: "dark",
    paper: "#000000",
  });
});

it("retains only known, device-specific settings and tolerates corrupt storage", () => {
  for (const raw of [null, "", "null", "false", "{", "[]"])
    expect(parseAppearance(raw)).toEqual(defaults);
  const preference = {
    ...defaults,
    mode: "dark",
    density: "compact",
    scale: "large",
  };
  expect(
    parseAppearance(
      JSON.stringify({ ...preference, day: "__proto__", token: "ignored" }),
    ),
  ).toEqual(preference);
  expect(
    parseAppearance(
      JSON.stringify({ night: "fondale", mode: "unknown", measure: "narrow" }),
    ),
  ).toEqual({ ...defaults, night: "fondale", measure: "narrow" });
});

it("switches both Aegean variants without resetting text size or spacing", () => {
  const selected = aegeanPair({
    ...defaults,
    scale: "large",
    density: "compact",
    mode: "dark",
  });
  expect(selected).toMatchObject({
    mode: "system",
    scale: "large",
    density: "compact",
  });
  expect(colors(selected, false)).toMatchObject({
    paper: "#FAF7EF",
    "secondary-accent": "#A43F33",
  });
  expect(colors(selected, true)).toMatchObject({
    paper: "#132D42",
    "secondary-accent": "#F2A38E",
  });
});

function luminance(hex: string) {
  const values = [1, 3, 5]
    .map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return values[0] * 0.2126 + values[1] * 0.7152 + values[2] * 0.0722;
}
function contrast(a: string, b: string) {
  const x = luminance(a),
    y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
it("keeps day and night choices independent on a system switch", () => {
  const preferred = parseAppearance('{"day":"riviera","night":"fondale"}');
  expect(colors(preferred, false).palette).toBe("riviera");
  expect(colors(preferred, true).palette).toBe("fondale");
  expect(colors({ ...preferred, mode: "oled" }, false).palette).toBe("fondale");
});
for (const day of choices.day)
  for (const night of choices.night) {
    it(`keeps ${day} and ${night} readable in each appearance mode`, () => {
      for (const mode of choices.mode) {
        const p = colors({ ...defaults, day, night, mode }, false);
        for (const paper of [p.paper, p.raised, p.sunken, p["accent-soft"]]) {
          for (const ink of [p.ink, p["ink-2"], p.accent, p.danger])
            expect(
              contrast(paper, ink),
              `${mode} ${ink} on ${paper}`,
            ).toBeGreaterThanOrEqual(4.5);
        }
        expect(contrast(p.accent, p["on-accent"])).toBeGreaterThanOrEqual(4.5);
      }
    });
  }

it("recognizes styles by all four reading settings and resets only one group", () => {
  const start = { ...aegeanPair(defaults), mode: "oled" } as const;
  for (const name of styleNames) {
    const changed = { ...start, ...styles[name] };
    expect(matchedStyle(changed)).toBe(name);
    expect(matchedStyle({ ...changed, measure: "wide" })).toBeUndefined();
    expect(resetColors(changed)).toEqual({ ...defaults, ...styles[name] });
    expect({ ...changed, ...typography(defaults) }).toEqual(start);
  }
});

it("keeps reversible, bounded edits for only the current appearance session", () => {
  const first = session(defaults);
  const second = edit(first, aegeanPair(defaults));
  const undone = edit(second, "undo");
  expect(edit(first, "undo")).toBe(first);
  expect(edit(second, "redo")).toBe(second);
  expect(undone.current).toEqual(defaults);
  expect(edit(undone, defaults)).toBe(undone);
  expect(edit(undone, "redo")).toEqual(second);
  const third = edit(undone, { ...defaults, ...styles.scan });
  expect(third.future).toEqual([]);
  expect(edit(edit(third, third.start), "undo").current).toEqual(third.current);
  expect(session(third.current).past).toEqual([]);
  let state = first;
  for (let i = 0; i < 80; i++) state = edit(state, i % 2 ? defaults : second.current);
  expect(state.past).toHaveLength(32);
  expect(state.start).toEqual(defaults);
});

it("keeps high contrast text, controls and icons distinct on both surfaces",()=>{
  for(const dark of [true,false]){
    const p=colors({...defaults,contrast:"high"},dark);
    for(const bg of [p.paper,p.raised,p.sunken,p["accent-soft"]])
      for(const fg of [p.ink,p.accent,p.field,p.mark,p.danger,p["ink-2"]])
        expect(contrast(bg,fg)).toBeGreaterThanOrEqual(7);
  }
  expect(parseAppearance('{"spacing":"spaced","targets":"generous","density":"compact","typeface":"device"}')).toMatchObject({
    spacing:"spaced", targets:"generous",density:"compact",typeface:"device"
  });
});
