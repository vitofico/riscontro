import { it, expect } from "vitest";
import { successors, linkedStory, empty, learn, rank, record, updated, search } from "./profile";
import { originLink, type Story } from "./data";
const fixtures = Array.from(
  { length: 20 },
  (_, i): Story => ({
    id: String(i),
    country: i === 19 ? "IT" : i === 18 ? "ES" : i >= 16 ? "WORLD" : "EU",
    topic: i === 10 ? "Politics" : i === 1 ? "Science" : "Energy",
    version: 1,
    date: "2026-01-" + String(i + 1).padStart(2, "0"),
    timeline: [],
    sources: [],
    title: "Año " + i,
    summary: "",
    claims: [],
  }),
);
it("reserves early places for both pins, world coverage and discovery without duplicating articles", () => {
  const { ordered, reasons } = rank(fixtures, { ...empty, pins: ["IT", "ES"] });
  expect(ordered.slice(0, 5).map((e) => e.country)).toEqual(
    expect.arrayContaining(["IT", "ES", "WORLD"]),
  );
  expect(
    ordered.slice(0, 5).some((e) => reasons.get(e.id) === "discover"),
  ).toBe(true);
  expect(ordered.filter((e) => reasons.get(e.id) === "discover")).toHaveLength(
    3,
  );
  expect(ordered.filter((e) => reasons.get(e.id) === "world")).toHaveLength(2);
  expect(new Set(ordered).size).toBe(20);
});
it("uses learned topic preferences, fades them over time and honours chronological mode", () => {
  const then = Date.UTC(2026, 1, 1);
  const p = learn(empty, fixtures[10], 9, then);
  const fresh = rank(fixtures, p, then);
  expect(fresh.ordered.indexOf(fixtures[10])).toBeLessThan(8);
  expect(
    rank(fixtures, p, then + 86400000 * 300).ordered.indexOf(fixtures[10]),
  ).toBeGreaterThan(8);
  expect(rank(fixtures, { ...p, chronological: true }).ordered[0]).toBe(
    fixtures.at(-1),
  );
});
it("pauses learning and keeps skips weak", () => {
  const paused = { ...empty, paused: true };
  expect(record(paused, fixtures[0])).toBe(paused);
  const ignored = Array.from({ length: 100 }).reduce<typeof empty>(
    (p) => learn(p, fixtures[0], -0.05, 100),
    empty,
  );
  expect(ignored.signals["topic:Energy"].score).toBe(-1);
});
it("includes unread follow-ups and changes only, and finds saved articles without accents", () => {
  const p = record(
    { ...empty, saved: ["10"], following: ["10"] },
    fixtures[10],
  );
  expect(updated(p, { ...fixtures[12], timeline: ["10"] })).toBe(true);
  expect(updated(p, { ...fixtures[8], timeline: ["10"] })).toBe(false);
  expect(updated(p, fixtures[10])).toBe(false);
  // A date alone cannot establish that the reader already saw a same-day development.
  expect(updated(p, { ...fixtures[10], id: "evening", timeline: ["10"] })).toBe(
    true,
  );
  expect(updated(p, { ...fixtures[10], version: 2 })).toBe(true);
  expect(search(fixtures, "saved", "ano", p, new Set())).toEqual([
    fixtures[10],
  ]);
});
it("never creates script or credential links", () => {
  expect(originLink("javascript:alert(1)")).toBeNull();
  expect(originLink("https://x:y@example.org")).toBeNull();
  expect(originLink("https://example.org")).toBe("https://example.org/");
});

it("terminates at discovery boundaries and retains the first copy of each story", () => {
  for (const size of [10, 16, 20]) {
    const rows = fixtures.slice(0, size);
    const repeated = [...rows, { ...rows[0], title: "Later duplicate" }];
    for (const chronological of [false, true]) {
      const profile = { ...empty, chronological };
      expect(rank(repeated, profile)).toEqual(rank(rows, profile));
    }
  }
});

it("skips scoring for chronological editions and preserves tied order", () => {
  const profile = {
    ...empty, chronological: true,
    get signals(): typeof empty.signals { throw new Error("unexpected scoring"); },
  };
  const rows = fixtures.map((s) => ({ ...s, date: fixtures[0].date }));
  expect(rank(rows, profile).ordered).toEqual(rows);
});

it("refreshes cached search text and resolves saved aliases on each revision", () => {
  const saved = { ...empty, saved: ["legacy"] };
  const original = { ...fixtures[0], aliases: ["legacy"], title: "Árbol" };
  const revised = { ...original, title: "Bosque" };
  const rows = [original, fixtures[1]];
  expect(search(rows, "all", " ", saved, new Set())).toBe(rows);
  expect(search(rows, "saved", "arbol", saved, new Set())).toEqual([original]);
  expect(search([revised], "saved", "arbol", saved, new Set())).toEqual([]);
  expect(search(rows, "saved", "arbol", empty, new Set())).toEqual([]);
});

it("offers multiple alias owners without opening one by accident",()=>{
  const owners=fixtures.slice(0,2).map(s=>({...s,aliases:["old"]}));
  expect(linkedStory(owners,"old")).toBeUndefined();
  expect(successors(owners,"old")).toEqual(owners);
  const unresolved=[{...owners[0],aliases:[],possible_predecessors:["old"]}];
  expect(successors(unresolved,"old")).toEqual(unresolved);
  expect(linkedStory(unresolved,"old")).toBeUndefined();
  expect(linkedStory(owners,owners[0].id)).toBe(owners[0]);
});
