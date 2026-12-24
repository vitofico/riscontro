import type { Language, Story } from "./data";
import { translate } from "./i18n";

// Never leave voice selection to the OS default. The default may use a
// remote text-to-speech service even when local voices are installed.
export function narration<
  V extends Pick<SpeechSynthesisVoice, "lang" | "localService">,
>(stories: Story[], lang: Language, voices: V[]) {
  const local = (language: string) =>
    voices.find(
      (voice) =>
        voice.localService === true &&
        voice.lang.toLowerCase().split(/[-_]/)[0] === language,
    );
  const items = [];
  const seen = new Set<string>();
  for (const story of stories) {
    if (seen.has(story.id)) continue;
    seen.add(story.id);
    const overview = story.claims.find(
      (c) => c.kind === "overview" && c.text.trim() && c.sources.length,
    );
    const target = local(lang);
    if (overview && target) {
      items.push({
        id: story.id,
        voice: target,
        text: translate(lang)("aiNote") + " " + overview.text,
      });
      continue;
    }
    const source = [...story.sources]
      .sort(
        (a, b) => Number(a.format === "video") - Number(b.format === "video"),
      )
      .find((s) => !s.social && s.title.trim() && local(s.lang));
    if (!source) continue;
    const voice = local(source.lang);
    if (!voice) continue;
    items.push({
      id: story.id,
      voice,
      text: [
        source.outlet,
        source.title,
        source.text,
        story.sources.some((s) => s.format === "video" && s.id !== source.id) &&
        ["it", "es", "en"].includes(source.lang)
          ? translate(source.lang as Language)("otherFormats")
          : "",
      ]
        .filter(Boolean)
        .join(". "),
    });
  }
  return items;
}

export function narrationSeconds(items: { text: string }[], rate: number) {
  return Math.ceil(
    (items.reduce(
      (sum, item) => sum + item.text.trim().split(/\s+/u).length,
      0,
    ) *
      60) /
      (150 * rate),
  );
}
