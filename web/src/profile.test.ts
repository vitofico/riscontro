import { it, expect } from "vitest";
import { empty, learn, rank, record, updated, search } from "./profile";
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
