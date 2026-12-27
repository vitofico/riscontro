import { describe, expect, it } from "vitest";
import {
  headlineOnly,
  originCount,
  preview,
  sensitive,
  storyDay,
  type Story,
} from "./data";
import { selectWindow, seconds } from "./desk";
import {
  bookmarked,
  toggleSaved,
  activeThread,
  empty,
  learn,
  rank,
  readingCredit,
  search,
  updated,
} from "./profile";
import { narration, narrationSeconds } from "./speech";
import { merge, preferences } from "./sync";

const now = new Date(2026, 11, 24, 14).getTime();
const day = "2026-12-24";
const sample = (i: number, lang = "it"): Story => ({
  id: String(i),
  country: i === 1 ? "IT" : i === 22 ? "ES" : "WORLD",
  topic: i < 41 ? "News" : "Politics",
  version: 1,
  title: "Item " + i,
  summary: "",
  date: i < 41 ? day : "2026-12-08",
  timeline: [],
  claims: [],
  sources: [
    {
      id: "s" + i,
      outlet: "Desk " + (i % 4),
      lang,
      origin: "Desk " + (i % 4),
      title: "Item " + i,
      text: "",
      date: i < 41 ? day : "2026-12-08",
      social: false,
      url: "",
    },
  ],
});
describe("24 December regression", () => {
  for (const lang of ["it", "es", "en"]) {
    const events = Array.from({ length: 494 }, (_, i) => sample(i, lang));
    const neutral = { ...empty, pins: ["IT", "ES"] };
    const learned = learn(neutral, events[493], 10, now);
    for (const [name, p] of [
      ["neutral", neutral],
      ["learned", learned],
      ["paused", { ...learned, paused: true }],
    ] as const) {
      it(
        lang + " " + name + " preserves freshness, both pins and discovery",
        () => {
          const { ordered, reasons } = rank(events, p, now);
          expect(ordered.slice(0, 41).every((s) => s.date === day)).toBe(true);
          expect(ordered.slice(0, 6).map((s) => s.country)).toEqual(
            expect.arrayContaining(["IT", "ES", "WORLD"]),
          );
          expect(
            ordered.slice(0, 6).some((s) => reasons.get(s.id) === "discover"),
          ).toBe(true);
          expect(ordered.indexOf(events[6])).toBeLessThan(
            ordered.indexOf(events[39]),
          );
          expect(new Set(ordered).size).toBe(494);
          expect(selectWindow(events, p, "today", now)).toHaveLength(41);
        },
      );
    }
  }
  it("does not reserve world or discovery for unresolved archive cards", () => {
    const world = { ...sample(3), places: ["MX"] };
    const unknown = { ...sample(4), confidence: "low" as const, places: [] };
    const { reasons } = rank(
      [sample(1), unknown, world, sample(55)],
      empty,
      now,
    );
    expect(reasons.get(world.id)).toBe("world");
    expect(reasons.get(unknown.id)).not.toBe("world");
    expect(reasons.get("55")).toBe("recent");
  });
});
it("handles local midnight and calendar dates around daylight saving", () => {
  for (const month of [2, 9]) {
    const noon = new Date(2026, month, 29, 12);
    const midnight = new Date(2026, month, 29).getTime();
    const timed = (n: number) => {
      const s = sample(n);
      s.sources[0].published_at = new Date(midnight + n).toISOString();
      return s;
    };
    const yesterday = timed(-1),
      today = timed(0),
      later = timed(1000);
    expect(storyDay(today)).not.toEqual(storyDay(yesterday));
    expect(
      selectWindow([yesterday, today], empty, "today", noon.getTime()),
    ).toEqual([today]);
    expect(
      rank([today, later], { ...empty, chronological: true }, noon.getTime())
        .ordered[0],
    ).toBe(later);
    expect(selectWindow([yesterday], empty, "week", noon.getTime())).toEqual([
      yesterday,
    ]);
  }
});
it("syncs explicit watch rules and waits for another origin", () => {
  const s = sample(1);
  const p = {
    ...empty,
    following: [s.id],
    rules: { [s.id]: { confirm: true, until: "2099-12-24" } },
    soften: true,
  };
  expect(activeThread(p, s, now)).toBe(true);
  expect(activeThread(p, s, new Date(2100, 0, 1).getTime())).toBe(false);
  expect(updated(p, s)).toBe(false);
  s.sources.push({ ...s.sources[0], id: "copy", lang: "en" });
  expect(updated(p, s)).toBe(false);
  s.sources.push(sample(2).sources[0]);
  expect(updated(p, s)).toBe(true);
  expect(preferences(p, "it").rules).toEqual(p.rules);
  expect(preferences(p, "it")).not.toHaveProperty("soften");
});
it("matches combined location, subject, date and language variants", () => {
  const s = { ...sample(1), tags: ["Sanità"], places: ["ES"], title: "Madrid" };
  s.sources.push({ ...sample(2).sources[0], title: "Healthcare", lang: "en" });
  expect(
    search(
      [s],
      "all",
      "Healthcare Madrid sanita ES 2026-12-24",
      empty,
      new Set(),
    ),
  ).toEqual([s]);
  expect(search([s], "all", "Madrid 2026-12-25", empty, new Set())).toEqual([]);
});
it("assigns limited dwell to headline-only material, caps fractional ticks", () => {
  expect(readingCredit(5000, 13500, 15000, true)).toEqual({
    elapsed: 1500,
    score: 0.025,
  });
  expect(readingCredit(5000, 15000, 15000, false)).toEqual({
    elapsed: 0,
    score: 0,
  });
  expect(headlineOnly(sample(1))).toBe(true);
  expect(seconds(sample(1))).toBeLessThan(10);
});
it("avoids duplicated reading and uses local voices in the original language", () => {
  const s = sample(1);
  s.sources[0].format = "video";
  s.sources.push({
    ...s.sources[0],
    id: "other",
    format: "article",
    title: "Written report",
  });
  const items = narration([s, s], "en", [
    { lang: "it-IT", localService: true },
  ]);
  expect(items).toHaveLength(1);
  expect(items[0].text).toContain("Written report");
  const detailed=narration([s],"en",[{lang:"it-IT",localService:true}],false,true)[0];
  expect(detailed.chapters.length).toBe(2);
  expect(detailed.chapters[0].at).toBe(0);
  expect(detailed.chunks.join(" ").split("Written report")).toHaveLength(2);
  expect(narrationSeconds(items, 2)).toBeLessThan(narrationSeconds(items, 1));
  expect(
    learn(empty, s, -0.05, now).signals["format:video"].score,
  ).toBeLessThan(0);
  expect(learn(empty, s, -0.05, now).signals["topic:News"].score).toBe(0);
});
it("counts reporting origins, not unknown labels or case variants", () => {
  const s = sample(1);
  s.sources.push(
    { ...s.sources[0], origin: " desk 1 " },
    { ...s.sources[0], origin: "unknown" },
  );
  expect(originCount(s)).toBe(1);
  expect(preview("An incomplete passage……")).toBe("An incomplete passage…");
  s.sources[0].title = "Parigi, morta una delle gemelline di 3 mesi";
  expect(sensitive(s)).toBe(true);
});
it("merges independent rule fields and drops expired associations, invalid dates and private signals", () => {
  const base = preferences({ ...empty, following: ["news", "other"] }, "es");
  const mine = preferences(
    {
      ...base,
      corrections: { news: "duplicate" },
      rules: {
        news: { confirm: true, secret: "X" },
        orphan: { confirm: true },
        other: { until: "2026-02-31" },
      },
    },
    "es",
  );
  const remote = preferences(
    { ...base, rules: { news: { until: "2027-01-02" } } },
    "es",
  );
  expect(mine.rules).toEqual({ news: { confirm: true } });
  expect(mine).not.toHaveProperty("corrections");
  const combined = merge(base, mine, remote);
  expect(combined.rules).toEqual({
    news: { confirm: true, until: "2027-01-02" },
  });
  expect(
    merge(combined, { ...combined, following: [] }, combined),
  ).not.toHaveProperty("rules");
  expect(
    merge(combined, { ...combined, rules: undefined }, combined),
  ).not.toHaveProperty("rules");
});
it("does not promote a translated republication into a later edition", () => {
  const s = sample(51);
  s.sources.push({
    ...sample(2).sources[0],
    published_at: new Date(now - 3000).toISOString(),
  });
  expect(selectWindow([s], empty, "today", now)).toHaveLength(0);
});
it("uses canonical topics across languages and ignores geography on a local correction", () => {
  const s = {
    ...sample(1),
    topic: "Salute",
    topic_key: "Health",
    tag_keys: ["Health", "Public spending"],
  };
  const signals = learn(empty, s, 1).signals;
  expect(signals["topic:Health"].score).toBe(1);
  expect(signals["subject:IT:Public spending"].score).toBe(1);
  const corrected = learn(
    { ...empty, corrections: { "1": "wrongCountry" } },
    s,
    1,
  ).signals;
  expect(corrected).not.toHaveProperty("country:IT");
});
it("keeps context-only links independently followable and avoids stale same-day alerts", () => {
  const preview = sample(1);
  preview.timeline = ["result", "decree"];
  preview.links = [
    { id: "result", kind: "follow-up", reason: "budget" },
    { id: "decree", kind: "related", reason: "decree" },
  ];
  expect(activeThread({ ...empty, following: ["decree"] }, preview)).toBe(
    false,
  );
  expect(
    updated(
      {
        ...empty,
        following: ["result"],
        read: { result: { ids: [], at: now, version: 1, date: day } },
      },
      preview,
    ),
  ).toBe(false);
});
it("avoids a second confirmation alert when previously independent coverage gets another asset", () => {
  const story = sample(1);
  story.sources.push(sample(2).sources[0]);
  const p = {
    ...empty,
    following: [story.id],
    rules: { [story.id]: { confirm: true } },
    read: {
      [story.id]: {
        at: now,
        version: 0,
        date: day,
        ids: story.sources.map((s) => s.id),
      },
    },
  };
  story.sources.push({ ...story.sources[1], id: "video", format: "video" });
  expect(updated(p, story)).toBe(false);
});
it("requires both distinct publishers and distinct reporting origins", () => {
  const s = sample(1);
  s.sources.push({ ...sample(2).sources[0], outlet: "  dEsK 1 " });
  expect(originCount(s)).toBe(1);
  s.sources[1].outlet = "Separate outlet";
  expect(originCount(s)).toBe(2);
  s.sources[1].origin = "  DESK 1 ";
  expect(originCount(s)).toBe(1);
  s.sources[1].origin = "unknown";
  expect(originCount(s)).toBe(1);
});
it("resolves merged aliases without losing bookmarks or previously followed IDs", () => {
  const story = { ...sample(1), aliases: ["prior"] };
  const p = { ...empty, following: ["prior"], saved: ["prior", "1", "other"] };
  expect(activeThread(p, story)).toBe(true);
  expect(bookmarked(p, story)).toBe(true);
  expect(toggleSaved(p, story)).toEqual(["other"]);
  expect(search([story], "saved", "", p, new Set())).toEqual([story]);
});

it("mixes fresh subjects without promoting stale or duplicate stories", () => {
  const events = Array.from({ length: 30 }, (_, i) => ({
    ...sample(i), topic: "Politica", topic_key: "Politics",
  }));
  for (const [i, key] of ["Technology", "Technology", "Science", "Environment"].entries())
    events[20 + i].topic_key = key;
  events.push({ ...sample(50), topic_key: "Culture" });
  const result = rank(events, { ...empty, pins: ["IT", "ES"], corrections: { "20": "duplicate" } }, now);
  const first = result.ordered.slice(0, 10);
  expect(first.map((e) => e.id)).toEqual(expect.arrayContaining(["1", "22", "21", "23"]));
  expect(first.map((e) => e.id)).not.toContain("20");
  expect(result.ordered.at(-1)?.id).toBe("50");
  expect(new Set(result.ordered).size).toBe(events.length);
  expect(rank(events, { ...empty, chronological: true }, now).ordered).toEqual(events);
});

it("makes room for fresh markets alongside science without repeating a story", () => {
  const items = Array.from({length: 30}, (_, i) => ({...sample(i), topic_key:"Politics"}));
  items[24].topic_key = "Environment";
  items[25].topic_key = "Markets";
  items[26].topic_key = "Science";
  const {ordered} = rank(items, empty, now);
  expect(ordered.slice(0, 10).map(e => e.id)).toEqual(expect.arrayContaining(["24", "25", "26"]));
  expect(new Set(ordered).size).toBe(items.length);
});
