import { sensitive } from "./data";
import { compileQuery } from "./query";
import { expect, it } from "vitest";
import { timedBriefing, briefing, coverage, development, remaining } from "./briefing";
import { empty, record, search } from "./profile";
import { offlineEdition } from "./offline";
import { type Story, type Article } from "./data";

const report = (id: string, origin = id): Article => ({
  id,
  origin,
  outlet: "Diario " + id,
  title: "Headline " + id,
  url: "https://example.org/" + id,
  lang: "es",
  social: false,
  text: "Evidence " + id,
  date: "2026-03-01",
});
const fixture = (id: string, country: Story["country"]): Story => ({
  id,
  country,
  version: 1,
  title: "Event " + id,
  date: "2026-03-01",
  timeline: [],
  topic: "Politics",
  summary: "",
  claims: [],
  sources: [report(id)],
});
const lead = fixture("vote", "ES");

it("reserves daily space for both pins, international stories and discovery", () => {
  const events = [
    fixture("a", "EU"),
    fixture("b", "EU"),
    lead,
    fixture("c", "IT"),
    fixture("d", "WORLD"),
    fixture("e", "WORLD"),
    fixture("f", "IT"),
  ];
  const { stories, reasons } = briefing(events, {
    ...empty,
    chronological: true,
    pins: ["IT", "ES"],
  });
  expect(stories).toHaveLength(5);
  expect(stories.map((s) => s.country)).toEqual(
    expect.arrayContaining(["IT", "ES", "WORLD"]),
  );
  expect(stories.some((s) => reasons.get(s.id) === "discover")).toBe(true);
  expect(new Set(stories.map((s) => s.id)).size).toBe(5);
});

it("fits a follow-up beside both pins, international news and a discovery", () => {
  const followup = { ...fixture("new", "EU"), timeline: ["old"] };
  const edition = [
    fixture("start", "EU"),
    lead,
    fixture("it", "IT"),
    fixture("world", "WORLD"),
    fixture("new-topic", "EU"),
    followup,
  ];
  const selection = briefing(edition, {
    ...empty,
    pins: ["IT", "ES"],
    following: ["old"],
  });
  expect(selection.stories).toContain(followup);
  expect(selection.stories).toHaveLength(5);
  expect(selection.reasons.get(followup.id)).toBe("updates");
});

it("does not pad the briefing with more versions from the same thread", () => {
  const followup = { ...fixture("new", "ES"), timeline: ["vote"] };
  const edition = [
    { ...lead, timeline: ["new"] },
    fixture("it", "IT"),
    fixture("world", "WORLD"),
    fixture("new-topic", "EU"),
    followup,
  ];
  const selection = briefing(edition, { ...empty, pins: ["IT", "ES"] }).stories;
  expect(selection.filter((s) => s.country === "ES")).toHaveLength(1);
});

it("distinguishes fresh reports, corrections and later developments", () => {
  const profile = record({ ...empty, following: ["vote"] }, lead);
  const event = {
    ...lead,
    version: 2,
    sources: [...lead.sources, report("more")],
  };
  const next = {
    ...fixture("later", "ES"),
    timeline: ["vote"],
    date: "2026-03-03",
  };
  expect(development(profile, event)).toEqual({ label: "newSource", count: 1 });
  expect(development(profile, { ...lead, version: 2 }).label).toBe("changed");
  expect(development(profile, next).label).toBe("followUp");
  expect(search([event, next], "updates", "", profile, new Set())).toEqual([
    next,
    event,
  ]);
  expect(
    search([lead, next], "updates", "", record(profile, next), new Set()),
  ).toEqual([]);
});

it("separates shared origins and avoids inventing missing positions", () => {
  const result = coverage({
    ...lead,
    sources: [report("a", "agency"), report("b", "agency"), report("c")],
    claims: [{ kind: "disputed", text: "No consensus", sources: ["a", "c"] }],
  });
  expect(result.map((r) => r.shared)).toEqual([true, true, false]);
  expect(result.map((r) => r.kinds)).toEqual([["disputed"], [], ["disputed"]]);
});

it("caps preparation by the daily remainder and floors fractional quotas", () => {
  const budget = { limit: 11, automatic: 50, spent: 3, prepared: 2, reset: "" };
  expect(remaining(budget)).toEqual({ total: 8, manual: 1, preparation: 3 });
  expect(remaining({ ...budget, spent: 10 }).preparation).toBe(1);
  expect(remaining({ ...budget, limit: 0 })).toEqual({
    total: 0,
    manual: 1,
    preparation: 0,
  });
});

it("creates inert offline files and keeps only evidence cited by saved stories", () => {
  const unsafe = {
    ...report("a"),
    title: "<script>bad()</script>",
    text: "<img src=x>",
    url: "javascript:bad()",
  };
  const saved: Story = {
    ...lead,
    timeline: ["old"],
    sources: [unsafe],
    claims: [
      { kind: "overview", text: "Summary", sources: ["old"] },
      { kind: "answer", text: "private", sources: ["a"] },
      { kind: "agreement", text: "uncited", sources: ["missing"] },
    ],
  };
  const old = fixture("old", "IT");
  const file = offlineEdition(
    [saved],
    [old, saved, fixture("other", "WORLD")],
    "en",
    true,
    new Date(0),
  );
  expect(file).toContain("default-src 'none'");
  expect(file).toContain("&lt;script&gt;");
  expect(file).toContain("Summary");
  expect(file).toContain("Evidence old");
  expect(file).toContain('href="#s0-2"');
  expect(file).not.toMatch(
    /<script|<img|javascript:|private|uncited|Evidence other/,
  );
});

import { selectWindow, fit, distinctiveFigures } from "./desk";
it("limits briefings and keeps the seven-day window inclusive", () => {
  const now = Date.parse("2026-03-07T10:00:00Z");
  const stories = Array.from({ length: 62 }, (_, i) =>
    fixture(String(i), "IT"),
  );
  expect(fit(stories, 5).length).toBeLessThan(fit(stories, 10).length);
  expect(
    selectWindow([lead, { ...lead, date: "2026-02-28" }], empty, "week", now),
  ).toEqual([lead]);
});

it("uses the last read date and includes corrected events even if older", () => {
  const now = Date.parse("2026-03-05T10:00:00Z");
  const p = {
    ...empty,
    read: { vote: { at: now, version: 1, date: lead.date, ids: ["vote"] } },
  };
  const recent = { ...fixture("next", "ES"), date: "2026-03-05" };
  expect(selectWindow([lead, recent], p, "catchUp", now)).toEqual([recent]);
  expect(
    selectWindow([{ ...lead, version: 2 }], p, "catchUp", now),
  ).toHaveLength(1);
  expect(
    selectWindow([recent], { ...p, paused: true }, "catchUp", now),
  ).toEqual([]);
});

it("requires a reading baseline and independent origins for coverage gaps", () => {
  const history = Array.from({ length: 3 }, (_, i) => ({
    ...fixture(String(i), "IT"),
    sources: [report("regular")],
  }));
  const read = Object.fromEntries(
    history.map((s) => [
      s.id,
      { version: 1, date: s.date, at: 1, ids: ["regular"] },
    ]),
  );
  const outside = { ...lead, sources: [report("A"), report("B")] };
  const all = [...history, fixture("single", "IT"), outside];
  expect(selectWindow(all, empty, "blind")).toEqual([]);
  expect(selectWindow(all, { ...empty, read }, "blind")).toEqual([outside]);
  expect(selectWindow(all, { ...empty, read, paused: true }, "blind")).toEqual(
    [],
  );
});

it("attributes literal figures and excludes common ones", () => {
  const a = { ...report("A"), title: "Budget rises 10% in 2026" };
  const b = { ...report("B"), title: "2026 forecast" };
  expect(distinctiveFigures({ ...lead, sources: [a, b] })).toEqual([
    { source: a, values: ["10%"] },
  ]);
  expect(
    distinctiveFigures({ ...lead, sources: [a, { ...b, origin: a.origin }] }),
  ).toEqual([]);
});

it("skips oversized leads and selects the shortest overrun only when none fit", () => {
  const long = { ...lead, summary: "word ".repeat(1800) };
  const longer = { ...lead, summary: "word ".repeat(2000) };
  const other = fixture("short", "ES");
  expect(fit([long, other, lead], 5)).toEqual([other, lead]);
  expect(fit([longer, long], 5)).toEqual([long]);
  expect(fit([], 5)).toEqual([]);
});

it("preserves signs and grouped decimals and normalizes wire names", () => {
  const sources = [
    {...report("a", "ANSA"), title: "-5% 1,200.50"},
    {...report("b", "ansa"), title: "-5%"},
    {...report("c"), title: "5% 1,200.60"},
  ];
  expect(distinctiveFigures({...lead, sources}).map(x => x.values))
    .toEqual([["-5%", "1,200.50"], ["-5%"], ["5%", "1,200.60"]]);
});

it("handles an accented headline, a literal phrase and an international domain", () => {
  const item = {...lead, title: "Ambiente", sources: [
    {...report("a"), title: "Bebé muerto", url: "https://münchen.de/"},
  ]};
  expect(sensitive(item)).toBe(true);
  expect(compileQuery('"medio ambiente"')!(item)).toBe(false);
  expect(compileQuery("host:münchen.de")!(item)).toBe(true);
});

it("keeps a short story even when the first five exceed the budget", () => {
  const long = Array.from({length: 5}, (_, i) => ({
    ...fixture(String(i), "ES"), summary: "word ".repeat(1300),
  }));
  expect(timedBriefing([...long, lead], empty, 5).stories).toEqual([lead]);
});

import {coveredBy} from "./profile";
it("identifies the newer read story and selects only substantial revisions",()=>{
  const a=fixture("first","ES"),b=fixture("second","ES");
  a.timeline=[b.id];
  const p={...empty,read:{second:{date:"2026-03-20",at:123,version:1,ids:[]}}};
  expect(coveredBy(p,a)).toBe("second");
  expect(selectWindow([a,b],p,"changes",Date.UTC(2026,6))).toEqual([]);
  expect(selectWindow([{...b,version:2}],p,"changes",Date.UTC(2026,6))).toHaveLength(1);
  expect(selectWindow([{...b,version:2,read_version:1}],p,"changes",Date.UTC(2026,6))).toEqual([]);
});
