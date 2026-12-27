import type { Language, Story } from "./data";
import { storyIds, type Profile } from "./profile";
import { normalize } from "./signals";

export function matchesExport(title: string, story: Story, query: string) {
  const searchable = normalize([title, ...story.sources.filter(s => !s.social).map(s => s.outlet)].join(" "));
  return normalize(query).split(" ").every(term => searchable.includes(term));
}

export function changeSelection(current: Set<string>, matches: Story[], include: boolean) {
  const next = new Set(current);
  for (const story of matches) {
    if (include) next.add(story.id);
    else next.delete(story.id);
  }
  return next;
}

export function needsExport(story: Story, history: Profile["exports"], lang: Language) {
  return !storyIds(story).some(id => {
    const item = history?.[id];
    return typeof item === "object" && item[lang] === story.version;
  });
}

export function recordExport(profile: Profile, downloaded: Story[], lang: Language) {
  const saved = new Set(profile.saved);
  const versions = new Map(Object.entries(profile.exports ?? {}).filter(([id]) => saved.has(id)));
  for (const story of downloaded) {
    for (const id of storyIds(story)) {
      if (!saved.has(id)) continue;
      const prior = versions.get(id);
      versions.delete(id);
      versions.set(id, { ...(typeof prior === "object" ? prior : {}), [lang]:story.version });
    }
  }
  return Object.fromEntries([...versions].slice(-500));
}

export function currentReports(stories: Story[]) {
  return new Set(stories.flatMap(story =>
    story.sources.filter(s => !s.social).map(s => s.id)
  )).size;
}
