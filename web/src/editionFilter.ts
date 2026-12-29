import { unfinished } from "./progress";
import { coverageSelection, filterStories, published, type Story } from "./data";
import { evidenceFor, indexReports } from "./readerEvidence";
import { seconds } from "./desk";
import { bookmarked, followsThread, lastRead, type Profile } from "./profile";

export type Refinements = {
  multilingual:boolean;
  primary:boolean;
  extraTopics:string[];
  minutes:number;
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
  multilingual:false, primary:false, extraTopics:[], minutes:1,
  updated: false, short: false, corrections: false,
  unread: false, saved: false, followed: false, topic: "", language: "", sort: "default",
};

export function refinementCount(f: Refinements) {
  return [f.multilingual,f.primary,...f.extraTopics,f.short, f.corrections, f.updated, f.unread, f.saved, f.followed, f.topic, f.language, f.sort !== "default"].filter(Boolean).length;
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

// Only expose finance desks inside Markets. Keep selections portable
// between languages using the paired canonical and translated tags.
const sectors = new Set(["Stocks and bonds", "Companies", "Macroeconomics", "Commodities", "Currencies and crypto", "Personal finance", "Fixed income", "Equities", "Digital assets", "Foreign exchange"]);
export const isSector = (key: string) => sectors.has(key);

export function topicLabels(stories: Story[]) {
  const labels = new Map<string, string>();
  for (const story of stories) {
    labels.set(story.topic_key || story.topic, story.topic);
    if (story.topic_key === "Markets") story.tag_keys?.forEach((key, index) => {
      if (isSector(key) || key === "Economy") labels.set(key, story.tags?.[index] || key);
    });
  }
  return labels;
}

function topicKeys(s: Story) {
  const keys = new Set([s.topic_key || s.topic]);
  if (s.topic_key === "Markets") {
    for (const key of s.tag_keys ?? []) if (isSector(key) || key === "Economy") keys.add(key);
  }
  return keys;
}

export function choiceCounts(stories: Story[], field: "topic" | "language") {
  const counts = new Map<string, number>();
  for (const story of stories) {
    const values = field === "topic" ? topicKeys(story) :
      new Set(story.sources.filter(r => !r.social).map(r => r.lang));
    for (const value of values) if (value) counts.set(value, (counts.get(value) ?? 0) + 1);
  }
  return counts;
}

export type Constraints = { country: string; multiOnly: boolean; refinements: Refinements };
const removable = ["saved","updated","unread","followed","short","corrections","multilingual","primary","language","topic"] as const;

export function constrain(stories: Story[], profile: Profile, c: Constraints) {
  return refineEdition(
    coverageSelection(filterStories(stories, c.country), c.multiOnly ? "only" : "all").stories,
    profile, c.refinements);
}

/** The single filters to drop so that stories appear again, best first. */
export function relaxations(stories: Story[], profile: Profile, c: Constraints) {
  const choices: {field: "country" | "multiOnly" | typeof removable[number]; next: Constraints}[] = [];
  if (c.country !== "all") choices.push({ field: "country", next: {...c, country: "all"} });
  if (c.multiOnly) choices.push({ field: "multiOnly", next: {...c, multiOnly: false} });
  for (const field of removable) {
    // Several topics widen each other, so together they are one filter.
    const extra = field === "topic" && c.refinements.extraTopics.length > 0;
    if (!c.refinements[field] && !extra) continue;
    choices.push({ field, next: {...c, refinements: {...c.refinements, [field]: initialRefinements[field],
      ...(field === "topic" && {extraTopics: []})}} });
  }
  return choices.map(choice => ({...choice, count: constrain(stories, profile, choice.next).length}))
    .filter(choice => choice.count).sort((a,b) => b.count - a.count);
}

export function refineEdition(base: Story[], profile: Profile, f: Refinements) {
  if (!refinementCount(f)) return base;
  const matches = base.filter(story => {
    const read = f.updated || f.unread ? lastRead(profile, story) : undefined;
    if (f.updated && !read) return false;
    if (read?.version === (story.read_version ?? story.version) && (f.updated || !unfinished(profile,story))) return false;
    if (f.primary && !story.sources.some(s=>s.primary&&!s.social&&!s.context_only))return false;
    if (f.multilingual && new Set(story.sources.filter(s=>!s.social).map(s=>s.lang).filter(Boolean)).size<2)return false;
    const topics=[f.topic,...f.extraTopics].filter(Boolean);
    return (!f.short || estimatedSeconds(story) <= 60*f.minutes) &&
    (!f.corrections || hasCited(story, "correction")) &&
    (!f.saved || bookmarked(profile, story)) &&
    (!f.followed || followsThread(profile, story)) &&
    (!topics.length || topics.some(topic=>topicKeys(story).has(topic))) &&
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
