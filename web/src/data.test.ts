import { afterEach, expect, it, vi } from "vitest";
import {
  calendarDay, cardDate, date, dateLabel, dateTime, headlineTime, reportingDate, sensitive, storyDate,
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

it("shows the hour of a moment without its seconds", () => {
  for (const lang of ["it", "es", "en", "fr", "de"] as const) {
    const text = dateTime(new Date(2026, 11, 29, 14, 3, 27), lang);
    expect(text).toMatch(/2026/);
    expect(text).toMatch(/(14|2):03/);
    expect(text).not.toMatch(/27/);
  }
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

it("reads stored dates in the edition language and keeps unreadable ones", () => {
  expect(dateLabel("2026-12-20", "it")).toBe("20 dic 2026");
  expect(dateLabel("", "it")).toBe("");
  expect(dateLabel("last spring", "it")).toBe("last spring");
  expect(storyDate({ ...lead, date: "" }, "it")).toBe("");
  const past = { ...lead, sources: [{ ...lead.sources[0], date: lead.date, retrospective: true, occurrence_date: "2020-02-01" }] };
  expect(reportingDate(past, "it")).toBe("Evento · 1 feb 2020 · Retrospettiva pubblicata · 21 dic 2026");
});

it("softens headlines about harmed children in every catalogue language", () => {
  for (const [lang, title, expected] of [
    ["fr", "Bébé tué dans un accident", true],
    ["fr", "Enfant mort à Lyon", true],
    ["de", "Kind getötet in Berlin", true],
    ["de", "Zwei Kinder sterben bei Brand", true],
    ["fr", "Enfants : les vacances", false],
    ["fr", "Enfants : l’étude sur le sommeil", false],
    ["de", "Kindergarten öffnet", false],
    ["de", "Totale Sonnenfinsternis über Kindern", false],
    ["en", "A kind of death in the arts", false],
    ["it", "Bambino morto a Roma", true],
  ] as const)
    expect(sensitive({ ...lead, sources: [{ ...lead.sources[0], lang, title }] }), title).toBe(expected);
});
it("shows the hour only for a report published today", () => {
  const now = new Date(2026, 11, 29, 18, 0).getTime();
  const at = new Date(2026, 11, 29, 14, 35);
  const source = { id: "a", outlet: "Rai", origin: "Rai", lang: "it", social: false, title: "Parco", text: "", url: "",
    date: "2026-12-29", published_at: at.toISOString() };
  const story = { id: "a", country: "IT", topic: "News", version: 1, title: "Parco", summary: "", date: "2026-12-29",
    timeline: [], claims: [], sources: [source] } as Story;
  const card = (sources: object[], when = now) => cardDate({ ...story, sources: sources as Story["sources"] }, "it", when);
  expect(card([source])).toEqual({ instant: at.toISOString(), text: "14:35" });
  const second = {...source,id:"b",published_at:new Date(2026,11,29,17,0).toISOString()};
  expect(headlineTime({...story,sources:[source,second]},"it")).toBe("14:35");
  expect(headlineTime({...story,sources:[{...source,update_only:true},second]},"it")).toBe("");
  // A later update does not make the publication look newer.
  expect(card([source, { ...source, update_only: true, published_at: new Date(2026, 11, 29, 17, 0).toISOString() }]).text).toBe("14:35");
  expect(card([{ ...source, published_at: undefined }])).toEqual({ instant: "2026-12-29", text: storyDate(story, "it") });
  expect(card([source], now + 86400000)).toEqual({ instant: calendarDay(at.getTime()), text: storyDate(story, "it") });
  expect(card([source], at.getTime() - 60000).text).toBe(storyDate(story, "it"));
  expect(card([{ ...source, retrospective: true }]).text).toMatch(/^Retrospettiva/);
  expect(card([{ ...source, update_only: true }]).text).toMatch(/^Articolo aggiornato/);
});
