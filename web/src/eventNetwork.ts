import {originLink, type Article, type Story} from "./data";
import type {Pair} from "./topicMap";

export type EventRoot = {key:string; lead:Story; members:Story[]};
export type Citation = {story:Story; source:Article};
export type EventEdge = {
  key:string; target:EventRoot; here:Citation; there:Citation;
  topic:string; explanation:string; kind?:string; reason?:string;
};
export function visibleReport(s:Article) {
  return !!s.id.trim() && !!s.title.trim() && !!s.outlet.trim() && !s.social && !s.context_only && !s.local_only;
}

export function reportsFor(root:EventRoot) {
  const reports = new Map<string,Citation>();
  for (const story of [root.lead,...root.members]) for (const source of story.sources) {
    if (visibleReport(source) && !reports.has(source.id)) reports.set(source.id,{story,source});
  }
  return [...reports.values()];
}

// Older single-report cards are unambiguous. Never replace a missing citation
// with a different story in the same event, even when both share a headline.
function cited(story:Story, id?:string):Citation|undefined {
  const source=id ? story.sources.find(s=>s.id===id) : story.sources.length===1 ? story.sources[0] : undefined;
  if (!source || !visibleReport(source) || source.clipped_title || source.retrospective || source.update_only) return;
  return {story,source};
}
const reasons=new Set(["budget","decree","membership","truce","visit","walkout","policy","reversal","coverage"]);
const inverse:Record<string,string[]> = {
  "follow-up":["background"], background:["follow-up","reaction"], reaction:["background"], related:["related"]
};

export function eventNetwork(roots:EventRoot[], pairs:Pair[]) {
  const owners=new Map<string,EventRoot>(), stories=new Map<string,Story>();
  const network=new Map<string,EventEdge[]>();
  for (const root of roots) {
    network.set(root.key,[]);
    for (const story of root.members) {
      owners.set(story.id,root);
      stories.set(story.id,story);
    }
  }
  const seen=new Set<string>();
  function connect(a:Story,b:Story,left:string|undefined,right:string|undefined,
    topic:string,explanation:string,kind?:string,reverse?:string,reason?:string) {
    const first=owners.get(a.id), second=owners.get(b.id);
    if (!first || !second || first===second || !!left!==!!right) return;
    const here=cited(a,left), there=cited(b,right);
    if (!here || !there || here.source.id===there.source.id) return;
    const url=originLink(here.source.url);
    if (url && url===originLink(there.source.url)) return;
    const key=JSON.stringify([[first.key,second.key].sort(),topic,reason]);
    if (seen.has(key)) return;
    seen.add(key);
    const common={key,topic,explanation,reason};
    network.get(first.key)!.push({...common,target:second,here,there,kind});
    network.get(second.key)!.push({...common,target:first,here:there,there:here,kind:reverse});
  }
  for (const p of pairs) connect(p.a,p.b,p.fromSource,p.toSource,p.topic,p.explanation);
  for (const a of stories.values()) for (const link of a.links ?? []) {
    const b=stories.get(link.id);
    if (!b || !a.timeline.includes(b.id) || !b.timeline.includes(a.id) ||
        !reasons.has(link.reason) || !Object.hasOwn(inverse,link.kind)) continue;
    const back=b.links?.find(l=>l.id===a.id && l.reason===link.reason && inverse[link.kind].includes(l.kind));
    if (back) connect(a,b,link.source,back.source,"","",link.kind,back.kind,link.reason);
  }
  return network;
}
