import type { Story } from "./data";

export const watchLimit = 30;
export const words = (value: string) =>
  value
    .toLowerCase()
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
export function watched(value: unknown, limit = watchLimit) {
  const valid = new Map<string, string>();
  if (Array.isArray(value))
    for (const item of value) {
      if (typeof item !== "string") continue;
      const phrase = item.trim();
      const length = [...phrase].length;
      if (
        length < 2 ||
        length > 64 ||
        /[\p{Cc}\u202A-\u202E\u2066-\u2069]/u.test(phrase)
      )
        continue;
      const key = words(phrase);
      if (key && !valid.has(key)) valid.set(key, phrase);
      if (valid.size === limit) break;
    }
  return [...valid.values()];
}

// Story objects are replaced on refresh. Keep each field separate so that
// the end of one headline cannot match the beginning of another.
const index = new WeakMap<Story, string>();
function corpus(story: Story) {
  const found = index.get(story);
  if (found !== undefined) return found;
  const text = [
    story.topic,
    ...(story.tags ?? []),
    ...(story.tag_keys ?? []),
    ...(story.places ?? []),
    ...(story.regions ?? []),
    story.genre ?? "",
    story.title,
    story.summary,
    ...story.sources.filter((s) => !s.social).flatMap((s) => [s.title, s.text]),
  ]
    .map((field) => " " + words(field) + " ")
    .join("\n");
  index.set(story, text);
  return text;
}
const patterns = new WeakMap<string[], { phrase: string; key: string }[]>();
function compiled(watch: string[]) {
  let keys = patterns.get(watch);
  if (!keys) {
    keys = watched(watch).map((phrase) => ({
      phrase,
      key: " " + words(phrase) + " ",
    }));
    patterns.set(watch, keys);
  }
  return keys;
}

// Keep the fast first-hit path for list filters. Detail views can explain
// every matching phrase without creating duplicate update cards.
export function matchWatch(watch: string[], story: Story) {
  if (!watch.length) return;
  const text = corpus(story);
  return compiled(watch).find(({ key }) => text.includes(key))?.phrase;
}
export function matchWatches(watch: string[], story: Story) {
  if (!watch.length) return [];
  const text = corpus(story);
  return compiled(watch)
    .filter(({ key }) => text.includes(key))
    .map(({ phrase }) => phrase);
}
