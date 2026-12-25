import { published, type Story } from "./data";
import { evidenceFor, indexReports } from "./readerEvidence";
import { seconds } from "./desk";
import { bookmarked, followsThread, lastRead, type Profile } from "./profile";

export type Refinements = {
  updated: boolean;
  short: boolean;
  corrections: boolean;
  unread: boolean;
  saved: boolean;
  followed: boolean;
  topic: string;
  language: string;
  sort: "default" | "newest" | "shortest";
};
export const initialRefinements: Refinements = {
  updated: false, short: false, corrections: false,
  unread: false, saved: false, followed: false, topic: "", language: "", sort: "default",
};

export function refinementCount(f: Refinements) {
  return [f.short, f.corrections, f.updated, f.unread, f.saved, f.followed, f.topic, f.language, f.sort !== "default"].filter(Boolean).length;
}

// Editions are immutable. Reuse word counts across renders, including search keystrokes.
const estimates = new WeakMap<Story, number>();
export function estimatedSeconds(story: Story) {
  const cached = estimates.get(story);
  if (cached !== undefined) return cached;
  const estimate = seconds(story);
  estimates.set(story, estimate);
  return estimate;
}

export function hasCited(story: Story, kind: "correction" | "overview") {
  return story.claims.find(c => c.kind === kind && c.text.trim() &&
    evidenceFor(c, story.sources, indexReports(story.sources)));
}

export function choiceCounts(stories: Story[], field: "topic" | "language") {
  const counts = new Map<string, number>();
  for (const story of stories) {
    const values = field === "topic" ? [story.topic_key || story.topic] :
      new Set(story.sources.filter(r => !r.social).map(r => r.lang));
    for (const value of values) if (value) counts.set(value, (counts.get(value) ?? 0) + 1);
  }
  return counts;
}

export function refineEdition(base: Story[], profile: Profile, f: Refinements) {
  if (!refinementCount(f)) return base;
  const matches = base.filter(story => {
    const read = f.updated || f.unread ? lastRead(profile, story) : undefined;
    if (f.updated && !read) return false;
    if (read?.version === story.version) return false;
    return (!f.short || estimatedSeconds(story) <= 60) &&
    (!f.corrections || hasCited(story, "correction")) &&
    (!f.saved || bookmarked(profile, story)) &&
    (!f.followed || followsThread(profile, story)) &&
    (!f.topic || (story.topic_key || story.topic) === f.topic) &&
    (!f.language || story.sources.some(s => !s.social && s.lang === f.language));
  });
  if (f.sort === "newest") {
    const dates = new Map(matches.map(story => {
      const time = published(story);
      return [story, Number.isFinite(time) ? time : -Infinity];
    }));
    matches.sort((a, b) => dates.get(b)! - dates.get(a)!);
  }
  if (f.sort === "shortest")
    matches.sort((a, b) => estimatedSeconds(a) - estimatedSeconds(b));
  return matches;
}
