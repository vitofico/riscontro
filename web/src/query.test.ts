import { coverageSelection } from "./data";
import { expect, it, vi } from "vitest";
import { canSkip, empty, restore, search } from "./profile";
import type { Story } from "./data";

const report = {
  id: "a",
  outlet: "Daily",
  url: "https://it.example.org/story",
  social: false,
  origin: "ANSA",
  lang: "it",
  title: "L’affitto",
  text: "cease-fire",
  date: "2026-01-01",
};
const story: Story = {
  id: "one",
  country: "ES",
  topic: "Energy",
  version: 1,
  date: report.date,
  title: "Alquiler a Roma",
  summary: "Fuerte oﬃce Banco  de España",
  claims: [],
  sources: [
    report,
    { ...report, social: true, text: "socialonly", origin: "Other" },
  ],
  timeline: [],
};
const find = (q: string) => search([story], "all", q, empty, new Set());
it.each([
  "affitti Roma",
  "Roma alquiler",
  "Rome OR Roma",
  "Roma O Fuerte",
  "Roma -calcio",
  "Banco de",
  "“Banco de España”",
  "ＯＦＦＩＣＥ",
  "l'affitto",
  "cease fire",
  "cease–fire",
  "host:example.org",
  "origin:ansa",
  "Spagna",
  "energia",
  "Energie",
  "Espagne",
  "Spanien",
  "Mieten ODER Politik",
  "Politique OU loyers",
])("matches %s", (q) => expect(find(q)).toEqual([story]));
it.each([
  '"Roma fuerte"',
  '"de Banco"',
  '"cease fire"',
  "Roma -alquiler",
  "Roma −alquiler",
  "socialonly",
  "UE",
  "host:ample.org",
  "origin:other",
  "Roma calcio",
])("excludes %s", (q) => expect(find(q)).toEqual([]));
it("preserves valid guest sections independently and drops unexpected fields", () => {
  vi.stubGlobal("localStorage", {
    getItem: () =>
      JSON.stringify({
        saved: 7,
        following: ["one"],
        watch: null,
        signals: { bad: false, ok: { at: 10, score: 1 } },
        corrections: { one: "duplicate", two: 3 },
        read: { bad: {} },
        token: "not-profile",
      }),
  });
  try {
    const restored = restore();
    expect(restored).toMatchObject({
      saved: [],
      following: ["one"],
      read: {},
      watch: [],
      signals: { ok: { at: 10, score: 1 } },
      corrections: { one: "duplicate" },
    });
    expect(restored).not.toHaveProperty("token");
  } finally {
    vi.unstubAllGlobals();
  }
});
it("never learns a skip for deferred or paused reading", () => {
  expect(canSkip(empty, story)).toBe(true);
  for (const change of [
    { paused: true },
    { saved: ["one"] },
    { following: ["one"] },
  ])
    expect(canSkip({ ...empty, ...change }, story)).toBe(false);
});

it("prioritizes different reporting origins without promoting wire copies or institutions", () => {
  const copy = { ...story, sources: [report, { ...report, outlet: "Other" }] };
  const agency = {
    ...story,
    sources: [
      report,
      { ...report, outlet: "Government", origin: "State", primary: true },
    ],
  };
  const multi = {
    ...story,
    sources: [report, { ...report, outlet: "Other", origin: "Other" }],
  };
  const rows = [copy, agency, multi];
  expect(coverageSelection(rows, "only")).toEqual({
    count: 1,
    stories: [multi],
  });
  expect(coverageSelection(rows, "first").stories).toEqual([
    multi,
    copy,
    agency,
  ]);
  expect(coverageSelection(rows, "all").stories).toBe(rows);
});
