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

// Titles and short forms that never end a sentence in the language of the voice.
const titles: Record<string, string[]> = {
  it: ["dott", "dott.ssa", "dr", "sig", "sigg", "sig.ra", "prof", "prof.ssa", "avv", "ing", "on", "sen"],
  en: ["mr", "mrs", "ms", "dr", "st", "prof", "sen", "rep", "gov", "gen"],
  es: ["sr", "sra", "sres", "dr", "dra", "prof"],
  fr: ["mm", "mme", "mmes", "mlle", "dr"],
  de: ["dr", "prof", "st", "bzw", "z"],
};
const primary = (lang: string) => lang.toLowerCase().split(/[-_]/)[0];
function unfinished(sentence: string, next: string, lang: string) {
  if (/^\p{Ll}/u.test(next)) return true;
  const word = sentence.split(/[^\p{L}.]/u).at(-1)!;
  // Initials, as in "Don J. Trump" and "S. Francisco".
  if (/^(?:\p{Lu}\.)+$/u.test(word)) return true;
  if (!word.endsWith(".")) return false;
  const short = word.slice(0, -1).toLowerCase();
  // "Art. 5" and "n. 104". Before anything else than a number these can be words.
  return /^\d/u.test(next) && ["art", "artt", "n", "nr", "no", "núm", "abs"].includes(short) ||
    !!titles[primary(lang)]?.includes(short);
}
function sentences(line: string, lang: string) {
  const result: string[] = [];
  for (const piece of line.split(/(?<=[.!?…])\s+/u)) {
    const last = result.at(-1);
    if (last !== undefined && unfinished(last, piece, lang)) result[result.length - 1] = last + " " + piece;
    else result.push(piece);
  }
  return result;
}

export function passages(text: string, lang: string) {
  const chunks: string[] = [];
  const spoken=text.replace(/\n+/gu,"\n").replace(/https?:\/\/\S*[^\s.,;:!?…)\]}»”’"']/gu,raw=>{
    try{return new URL(raw).hostname;}catch{return "";}
  });
  for (const sentence of spoken.trim().split("\n").flatMap(line => sentences(line, lang))) {
    let rest = [...sentence];
    while (rest.length > 180) {
      const boundary = rest.lastIndexOf(" ", 180);
      let length = boundary > 0 ? boundary : 180;
      for(let i=length;i>=110;i--){
        if(rest[i]===" " && /[,;:—]/u.test(rest[i-1])){length=i;break;}
      }
      const left=rest.slice(0,length).join(""),right=rest.slice(length).join("").trimStart();
      if((/\d$/u.test(left)&&/^(?:USD|EUR|GBP|CAD|CHF|€|\$|£)(?:\s|[.,;]|$)/iu.test(right))||
         (/(?:USD|EUR|GBP|CAD|CHF|€|\$|£)$/iu.test(left)&&/^\d/u.test(right))){
        const previous=left.lastIndexOf(" ");
        if(previous>0)length=previous;
      }
      chunks.push(rest.splice(0, length).join(""));
      if (rest[0] === " ") rest.shift();
    }
    if (rest.length) chunks.push(rest.join(""));
  }
  return chunks;
}
export function fitQueue<T extends {text:string}>(items:T[], minutes:number, rate:number) {
  if(!minutes)return items;
  let words=0;
  const end=items.findIndex(item=>{
    words+=item.text.trim().split(/\s+/u).length;
    return words>150*rate*minutes;
  });
  return end<0?items:items.slice(0,end);
}

export function regionalVoice<V extends Voice>(voices:V[], language:string) {
  const tag=language.toLowerCase().replace(/_/g,"-");
  const group=voiceGroups(voices).get(tag.split("-")[0]);
  return group?.find(v=>v.lang.toLowerCase().replace(/_/g,"-")===tag)??group?.[0];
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
  const narratedReports = new Map<string,string>();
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
        chunks: passages(text, target.lang),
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
        chunks: passages(text, target.lang),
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
          regionalVoice(voices,s.lang) &&
          (!single || s.lang === lang),
      )
      .sort((a, b) => score(a) - score(b))[0];
    if (!source) continue;
    const voice = regionalVoice(voices,source.lang);
    if (!voice) continue;
    narratedReports.set(story.id,source.id);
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
      chunks: passages(text, voice.lang),
    });
  }
  const byId=new Map(stories.map(s=>[s.id,s]));
  return items.map(item=>{
    const chapters:{label:string;at:number}[]=[];
    const story=byId.get(item.id)!;
    const voiceLang=primary(item.voice.lang);
    const add=(label:string,body:string)=>{
      chapters.push({label,at:item.chunks.length});
      item.chunks.push(...passages(body,voiceLang));
      item.text+="\n"+body;
    };
    if(extended){
      if(lang===voiceLang){
        const index=indexReports(story.sources);
        for(const claim of story.claims){
          if(claim.text.trim()&&!item.text.includes(claim.text)&&evidenceFor(claim,story.sources,index))
            add(translate(lang)(claim.kind),join([translate(lang)(claim.kind),claim.text]));
        }
      }
      for(const report of story.sources){
        if(report.social||report.local_only||!report.title.trim()||report.lang.toLowerCase().split(/[-_]/)[0]!==voiceLang)continue;
        if (narratedReports.get(story.id) === report.id) {
          chapters.unshift({label: report.outlet, at: 0});
          continue;
        }
        add(report.outlet,join([report.outlet,report.title,report.text.trim()!==report.title.trim()?report.text:""]));
      }
    }
    return {...item,chapters,paragraphEnds: paragraphEnds(item.text,voiceLang)};
  });
}

export function narrationSeconds(items: { text: string }[], rate: number) {
  return Math.ceil(
    (items.reduce(
      (sum, item) => sum + (item.text.trim()?item.text.trim().split(/\s+/u).length:0),
      0,
    ) *
      60) /
      (150 * rate),
  );
}

export function remainingPassage(chunks: string[], part: number, offset: number) {
  return { text: [chunks[part]?.slice(offset), ...chunks.slice(part + 1)].join(" ").trim() };
}

export function duration(seconds: number) {
  return Math.floor(seconds / 60) + ":" + String(seconds % 60).padStart(2, "0");
}

export function pronounce(text:string,lang:string){
  const code=lang.toLowerCase().split(/[-_]/)[0];
  const initials:Record<string,string[]>={en:["EU","US","UK","GDP","ECB","IMF"],it:["UE","BCE","FMI"],es:["UE","BCE","FMI"],fr:["UE","BCE","FMI"],de:["EU","EZB","IWF"]};
  return text.replace(/(?<![\p{L}\p{N}])[A-Z]{2,3}(?![\p{L}\p{N}])/gu,s=>initials[code]?.includes(s)?[...s].join(" "):s);
}
export const listenRates=[0.75,1,1.25,1.5,2];
// The choices of this device. The queue limit and the sleep timer last for one visit.
export function listenOptions(raw:string|null) {
  let saved:Record<string,unknown>={};
  try{saved=Object(JSON.parse(raw??"null"));}catch{ /* unreadable: use the defaults */ }
  return {
    rate:listenRates.find(n=>n===saved.rate)??1,
    quiet:saved.quiet===true, stopAfter:saved.stopAfter===true, extended:saved.extended===true,
    voices:Object.fromEntries(Object.entries(Object(saved.voices)).filter((v):v is [string,string]=>typeof v[1]==="string")),
  };
}
export function measuredRate(old:number,text:string,seconds:number,rate:number){
  const count=text.trim().split(/\s+/).length;
  const wpm=60*count/seconds/rate;
  return count>=5&&wpm>=50&&wpm<=350?old*0.7+wpm*0.3:old;
}
export function positionKey(id:string,version:number,lang:string,chunks:string[]){
  let hash=0;
  for(const s of chunks.join("\n"))hash=(Math.imul(hash,31)+s.codePointAt(0)!)|0;
  return [id,version,lang,hash].join("/");
}

// A repeated sentence can end one paragraph and occur inside another.
export function paragraphEnds(text:string, lang:string) {
  const ends = new Set<number>();
  let total=0;
  for (const paragraph of text.split(/\n+/)) {
    const length=passages(paragraph,lang).length;
    if (!length) continue;
    total+=length;
    ends.add(total-1);
  }
  return ends;
}
