import {
  calendarDay,
  published,
  storyDay,
  originCount,
  type Story,
} from "./data";
import { unfinished } from "./progress";
import { lastRead, type Profile } from "./profile";

export type Window = "changes" | "today" | "catchUp" | "week" | "blind";
export type Minutes = 5 | 10 | 20;

export function selectWindow(
  events: Story[],
  profile: Profile,
  mode: Window,
  now = Date.now(),
) {
  const upper = calendarDay(now);
  if (mode === "today")
    return events.filter((s) => storyDay(s) === upper && published(s) <= now);
  if (mode === "week") {
    const start = new Date(now);
    const lower = calendarDay(start.setDate(start.getDate() - 6));
    return events
      .filter((s) => storyDay(s) >= lower && published(s) <= now)
      .sort((a, b) => published(b) - published(a));
  }
  if (profile.paused) return [];
  const read = Object.values(profile.read);
  if(mode==="changes"){
    return events.filter(story=>{
      const cursor=lastRead(profile,story);
      return cursor && published(story)<=now && cursor.version!==(story.read_version??story.version);
    }).sort((a,b)=>published(b)-published(a));
  }
  if (mode === "catchUp") {
    const last = Math.max(0, ...read.map((c) => c.at));
    if (!Number.isFinite(last) || last <= 0) return [];
    const lower = Math.min(last,now);
    const visited = new Map<string, Set<string>>();
    for (const e of events) if (e.episode && lastRead(profile,e)) {
      const steps=visited.get(e.episode.key)??new Set<string>();
      steps.add(e.episode.step);
      visited.set(e.episode.key,steps);
    }
    return events.filter((s) => {
      const cursor = lastRead(profile, s);
      const known=s.episode&&visited.get(s.episode.key);
      if(!cursor && s.episode && known && !unfinished(profile,s))
        return published(s)<=now && s.episode.rank>0 && !known.has(s.episode.step);
      return (
        published(s) <= now &&
        (!!unfinished(profile,s) || (cursor ? cursor.version !== (s.read_version ?? s.version) : storyDay(s)===upper || published(s)>=lower))
      );
    });
  }
  // Estimate habitual coverage from articles actually opened and still
  // available. Count an outlet once per event, including syndicated copies.
  const counts = new Map<string, number>();
  for (const s of events) {
    const cursor = lastRead(profile, s);
    if (!cursor) continue;
    const seen = new Set(
      s.sources
        .filter((r) => !r.primary && !r.social && cursor.ids.includes(r.id))
        .map((r) => r.outlet),
    );
    for (const outlet of seen)
      counts.set(outlet, (counts.get(outlet) ?? 0) + 1);
  }
  const usual = new Set(
    [...counts]
      .filter(([, n]) => n >= 3)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 3)
      .map(([outlet]) => outlet),
  );
  if (!usual.size) return [];
  return events.filter(
    (s) =>
      !lastRead(profile, s) &&
      originCount(s) >= 2 &&
      s.sources.every((r) => !usual.has(r.outlet)),
  );
}

export function seconds(story: Story) {
  const words = [
    ...new Set(
      [
        story.title,
        story.summary,
        ...story.claims.map((c) => c.text),
        ...story.sources.flatMap((s) => [s.title, s.text]),
      ]
        .map((text) => text.trim())
        .filter(Boolean),
    ),
  ]
    .join(" ")
    .trim()
    .split(/\s+/u).length;
  return Math.max(6, Math.ceil((words * 60) / 190) + 5);
}

export function fit(stories: Story[], minutes: Minutes) {
  let left = minutes * 60;
  const result: Story[] = [];
  for (const story of stories) {
    const cost = seconds(story);
    if (cost > left) continue;
    result.push(story);
    left -= cost;
    if (left <= 0) break;
  }
  // Keep the shortest available choice if none fit. FrontPage flags the overrun.
  if (!result.length && stories.length) {
    const shortest = stories.reduce((a, b) => seconds(a) <= seconds(b) ? a : b);
    return [shortest];
  }
  return result;
}

// Compare literal figures in the available passages only. This never treats
// different numbers as contradictory or silence as proof of bias.
export function distinctiveFigures(story: Story) {
  const reports = story.sources.filter((s) => !s.social);
  if (originCount(story) < 2) return [];
  const mentions = new Map<string, Set<string>>();
  const figures = reports.map((s) => {
    const numbers = new Set(
      (s.title + " " + s.text).match(
        /(?<![\p{L}\d.,])[+−-]?\d+(?:[.,]\d+)*(?:\s?%)?(?![\p{L}\d])/gu,
      ) ?? [],
    );
    for (const n of numbers) {
      const origins = mentions.get(n) ?? new Set<string>();
      origins.add(s.origin.trim().toLowerCase());
      mentions.set(n, origins);
    }
    return { source: s, numbers };
  });
  return figures
    .map(({ source, numbers }) => ({
      source,
      values: [...numbers]
        .filter((n) => mentions.get(n)?.size === 1)
        .slice(0, 4),
    }))
    .filter((item) => item.values.length);
}
