import { afterEach, expect, it, vi } from "vitest";
import {
  date,
  filterStories, elapsedUpdates,
  timeline,
  originCount,
  type Story,
} from "./data";
import { translate } from "./i18n";
import { client } from "./session";

const lead = {
  id: "vote",
  country: "ES",
  date: "2026-12-21",
  timeline: ["review", "draft"],
  sources: [
    { origin: "A", outlet: "One" },
    { origin: "B", outlet: "Two" },
    { origin: "A", outlet: "One" },
  ],
} as Story;
const events = [
  lead,
  { ...lead, id: "other", country: "IT" as const },
  { ...lead, id: "review", date: "2026-12-22" },
  { ...lead, id: "draft", date: "2026-12-18" },
];

it("respects domestic coverage regardless of reading language", () => {
  expect(filterStories(events, "IT").map((s) => s.id)).toEqual(["other"]);
  expect(filterStories(events, "all")).toHaveLength(4);
  expect(originCount(lead)).toBe(2);
});
it("includes the selected event and excludes unrelated stories", () => {
  expect(timeline(events, lead).map((s) => s.id)).toEqual([
    "draft",
    "vote",
    "review",
  ]);
});
it("translates labels and preserves publication dates across timezones", () => {
  expect(
    (["it", "es", "en"] as const).map((lang) => translate(lang)("sources")),
  ).toEqual(["Fonti", "Fuentes", "Sources"]);
  expect(date("2026-01-01", "en")).toMatch(/Jan 1, 2026/);
});
afterEach(() => vi.unstubAllGlobals());
it("passes credentials in the generation body and propagates budget rejection without retries", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(Response.json({ error: "exhausted" }, { status: 429 }));
  vi.stubGlobal("fetch", fetch);
  await expect(client(null)("prepare", { token: "sample", lang: "it" })).rejects.toThrow(
    "exhausted",
  );
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledWith(
    "/api/v1/prepare",
    expect.objectContaining({
      method: "POST",
      body: JSON.stringify({ token: "sample", lang: "it" }),
    }),
  );
});

it("keeps UTC date boundaries across formatter reuse and language switches", () => {
  for (const lang of ["es", "it", "en", "es"] as const) {
    for (const text of ["2024-02-29", "2026-03-01T00:01:00+02:00", "invalid"]) {
      expect(date(text, lang)).toBe(new Date(text).toLocaleDateString(lang, {
        day: "numeric", month: "short", year: "numeric", timeZone: "UTC",
      }));
    }
  }
  expect(filterStories(events, "all")).toBe(events);
});

it("only shows elapsed time between known publication instants",()=>{
  const item=(t:string)=>({...lead,sources:[{...lead.sources[0],published_at:t}]});
  const first=item("2026-03-03T23:55:00Z");
  const next=item("2026-03-04T00:05:00Z");
  expect(elapsedUpdates(first,next,"en")).toContain("10 min");
  expect(elapsedUpdates(first,lead,"en")).toBe("");
  first.sources[0].update_only=true;
  expect(elapsedUpdates(first,next,"en")).toBe("");
});
