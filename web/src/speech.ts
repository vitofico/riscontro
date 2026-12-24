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
  for (const story of stories) {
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
    const source = story.sources.find(
      (s) => !s.social && s.title.trim() && local(s.lang),
    );
    if (!source) continue;
    const voice = local(source.lang);
    if (!voice) continue;
    items.push({
      id: story.id,
      voice,
      text: [source.outlet, source.title, source.text]
        .filter(Boolean)
        .join(". "),
    });
  }
  return items;
}
