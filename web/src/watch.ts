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
const index = new WeakMap<Story, Map<string, string>>();
function corpus(story: Story,rule?:WatchRule) {
  let texts = index.get(story);
  if (!texts) index.set(story, texts = new Map());
  const scope = `${!!rule?.titles} ${!!rule?.accents}`;
  const found = texts.get(scope);
  if (found !== undefined) return found;
  const text = (rule?.titles?[story.title,...story.sources.filter(s=>!s.social).map(s=>s.title)]:[
    story.topic,
    ...(story.tags ?? []),
    ...(story.tag_keys ?? []),
    ...(story.places ?? []),
    ...(story.regions ?? []),
    story.genre ?? "",
    story.title,
    story.summary,
    ...story.sources.filter((s) => !s.social).flatMap((s) => [s.title, s.text]),
  ])
    .map((field) => " " + literal(field,rule) + " ")
    .join("\n");
  texts.set(scope, text);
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

export type WatchRule={titles?:boolean;accents?:boolean;country?:string;aliases?:string[];resume?:string};
export type WatchRules=Record<string,WatchRule>;
const literal=(s:string,r?:WatchRule)=>r?.accents?s.toLowerCase().normalize("NFC").replace(/[^\p{L}\p{N}\p{M}]+/gu," ").trim():words(s);
export function cleanWatches(list:string[],rules?:Record<string,WatchRule|undefined>){
  const out:WatchRules=Object.create(null);
  for(const name of list){
    if(!rules||!Object.hasOwn(rules,name))continue;
    const r=rules[name];
    if(!r)continue;
    const aliases=watched(r.aliases,5);
    const rule={
      ...(r.titles===true&&{titles:true}),...(r.accents===true&&{accents:true}),
      ...(typeof r.country==="string"&&["IT","ES","EU","WORLD"].includes(r.country)&&{country:r.country}),
      ...(typeof r.resume==="string"&&/^\d{4}-\d\d-\d\d$/.test(r.resume)&&Number.isFinite(Date.parse(r.resume))&&new Date(r.resume).toISOString().slice(0,10)===r.resume&&{resume:r.resume}),
      ...(aliases.length&&{aliases})
    };
    if(Object.keys(rule).length)out[name]=rule;
  }
  return Object.keys(out).length?out:undefined;
}
function hits(story:Story,rules?:WatchRules,now=Date.now()){
  return ({phrase,key}:{phrase:string;key:string})=>{
    const r=rules&&Object.hasOwn(rules,phrase)?rules[phrase]:undefined;
    if(!r)return corpus(story).includes(key);
    if(r.resume && new Date(now).toISOString().slice(0,10)<r.resume)return false;
    if(r.country && story.country!==r.country && !story.places?.some(p=>p===r.country))return false;
    const text=corpus(story,r);
    return [phrase,...(r.aliases??[])].some(s=>text.includes(" "+literal(s,r)+" "));
  };
}
export function matchWatch(watch:string[], story:Story,rules?:WatchRules,now=Date.now()){
  if(!watch.length)return;
  return compiled(watch).find(hits(story,rules,now))?.phrase;
}
export function matchWatches(watch:string[],story:Story,rules?:WatchRules){
  return compiled(watch).filter(hits(story,rules)).map(x=>x.phrase);
}
