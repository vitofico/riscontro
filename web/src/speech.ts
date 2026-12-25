import { leadSource, type Language, type Story } from "./data";
import { translate } from "./i18n";
import { readerCopy } from "./readerCopy";
import { evidenceFor, indexReports } from "./readerEvidence";

type Voice = Pick<SpeechSynthesisVoice, "lang" | "localService">;
export function voiceGroups<V extends Voice>(voices: V[]) {
  const map = new Map<string, V[]>();
  for (const voice of voices) {
    const key = voice.lang.toLowerCase().split(/[-_]/)[0];
    if (voice.localService !== true) continue;
    const group = map.get(key);
    if (group) group.push(voice);
    else map.set(key, [voice]);
  }
  return map;
}

export function localVoices<V extends Voice>(voices: V[]) {
  return new Map([...voiceGroups(voices)].map(([key, group]) => [key, group[0]]));
}

export function chosenVoices(
  groups: Map<string, SpeechSynthesisVoice[]>,
  preferences: Record<string, string>,
) {
  return [...groups].map(([key, group]) =>
    group.find((voice) => voice.voiceURI === preferences[key]) ?? group[0]
  );
}

export function passages(text: string) {
  const chunks: string[] = [];
  for (const sentence of text.trim().split(/(?<=[.!?…])\s+/u)) {
    let rest = [...sentence];
    while (rest.length > 180) {
      const boundary = rest.lastIndexOf(" ", 180);
      const length = boundary > 0 ? boundary : 180;
      chunks.push(rest.splice(0, length).join(""));
      if (rest[0] === " ") rest.shift();
    }
    if (rest.length) chunks.push(rest.join(""));
  }
  return chunks;
}
function join(parts: string[]) {
  return parts
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => (/[.!?…]$/u.test(part) ? part : part + "."))
    .join(" ");
}

export function narration<V extends Voice>(
  stories: Story[],
  lang: Language,
  voices: V[],
  single = false,
  extended = false,
) {
  const local = localVoices(voices);
  const items = [];
  const seen = new Set<string>();
  for (const story of stories) {
    if (seen.has(story.id)) continue;
    seen.add(story.id);
    const indexed = indexReports(story.sources);
    const t = translate(lang);
    const valid = story.claims.filter(
      (c) => c.text.trim() && evidenceFor(c, story.sources, indexed),
    );
    const overview = valid.find((c) => c.kind === "overview");
    const target = local.get(lang);
    const titleLang = story.display_lang || leadSource(story)?.lang;
    if (overview && target) {
      const labels = extended ? ["correction", "disputed", "uncertain"] : [];
      const additions = labels.flatMap((kind) =>
        valid
          .filter((c) => c.kind === kind)
          .flatMap((c) => [t(c.kind), c.text]),
      );
      const outlets = [
        ...new Set(
          evidenceFor(overview, story.sources, indexed)!.map(
            ({ source }) => source.outlet,
          ),
        ),
      ].join(", ");
      const text = join([
        t("aiNote"),
        ...additions,
        outlets,
        titleLang === lang ? story.title : "",
        overview.text,
      ]);
      items.push({
        id: story.id,
        title: story.title,
        titleLang,
        voice: target,
        text,
        chunks: passages(text),
      });
      continue;
    }
    if (
      story.display_lang === lang &&
      target &&
      story.title.trim() &&
      story.sources.some((s) => !s.social)
    ) {
      const lead = leadSource(story);
      const text = join([
        lead?.outlet ?? "",
        story.title,
        story.summary.trim() === story.title.trim() ? "" : story.summary,
      ]);
      items.push({
        id: story.id,
        title: story.title,
        titleLang,
        voice: target,
        text,
        chunks: passages(text),
      });
      continue;
    }
    const score = (s: Story["sources"][number]) =>
      Number(s.lang !== lang) * 2 + Number(s.format === "video");
    const source = story.sources
      .filter(
        (s) =>
          !s.social &&
          s.title.trim() &&
          local.has(s.lang) &&
          (!single || s.lang === lang),
      )
      .sort((a, b) => score(a) - score(b))[0];
    if (!source) continue;
    const voice = local.get(source.lang);
    if (!voice) continue;
    const language = ["it", "es", "en", "fr", "de"].includes(source.lang)
      ? (source.lang as Language)
      : undefined;
    const r = language && readerCopy(language);
    const title = source.title.trim();
    let excerpt = source.text.trim();
    if (
      excerpt.startsWith(title) &&
      (!excerpt[title.length] || /[\s.!?…]/u.test(excerpt[title.length]))
    )
      excerpt = excerpt.slice(title.length).replace(/^[\s.!?…]+/u, "");
    const text = join([
      language && source.primary ? translate(language)("institution") : "",
      source.outlet,
      r ? r("headline") : "",
      title,
      r && excerpt ? r("excerpt") : "",
      excerpt,
      story.sources.some((s) => s.format === "video" && s.id !== source.id) &&
      language
        ? translate(language)("otherFormats")
        : "",
    ]);
    items.push({
      id: story.id,
      title: story.display_lang ? story.title : source.title,
      titleLang: story.display_lang || source.lang,
      voice,
      text,
      chunks: passages(text),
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

export function remainingSeconds(
  items: { text: string; chunks: string[] }[],
  index: number,
  part: number,
  rate: number,
  stopAfter: boolean,
) {
  // Pause resumes at the start of the active passage.
  const text = items[index].chunks.slice(part).join(" ");
  const rest = stopAfter ? [] : items.slice(index + 1);
  return narrationSeconds([{ text }, ...rest], rate);
}

export function duration(seconds: number) {
  return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
}
