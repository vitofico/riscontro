import { published, type Story } from "./data";
import { seconds } from "./desk";
import { bookmarked, followsThread, lastRead, type Profile } from "./profile";

export type Refinements = {
  unread: boolean;
  saved: boolean;
  followed: boolean;
  topic: string;
  language: string;
  sort: "default" | "newest" | "shortest";
};
export const initialRefinements: Refinements = {
  unread: false, saved: false, followed: false, topic: "", language: "", sort: "default",
};

export function refinementCount(f: Refinements) {
  return [f.unread, f.saved, f.followed, f.topic, f.language, f.sort !== "default"].filter(Boolean).length;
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

export function refineEdition(base: Story[], profile: Profile, f: Refinements) {
  if (!refinementCount(f)) return base;
  const matches = base.filter(story =>
    (!f.unread || lastRead(profile, story)?.version !== story.version) &&
    (!f.saved || bookmarked(profile, story)) &&
    (!f.followed || followsThread(profile, story)) &&
    (!f.topic || story.topic === f.topic) &&
    (!f.language || story.sources.some(s => !s.social && s.lang === f.language))
  );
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
