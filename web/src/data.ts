export type Language = "it" | "en" | "es" | "fr" | "de";
export type Budget = {
  limit: number;
  automatic: number;
  spent: number;
  prepared: number;
  reset: string;
};
type ReadingSection = {
  kind: "context" | "impact" | "timeline" | "comparison" | "uncertainty" | "figures" | "glossary" | "question" | "people";
  title: string;
  claims: Claim[];
};
export type ReadingDetails = {
  insufficient?: boolean;
  coverage?: "single" | "multiple" | "headlines" | "limited";
  sections?: ReadingSection[];
};
export type FactCheck = {
  reason?: string;
  comparison?: string;
  comparison_passage?: string;
  difference?: string;
  gap?: "partial"|"missing"|"clipped"|"qualification"|"figure"|"review";
  excerpt?: {source:string; passage:string; reason?:string};
  revision?: number;
  status: string; fact: string; level?: number; detail?: string; checked_at: string;
  proofs: { source: string; basis: string; passage: string; translated: boolean }[];
};
export type Claim = {
  verification?: FactCheck;
  passages?: { source: string; text: string; translation?: string; translation_withheld?:boolean }[];
  kind:
    | "agreement"
    | "emphasis"
    | "disputed"
    | "uncertain"
    | "correction"
    | "answer"
    | "overview";
  text: string;
  sources: string[];
};
export type Article = {
  context_only?: boolean;
  source_time?:string;
  change_window?:string[];
  reference_kind?:string;
  lookup_terms?:string[];
  publisher_id?:string;
  origin_basis?:"author"|"title"|"excerpt"|"publisher";
  credit_kind?:"partner"|"adaptation";
  joint_agencies?: string[];
  update_only?: boolean;
  retrospective?:boolean;
  occurrence_date?:string;
  clipped_title?: boolean;
  keywords?: string;
  related?: string[];
  reasons?:Record<string,string[]>;
  id: string;
  outlet: string;
  url: string;
  social: boolean;
  primary?: boolean;
  local_only?: boolean;
  published_at?: string;
  updated_at?: string;
  format?: "article" | "video" | "live" | "interview" | "post" | "unknown" | "";
  byline?: string;
  guid?: string;
  origin: string;
  lang: string;
  title: string;
  text: string;
  date: string;
};
export type ReadingItem = { id: string; text: string; headline: boolean; translated: boolean; translation_withheld?:boolean };
export type Story = ReadingDetails & {
  series_id?:string;
  source_reading?: ReadingItem[];
  display_lang?: string;
  summary_kind?: string;
  id: string;
  version: number;
  read_version?: number;
  insight?: {
    edition?: {headline?:string; detail?:string; previous?:string; section?:string};
    impact:"safety"|"policy"|"other";
    answers?: {kind: string; source: string; quote: string}[];
    check: FactCheck;
    brief?: { summary:string; sources:string[]; impact:string };
  };
  episode?: { key: string; step: string; rank: number };
  date: string;
  country: "IT" | "ES" | "EU" | "WORLD";
  topic: string;
  places?: string[];
  regions?: string[];
  directory?: string;
  aliases?: string[];
  possible_predecessors?: string[];
  more_history?: string[];
  history_gap?: boolean;
  tags?: string[];
  topic_key?: string;
  tag_keys?: string[];
  classification_basis?: string;
  genre?: string;
  confidence?: "high" | "medium" | "low";
  links?: { source?:string; id: string; kind: string; reason: string }[];
  title: string;
  summary: string;
  sources: Article[];
  timeline: string[];
  claims: Claim[];
};
export function editionHeadline(story:Story) {
  return story.insight?.edition?.headline || story.title;
}
export type SourceSettings = { outlets: string[]; muted: string[] };
export type TopicConnection = {from_source?:string;to_source?:string;from:string; to:string; topic:string; explanation?:string};
export type EditorialEdition = {
  day: string | null;
  items: {lead:string; members:string[]; related?:TopicConnection; continuation?:TopicConnection}[];
  connections: TopicConnection[];
};
export type Edition = {
  editorial?: EditorialEdition;
  sources?: SourceSettings | null;
  usage?: {
    cacheHits: number;
    feeds?: {
      outlet: string;
      lang: string;
      status: string;
      lastSuccess?: string | null;
      snapshotAt?: string | null;
      accepted: number;
      today: number;
      capped: boolean;
    }[];
  };
  defaultCountries?: string[];
  schedule: { lang: Language; hour: number; active?: boolean } | null;
  social: Article[];
  socialNext?:string|null;
  skipped?:{id:string;reason:"busy"|"previous_attempt"|"invalid_evidence"|"exhausted"|"unsupported"|"stale"|"model"}[];
  live: boolean;
  managed: boolean;
  events: Story[];
  budget: Budget;
  route: string | null;
};

export function filterStories(events: Story[], country: string) {
  if (country === "all") return events;
  return events.filter(
    (event) => event.country === country || !!event.places?.includes(country),
  );
}
export function timeline(events: Story[], story: Story) {
  return events
    .filter(
      (event) => story.timeline.includes(event.id) || story.id === event.id,
    )
    .sort((a, b) => published(a) - published(b) || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}
const dateFormats = new Map<Language, Intl.DateTimeFormat>();
export function date(text: string, lang: Language) {
  const instant = new Date(text);
  if (!Number.isFinite(instant.getTime())) return instant.toString();
  let format = dateFormats.get(lang);
  if (!format) {
    format = new Intl.DateTimeFormat(lang, {
      day: "numeric",
      month: "short",
      year: "numeric",
      timeZone: "UTC",
    });
    dateFormats.set(lang, format);
  }
  return format.format(instant);
}
/** A moment with its date and time, without seconds. */
export function dateTime(at: string | number | Date, lang: Language) {
  return new Date(at).toLocaleString(lang, { dateStyle: "medium", timeStyle: "short" });
}
/** Show a stored date in the reading language, or as it is when unreadable. */
export function dateLabel(text: string, lang: Language) {
  return Number.isFinite(Date.parse(text)) ? date(text, lang) : text;
}
export function originCount(story: Pick<Story, "sources">) {
  const reports = story.sources.filter(
    (s) =>
      !s.primary &&
      !s.social &&
      [s.origin, s.outlet].every(
        (value) => value.trim() && value.trim().toLowerCase() !== "unknown",
      ),
  );
  const origins = new Set(
    reports
      .map((s) => s.origin.trim().toLowerCase())
      .filter((o) => o && o !== "unknown"),
  );
  const outlets = new Set(
    reports.map((s) => s.outlet.trim().toLowerCase()).filter(Boolean),
  );
  return Math.min(origins.size, outlets.size);
}

export function originLink(raw: string) {
  try {
    const url = new URL(raw);
    return ["https:", "http:"].includes(url.protocol) &&
      !url.username &&
      !url.password
      ? url.href
      : null;
  } catch {
    return null;
  }
}

// Date-only legacy records carry no instant. Preserve their calendar day.
export function calendarDay(now: number) {
  const d = new Date(now);
  return [d.getFullYear(), d.getMonth() + 1, d.getDate()]
    .map((n) => String(n).padStart(2, "0"))
    .join("-");
}
export function published(story: Story) {
  const stamps = story.sources
    .filter((s) => s.date === story.date)
    .map((s) => Date.parse(s.published_at ?? ""))
    .filter(Number.isFinite);
  return stamps.length
    ? Math.max(...stamps)
    : Date.parse(story.date + "T00:00:00");
}
// A secondary report, translation or refreshed wire cannot move a step.
export function developmentTime(story: Story) {
  const lead = story.sources[0];
  const stamp = lead && !lead.update_only && !lead.retrospective && lead.date === story.date
    ? Date.parse(lead.published_at ?? "") : NaN;
  return Number.isFinite(stamp) ? stamp : Date.parse(story.date + "T00:00:00");
}

export function storyDay(story: Story) {
  return calendarDay(published(story));
}
export function storyDate(story: Story, lang: Language) {
  return Number.isFinite(published(story)) ? date(storyDay(story), lang) : story.date;
}
export function international(story: Story) {
  return (
    story.country === "WORLD" &&
    (story.confidence !== "low" || !!story.places?.length)
  );
}
export function headlineOnly(story: Story) {
  return !story.sources.some((s) => !s.social && s.text.trim());
}
export function leadSource(story: Story) {
  return story.sources.find((s) => s.title === story.title) ?? story.sources[0];
}
export function preview(text: string) {
  const clean = text.replace(/(?:…|\.{3})+$/u, "…");
  if (!clean.endsWith("…")) return clean;
  const last = clean.match(/^(.{50,}[.!?])\s/u);
  return last ? last[1] + " …" : clean;
}
// The publisher's language selects these words. "Kind" is common in English.
const harmed = {
  fr: [
    /(?<!\p{L})(bébés?|enfants?|nourrissons?|fillettes?|garçonnets?|jumeaux|jumelles?)(?!\p{L})/iu,
    /(?<!\p{L})(tuée?s?|tuent|meurt|meurent|morte?s?|décès|décédée?s?|assassinée?s?|agressée?s?|abus)(?!\p{L})|violen/iu,
  ],
  de: [
    /(?<!\p{L})(kind(?:er|ern|es)?|kleinkind(?:er|ern)?|babys?|säuglinge?|zwillinge?|mädchen)(?!\p{L})/iu,
    /(?<!\p{L})(tot|tote[nrs]?|tod|stirbt|sterben|starb|starben|gestorben|leichen?)(?!\p{L})|getötet|ermordet|missbrauch|misshandel/iu,
  ],
};
export function sensitive(story: Story) {
  return story.sources.some(
    (s) =>
      (s.lang === "fr" || s.lang === "de") && harmed[s.lang].every((words) => words.test(s.title.normalize("NFC"))) ||
      /(?<!\p{L})(gemelline|neonat[ioa]|bambin[ioa]|menor(?:es)?|niñ[oa]s?|beb[ée]s?|infants?|children|child|babies|baby|twins?)(?!\p{L})/iu.test(
        s.title,
      ) &&
      /mort|muer|dead|died|uccis|gett[ao]|lanciat|asesin|fallec|kill|throw|threw|abus|violent|violenz|violencia/iu.test(
        s.title,
      ),
  );
}

// Keep existing ordering within each group. Chronological order is explicit
// and must never be overridden by the comparison preference.
export function coverageSelection(
  rows: Story[],
  mode: "all" | "first" | "only",
) {
  const multiple: Story[] = [],
    remaining: Story[] = [];
  for (const story of rows)
    (originCount(story) > 1 ? multiple : remaining).push(story);
  return {
    count: multiple.length,
    stories:
      mode === "only"
        ? multiple
        : mode === "first" && multiple.length
          ? [...multiple, ...remaining]
          : rows,
  };
}

export function elapsedUpdates(a:Story,b:Story,lang:Language){
  const time=(e:Story)=>{
    const source=e.sources[0];
    return source?.update_only||source?.retrospective?NaN:Date.parse(source?.published_at??"");
  };
  const difference=Math.abs(time(a)-time(b));
  if(!Number.isFinite(difference)||difference===0)return "";
  const unit=difference>=86400000?"day":difference>=3600000?"hour":difference>=60000?"minute":"second";
  const scale={day:86400000,hour:3600000,minute:60000,second:1000}[unit];
  return new Intl.NumberFormat(lang,{style:"unit",unit,maximumFractionDigits:1}).format(difference/scale);
}

/** The hour of a report published today. Otherwise the reporting date. */
// A comparison needs the time of this headline's publisher. Another outlet
// joining its group later must not change the chronology.
export function headlineTime(story: Story, lang: Language, shownDay=story.date) {
  const lead = story.sources[0];
  if (!lead || lead.update_only || lead.retrospective || lead.date!==story.date) return "";
  const time = Date.parse(lead.published_at ?? "");
  if (!Number.isFinite(time)) return "";
  const stamp = new Date(time).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });
  return calendarDay(time)===shownDay ? stamp : dateLabel(calendarDay(time),lang)+" · "+stamp;
}

export function cardDate(story: Story, lang: Language, now = Date.now()) {
  const today = calendarDay(now);
  const at = Math.max(...story.sources
    .filter((s) => !s.social && !s.update_only && !s.retrospective && s.date === story.date)
    .map((s) => Date.parse(s.published_at ?? ""))
    .filter((time) => time <= now && calendarDay(time) === today));
  return Number.isFinite(at) && storyDay(story) === today
    ? { instant: new Date(at).toISOString(), text: new Date(at).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" }) }
    : { instant: storyDay(story), text: reportingDate(story, lang) };
}

export function reportingDate(story:Story, lang:Language) {
  const sources=story.sources.filter(s=>!s.social && s.date===story.date);
  const day=storyDate(story,lang);
  if (!sources.length) return day;
  if (sources.every(s=>s.retrospective)) {
    const label={en:"Retrospective published",it:"Retrospettiva pubblicata",es:"Retrospectiva publicada",fr:"Rétrospective publiée",de:"Rückblick veröffentlicht"}[lang];
    const dates=[...new Set(sources.map(s=>s.occurrence_date).filter(Boolean))];
    const incident={en:"Event",it:"Evento",es:"Suceso",fr:"Événement",de:"Ereignis"}[lang];
    return (dates.length===1 ? incident+" · "+dateLabel(dates[0]!,lang)+" · ":"")+label+" · "+day;
  }
  if (sources.every(s=>s.update_only||s.retrospective)) {
    const label={en:"Report updated",it:"Articolo aggiornato",es:"Artículo actualizado",fr:"Article mis à jour",de:"Bericht aktualisiert"}[lang];
    return label+" · "+day;
  }
  return day;
}
