import { originCount, type Story } from "./data";
import { type Profile } from "./profile";

export type Window = "today" | "catchUp" | "week" | "blind";
export type Minutes = 5 | 10 | 20;

export function selectWindow(
  events: Story[],
  profile: Profile,
  mode: Window,
  now = Date.now(),
) {
  if (mode === "today") return events;
  if (mode === "week") {
    const lower = new Date(now - 6 * 86400000).toISOString().slice(0, 10);
    const upper = new Date(now).toISOString().slice(0, 10);
    return events
      .filter((s) => s.date >= lower && s.date <= upper)
      .sort((a, b) => b.date.localeCompare(a.date));
  }
  if (profile.paused) return [];
  const read = Object.values(profile.read);
  if (mode === "catchUp") {
    const last = Math.max(0, ...read.map((c) => c.at));
    if (!Number.isFinite(last) || last <= 0) return [];
    const lower = new Date(Math.min(last, now)).toISOString().slice(0, 10);
    return events.filter((s) => {
      const cursor = profile.read[s.id];
      return cursor ? cursor.version !== s.version : s.date >= lower;
    });
  }
  // Estimate habitual coverage from articles actually opened and still
  // available. Count an outlet once per event, including syndicated copies.
  const counts = new Map<string, number>();
  for (const s of events) {
    const cursor = profile.read[s.id];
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
      !profile.read[s.id] &&
      originCount(s) >= 2 &&
      s.sources.every((r) => !usual.has(r.outlet)),
  );
}

export function seconds(story: Story) {
  const words = [
    story.title,
    story.summary,
    ...story.claims.map((c) => c.text),
    ...story.sources.flatMap((s) => [s.title, s.text]),
  ]
    .join(" ")
    .trim()
    .split(/\s+/u).length;
  return Math.max(50, Math.ceil((words * 60) / 190) + 15);
}

export function fit(stories: Story[], minutes: Minutes) {
  let left = minutes * 60;
  const result: Story[] = [];
  for (const story of stories) {
    const cost = seconds(story);
    if (cost > left && result.length) continue;
    result.push(story);
    left -= cost;
    if (left <= 0) break;
  }
  return result;
}

// Compare literal figures in the available passages only. This never treats
// different numbers as contradictory or silence as proof of bias.
export function distinctiveFigures(story: Story) {
  const reports = story.sources.filter((s) => !s.social);
  if (new Set(reports.map((s) => s.origin)).size < 2) return [];
  const mentions = new Map<string, Set<string>>();
  const figures = reports.map((s) => {
    const numbers = new Set(
      (s.title + " " + s.text).match(
        /(?<![\p{L}\d.,])\d+(?:[.,]\d+)?(?:\s?%)?(?![\p{L}\d])/gu,
      ) ?? [],
    );
    for (const n of numbers) {
      const origins = mentions.get(n) ?? new Set<string>();
      origins.add(s.origin);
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
