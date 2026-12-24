import type { Story } from "./data";

export const watchLimit = 30;
export const words = (value: string) =>
  value
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
export function watched(value: unknown) {
  const valid = new Map<string, string>();
  if (Array.isArray(value))
    for (const item of value) {
      if (typeof item !== "string") continue;
      const phrase = item.trim();
      const length = [...phrase].length;
      if (length < 2 || length > 64 || /\p{Cc}/u.test(phrase)) continue;
      const key = words(phrase);
      if (key && !valid.has(key)) valid.set(key, phrase);
      if (valid.size === watchLimit) break;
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
const patterns = new WeakMap<string[], string[]>();
export function matchWatch(watch: string[], story: Story) {
  if (!watch.length) return;
  let keys = patterns.get(watch);
  if (!keys) {
    keys = watch.map((phrase) => " " + words(phrase) + " ");
    patterns.set(watch, keys);
  }
  const text = corpus(story);
  const position = keys.findIndex(
    (key) => key.length > 2 && text.includes(key),
  );
  return watch[position];
}
