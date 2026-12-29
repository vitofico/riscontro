import { storyDay, type Story } from "./data";

const countries: Record<Story["country"], string[]> = {
  ES: ["España", "Spain", "Spagna", "Espagne", "Spanien"],
  IT: ["Italia", "Italy", "Italie", "Italien"],
  EU: [
    "UE",
    "European Union",
    "Unione Europea",
    "Unión Europea",
    "Union européenne",
    "Europäische Union",
  ],
  WORLD: ["Mondo", "Mundo", "World", "Monde", "Welt"],
};
export const normalize = (text: string) =>
  text
    .normalize("NFKD")
    .replace(/[‘’ʼ]/g, "'")
    .replace(/[“”«»]/g, '"')
    .replace(/\s+/gu, " ")
    .replace(/\p{M}/gu, "")
    .toLowerCase();
// Keep search expansion narrow. Distinct card IDs are matched only once,
// even when several language variants contain the same term.
const equivalents = new Map(
  [
    ["gobernabilidad", "governance", "governabilita"],
    ["manovra", "bilancio", "budget", "presupuesto", "haushalt"],
    [
      "congreso",
      "congress",
      "parlamento",
      "parliament",
      "parlement",
      "parlament",
    ],
    [
      "healthcare",
      "health",
      "sanita",
      "salute",
      "salud",
      "sanidad",
      "sante",
      "gesundheit",
    ],
    ["tregua", "ceasefire", "truce", "treve", "waffenruhe"],
    ["migration", "migracion", "migrazione", "migraciones", "migrazioni"],
    ["education", "educacion", "istruzione", "bildung"],
    [
      "affitti",
      "affitto",
      "alquiler",
      "alquileres",
      "rent",
      "rents",
      "loyer",
      "loyers",
      "miete",
      "mieten",
    ],
    ["energia", "energy", "energie"],
    ["ambiente", "environment", "environnement", "umwelt"],
    ["trade", "commercio", "comercio", "commerce", "handel"],
    ["justice", "justicia", "giustizia", "justiz"],
    ["tecnologia", "technology", "technologie"],
    ["cybersecurity", "cybersicurezza", "ciberseguridad"],
    ["politics", "politica", "politique", "politik"],
    ["markets", "mercati", "mercados", "marches", "markte"],
    ["economy", "economia", "economie", "wirtschaft"],
  ].flatMap((row) => row.map((word) => [word, row] as const)),
);
// Editions replace story objects on refresh. Never retain a previous
// reader's catalogue, and invalidate local-day fields after a zone change.
const searchIndexes = new WeakMap<
  Story,
  {
    day: string;
    corpus: string;
    origins: string[];
    hosts: string[];
    headlines:string[];
    tokens: Set<string>;
  }
>();
function searchIndex(e: Story) {
  const day = storyDay(e);
  const cached = searchIndexes.get(e);
  if (cached?.day === day) return cached;
  const reports = e.sources.filter((s) => !s.social);
  const origins = reports.map((s) => normalize(s.origin));
  const hosts = reports.flatMap((s) => {
    try {
      return [new URL(s.url).hostname.toLowerCase()];
    } catch {
      return [];
    }
  });
  const corpus = normalize(
    [
      e.topic,
      e.country,
      ...countries[e.country],
      day,
      e.genre ?? "",
      ...(e.places ?? []),
      ...(e.regions ?? []),
      ...(e.tags ?? []),
      ...(e.tag_keys ?? []),
      e.title,
      e.summary,
      ...reports.flatMap((s) => [s.outlet, s.title, s.text]),
    ].join("\u0000"),
  );
  const tokens = new Set(corpus.split(/[^\p{L}\p{N}]+/u));
  const index = { day, corpus, tokens, origins, hosts, headlines:reports.map(s=>normalize(s.title)) };
  searchIndexes.set(e, index);
  return index;
}

type Index = ReturnType<typeof searchIndex>;
type Predicate = (index: Index) => boolean;

function validHost(value:string){
  if (!value || /[\s/?#@:]/u.test(value)) return "";
  try {
    const host=new URL("https://"+value).hostname.replace(/\.$/,"");
    return host.includes(".") && host.split(".").every(label=>/^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/i.test(label)) ? host:"";
  }catch{return "";}
}
function term(value: string): Predicate {
  if(value.startsWith("word:"))return index=>index.tokens.has(value.slice(5));
  if(value.startsWith("headline:"))return index=>index.headlines.some(t=>t.includes(value.slice(9).replace(/^"|"$/g,"")));
  if(value.startsWith("date:")){
    const [start,end=start,...extra]=value.slice(5).split("..");
    if(extra.length||![start,end].every(day=>/^\d{4}-\d{2}-\d{2}$/.test(day)&&Number.isFinite(Date.parse(day))&&new Date(day).toISOString().slice(0,10)===day))return ()=>false;
    return index=>index.day>=start&&index.day<=end;
  }

  if (value.startsWith('"') && value.endsWith('"')) {
    const phrase = value.slice(1, -1).trim();
    return (index) => index.corpus.includes(phrase);
  }
  if (value.startsWith("origin:"))
    return (index) => index.origins.includes(value.slice(7).replace(/^"|"$/g,""));
  if (value.startsWith("host:")) {
    const host=validHost(value.slice(5));
    return (index) =>
      !!host && index.hosts.some((h) => h === host || h.endsWith("." + host));
  }
  const words = /^\d{4}-\d{2}-\d{2}$/.test(value)
    ? [value]
    : value.split(/\p{Pd}+/u).filter(Boolean);
  return ({ tokens, corpus }) =>
    words.every(
      (word) =>
        tokens.has(word) ||
        (word.length > 2 && !/^\d+$/.test(word) && corpus.includes(word)) ||
        !!equivalents.get(word)?.some((w) => tokens.has(w)),
    );
}

// Uppercase operators keep ordinary Italian and Spanish conjunctions searchable.
const alternative = new Set(["OR","O","OU","ODER"]);
function tokenize(query:string){
  return query.replace(/−/g,"-").replace(/[“”«»]/g,'"')
    .replace(/"[^"]*"|\bmedio\s+ambiente\b/giu, part=>part.startsWith('"')?part:"ambiente")
    .match(/-?(?:(?:origin|headline):)?"[^"]+"|[()]|[^\s()]+/giu)??[];
}

export function diagnostics(query:string){
  const words=tokenize(query);
  return {
    quote:(query.match(/["“”«»]/g)?.length??0)%2===1,
    host:words.some(w=>/^-?host:/i.test(w)&&!validHost(w.slice(w.indexOf(":")+1))),
    preview:words.map(w=>alternative.has(w)?" ∨ ":w.startsWith("-")?"¬ "+w.slice(1):w).join(" "),
  };
}

export function compileQuery(query:string){
  const tokens=tokenize(query);
  if(!tokens.length)return null;
  let at=0;
  function branch(depth:number):Predicate{
    const groups:Predicate[][]=[[]];
    while(at<tokens.length){
      const raw=tokens[at++];
      if(raw===")"){
        if(depth)break;
        continue;
      }
      if(raw==="("){
        if(depth>=12){at=tokens.length;return ()=>false;}
        groups.at(-1)!.push(branch(depth+1));
        continue;
      }
      if(alternative.has(raw)){
        if(groups.at(-1)!.length)groups.push([]);
        continue;
      }
      const negative=raw.startsWith("-")&&raw.length>1;
      const token=negative?raw.slice(1):raw;
      const test=term(/^host:/i.test(token)?token.toLowerCase():normalize(token));
      groups.at(-1)!.push(negative?index=>!test(index):test);
    }
    return index=>groups.some(group=>group.length&&group.every(test=>test(index)));
  }
  const matches=branch(0);
  return (story:Story)=>matches(searchIndex(story));
}

export function suggestions(events:Story[]){
  const counts=new Map<string,number>();
  for(const story of events){
    for(const origin of new Set(searchIndex(story).origins)){
      if(origin && origin!=="unknown"&&!origin.includes('"')) counts.set(origin,(counts.get(origin)??0)+1);
    }
  }
  const example=events[0];
  const word=example?.title.match(/[\p{L}]{3,}/u)?.[0];
  const source=example&&searchIndex(example).headlines[0]?.match(/[\p{L}]{3,}/u)?.[0];
  const values=example?["date:"+storyDay(example),word&&"word:"+word,source&&"headline:"+source]:[];
  return {values:values.filter((s):s is string=>!!s&&!!compileQuery(s)?.(example)),
          origins:[...counts].sort((a,b)=>b[1]-a[1])};
}

// An unfinished origin: term at the end of the search, with or without quotes.
const originTerm=/(-?)origin:(?:["“”«»]([^"“”«»]*)|([^\s"“”«»]*))$/iu;
export function suggestOrigins(query:string, origins:[string,number][]) {
  const term=originTerm.exec(query);
  const start=normalize(term?.[2]??term?.[3]??"").trimStart();
  return origins.filter(([origin])=>origin.startsWith(start)).slice(0,5);
}
export function withOrigin(query:string, origin:string) {
  const term=originTerm.exec(query);
  return [query.slice(0,term?.index).trimEnd(),(term?.[1]??"")+'origin:"'+origin+'"'].filter(Boolean).join(" ");
}

// Find a normalised text and return it in its original spelling.
function locate(text:string, part:string) {
  if(!part||!normalize(text).includes(part))return;
  let plain="";
  const spans:[number,number][]=[];
  for(const {0:piece,index} of text.matchAll(/\s+|\S\p{M}*/gu)){
    const key=normalize(piece);
    plain+=key;
    for(let i=0;i<key.length;i++)spans.push([index,index+piece.length]);
  }
  const at=plain.indexOf(part);
  if(at<0)return;
  const start=spans[at][0];
  return {at:start, word:text.slice(start,spans[at+part.length-1][1])};
}

// The text a search term looks for. Origins, hosts and dates name no words.
function wanted(input:string) {
  const key=normalize(input);
  const prefix=/^(?:word|headline|origin|host|date):/.exec(key)?.[0];
  if(prefix&&!["word:","headline:"].includes(prefix))return [];
  const value=key.slice(prefix?.length??0);
  const phrase=prefix==="headline:"||value.startsWith('"')?value.replace(/^"|"$/g,"").trim():undefined;
  const parts=/^\d{4}-\d{2}-\d{2}$/.test(value)?[value]:value.split(/\p{Pd}+/u).filter(Boolean);
  return [{input, prefix, value, phrase, parts}];
}

// Show an actual contributing term, preserving the publisher’s spelling.
// Do not display private excerpts or social leads in search explanations.
export function searchHit(story:Story,query:string) {
  const values=tokenize(query).filter(w=>!alternative.has(w)&&!w.startsWith("-")&&!["(",")"].includes(w)).flatMap(wanted);
  const articles=story.sources.filter(a=>!a.social&&!a.local_only);
  const fields=[
    ...(!story.sources.some(a=>a.local_only)?[{text:story.title,title:true},{text:story.summary,title:false}]:[]),
    ...articles.map(a=>({text:a.title,title:true,outlet:a.outlet})),
    ...articles.map(a=>({text:a.text,title:false,outlet:a.outlet}))
  ].sort((a,b)=>Number(b.title)-Number(a.title));
  for(const field of fields){
    if(!field.text)continue;
    const tokens=[...field.text.matchAll(/[\p{L}\p{N}\p{M}]+/gu)].map(m=>({at:m.index,word:m[0],key:normalize(m[0])}));
    for(const {input,prefix,value,phrase,parts} of values){
      if(prefix==="headline:"&&!(field.title&&"outlet" in field))continue;
      let synonym="";
      let found=phrase!==undefined?locate(field.text,phrase):tokens.find(t=>t.key===value);
      if(!found&&phrase===undefined&&prefix!=="word:"){
        found=tokens.find(t=>equivalents.get(value)?.includes(t.key));
        if(found)synonym=input;
        else{
          const place=(part:string)=>tokens.find(t=>t.key===part)??(part.length>2&&!/^\d+$/.test(part)?locate(field.text,part):undefined);
          // "19 dead" alone is no match for covid-19: every part has to be there.
          const places=parts.map(place);
          found=place(value)??(places.every(Boolean)?places[0]:undefined);
        }
      }
      if(!found)continue;
      const {at,word}=found, end=at+word.length;
      return {
        title:field.title, label:"outlet" in field?String(field.outlet):"", synonym,
        before:(at>36?"…":"")+field.text.slice(Math.max(0,at-36),at),
        word, after:field.text.slice(end,end+48)
      };
    }
  }
}
