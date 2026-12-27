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

import type { ExportOptions } from "./offline";

export function inSaveRange(story:Story, days:Profile["savedDays"], from:string, to:string){
  return (!from&&!to)||storyIds(story).some(id=>{
    const day=days?.[id];
    return !!day&&(!from||day>=from)&&(!to||day<=to);
  });
}
function contentKey(lang:Language, options:ExportOptions){
  const flags=Number(!!options.current)+2*Number(!!options.noUrls)+4*Number(!!options.revisit)+8*Number(!!options.neutral);
  return flags?lang+"-"+flags:lang;
}

export function needsExport(story: Story, history: Profile["exports"], lang: Language, options:ExportOptions={}) {
  const key=contentKey(lang,options);
  return !storyIds(story).some(id => {
    const item = history?.[id];
    return typeof item === "object" && item[key] === story.version;
  });
}

export function recordExport(profile: Profile, downloaded: Story[], lang: Language, options:ExportOptions={}) {
  const saved = new Set(profile.saved);
  const versions = new Map(Object.entries(profile.exports ?? {}).filter(([id]) => saved.has(id)));
  for (const story of downloaded) {
    const ids=storyIds(story).filter(id=>saved.has(id));
    if(!ids.length)continue;
    const merged:Partial<Record<string,number>>={};
    for (const id of ids.reverse()) {
      const prior=versions.get(id);
      versions.delete(id);
      if(typeof prior==="object")Object.assign(merged,prior);
    }
    merged[contentKey(lang,options)]=story.version;
    versions.set(ids[ids.length-1],merged);
  }
  return Object.fromEntries([...versions].slice(-500));
}

export function currentReports(stories: Story[]) {
  return new Set(stories.flatMap(story =>
    story.sources.filter(s => !s.social).map(s => s.id)
  )).size;
}

export function selectionChanges(selected:Story[],history:Profile["exports"],lang:Language,options:ExportOptions){
  const key=contentKey(lang,options);
  const old=new Map<string,number>();
  for(const [id,versions] of Object.entries(history??{})){
    if(typeof versions==="object"&&versions[key]!=null)old.set(id,versions[key]);
  }
  const added:string[]=[],revised:string[]=[];
  for(const story of selected){
    const ids=storyIds(story).filter(id=>old.has(id));
    if(!ids.length)added.push(story.id);
    else if(!ids.some(id=>old.get(id)===story.version))revised.push(story.id);
    ids.forEach(id=>old.delete(id));
  }
  return {added,revised,removed:[...old.keys()]};
}
