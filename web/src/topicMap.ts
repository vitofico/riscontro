import {eventNetwork, visibleReport} from "./eventNetwork";
import { calendarDay, developmentTime, type Article, type EditorialEdition, type TopicConnection, type Story } from "./data";

const byKey = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0;

export type MapSelection = { origin?:string; trail?:string[]; inspect?:string; edge?: string; topic?: string; from?: string; day?: string; page?: number };
export const eventTopic = "@events";
export const editionTopic = "@edition";

// The daily map is an index of the exact paths available from the reader.
// Check both endpoints after filtering. Never infer an edge from a shared desk.
export type Pair = {a:Story;b:Story;key:string;topic:string;explanation:string;fromSource?:string;toSource?:string};
type Trail = Pair & {continuation?:Pair};
function editionTrails(stories: Story[], plan?: EditorialEdition): Trail[] {
  if (!plan) return [];
  const byId = new Map(stories.map(s => [s.id, s]));
  const leads = new Set(plan.items.map(i => i.lead));
  const members = new Set(plan.items.flatMap(i=>i.members));
  const seen = new Set<string>();
  const outside = (id:string) => !leads.has(id) && !members.has(id);
  const resolve = ({from,to,topic,explanation,from_source,to_source}: TopicConnection) => {
    // Older cached editions only supplied a shared topic. Their reports
    // remain readable, but the topic alone cannot explain a connection.
    const reason=explanation?.trim();
    if (!reason) return [];
    const a=byId.get(from), b=byId.get(to);
    if (!a || !b || a===b || !topic.trim() || a.timeline.includes(to) || b.timeline.includes(from)
      || (a.episode && a.episode.key===b.episode?.key)) return [];
    if (plan.day && (a.date !== plan.day || b.date !== plan.day)) return [];
    const key = JSON.stringify([[from,to].sort(),topic]);
    if (seen.has(key)) return [];
    seen.add(key);
    return [{a,b,key,topic,explanation:reason,fromSource:from_source,toSource:to_source}];
  };
  const paths: Trail[] = plan.connections.filter(e => leads.has(e.from) && leads.has(e.to)).flatMap(resolve);
  for (const {lead, related, continuation} of plan.items) {
    if (related?.from !== lead || !outside(related.to)) continue;
    const [first] = resolve(related);
    if (!first) continue;
    // Only an explicit continuation can extend the line on screen.
    const extra = continuation?.from === related.to && continuation.topic === related.topic &&
      outside(continuation.to) ? resolve(continuation)[0] : undefined;
    paths.push({...first,continuation:extra});
  }
  return paths;
}

// Readers link only to immediate neighbors. Never skip the middle event.
export function editionPaths(stories: Story[], plan?: EditorialEdition): Pair[] {
  return editionTrails(stories,plan).flatMap(path=>path.continuation ? [path,path.continuation] : [path]);
}

// Keep the first lead and both completion groups stable. Move only a matching
// partner, and never turn a related report from outside the five into a lead.
export type LeadPair = {first:Story;last:Story;topic:string;key:string;explanation?:string};
export function pairLeads(rows: Story[], index: EditorialEdition, read: (s:Story)=>boolean) {
  const paths = editionPaths(rows,index);
  const rest = rows.slice(), ordered: Story[]=[];
  const pairs = new Map<string,LeadPair>();
  while (rest.length) {
    const first = rest.shift()!;
    ordered.push(first);
    const i=rest.findIndex(s=>read(s)===read(first) && paths.some(p=>
      p.a===first && p.b===s || p.b===first && p.a===s));
    if(i<0) continue;
    const [last]=rest.splice(i,1);
    const edge=paths.find(p=>p.a===first && p.b===last || p.b===first && p.a===last)!;
    const pair = {first,last,topic:edge.topic,key:edge.key,explanation:edge.explanation};
    pairs.set(first.id,pair);
    pairs.set(last.id,pair);
    ordered.push(last);
  }
  return {ordered,pairs};
}

// Only compare original headlines inside a published group. A shared topic,
// an episode or a translated summary is insufficient to identify two reports.
function headlinePairs(order:Story[], visible:Map<string,Story>, plan?:EditorialEdition) {
  const pairs = new Map<string,[Article,Article]>();
  for (const story of order) {
    const members = plan?.items.find(i=>i.lead===story.id)?.members ?? [];
    const originals = [story.id,...members.filter(id=>id!==story.id)]
      .flatMap(id=>visible.get(id)?.sources ?? [])
      .filter(s=>!s.social && !s.local_only && !s.context_only && !s.retrospective && !s.update_only &&
        !s.clipped_title && s.lang && s.outlet.trim() && s.title.trim() && s.url.trim());
    const first = originals[0];
    if (!first || !story.sources.includes(first)) continue;
    const second = originals.find(s=>s.id!==first.id && s.lang===first.lang &&
      s.outlet.trim().toLowerCase()!==first.outlet.trim().toLowerCase() &&
      s.title.trim().toLowerCase()!==first.title.trim().toLowerCase());
    if (second) pairs.set(story.id,[first,second]);
  }
  return pairs;
}

// Archive rows already follow developmentTime. Display the local day of
// the same lead that supplies the adjacent time, including around midnight.
export function archiveDay(story: Story) {
  const time = developmentTime(story);
  return Number.isFinite(time) ? calendarDay(time) : story.date;
}

// Each edge needs a single visible story carrying both labels. Grouping by
// event happens afterwards so two unrelated reports cannot invent an edge.
export function topicIndex(stories: Story[], requestedDay?: string, plan?: EditorialEdition) {
  const days = [...new Set(stories.map(s => s.date).filter(Boolean))].sort().reverse();
  const day = requestedDay && days.includes(requestedDay) ? requestedDay : "";
  const labels = new Map<string,string>();
  const entries = stories.filter(s => !day || s.date === day).map(story => {
    const keys = new Set<string>();
    function add(id: string | undefined, value: string | undefined) {
      const key = id?.trim() || value?.trim();
      if (!key) return;
      keys.add(key);
      if (!labels.has(key) || value?.trim()) labels.set(key, value?.trim() || key);
    }
    add(story.topic_key,story.topic);
    const count = Math.max(story.tags?.length ?? 0, story.tag_keys?.length ?? 0);
    for (let i=0; i<count; i++) add(story.tag_keys?.[i],story.tags?.[i]);
    return {story, keys, time:developmentTime(story), event:story.episode?.key ? "e:"+story.episode.key : "s:"+story.id};
  }).sort((a,b) => b.time-a.time || byKey(a.story.id, b.story.id));
  const options = [...labels.keys()].sort((a,b)=>labels.get(a)!.localeCompare(labels.get(b)!));
  const linked = new Map<string,Set<string>>();
  for (const {keys,event} of entries) if (keys.size > 1) for (const key of keys) {
    if (!linked.has(key)) linked.set(key,new Set());
    linked.get(key)!.add(event);
  }
  const start = [...linked.keys()].sort((a,b)=>linked.get(b)!.size-linked.get(a)!.size || byKey(a,b))[0] ?? "";
  // Prefer continuing from the last story while preserving the original
  // orientation of the explanation. A new component gets its own pair.
  const remaining = editionTrails(entries.map(e=>e.story),plan);
  const paths: typeof remaining = [];
  while (remaining.length) {
    const last = paths.at(-1);
    const incident = (story:Story) => remaining.find(p=>p.a===story || p.b===story);
    const next = last && (incident(last.b) ?? incident(last.a)) || remaining[0];
    paths.push(next);
    remaining.splice(remaining.indexOf(next),1);
  }
  // Use the published reading order, stable as the reader finishes stories.
  const visible = new Map(entries.filter(({story})=>story.date===plan?.day).map(({story})=>[story.id,story]));
  const leads = plan?.items.flatMap(({lead})=>visible.get(lead) ?? []) ?? [];
  const order = plan ? pairLeads(leads,plan,()=>false).ordered : [];
  const positions = new Map(order.map((story,i)=>[story.id,i+1]));
  const comparisons = headlinePairs(paths.length ? [] : order,visible,plan);
  // Only an explicit episode or published event membership can join reports.
  // Never bring a filtered story back from the editorial plan.
  const owners = new Map<string,string>();
  for (const item of plan?.items ?? []) {
    const lead = visible.get(item.lead);
    if (!lead) continue;
    const key = lead.episode?.key ? "e:"+lead.episode.key : "s:"+lead.id;
    for (const id of item.members) owners.set(id,key);
  }
  const buckets = new Map<string,Story[]>();
  for (const {story,event} of entries) {
    if (!story.sources.some(visibleReport)) continue;
    const key = story.episode?.key ? event : owners.get(story.id) ?? event;
    if (!buckets.has(key)) buckets.set(key,[]);
    buckets.get(key)!.push(story);
  }
  const roots = [...buckets].map(([key,members])=>{
    const lead = members.find(s=>positions.has(s.id)) ?? members.filter(s=>s.episode?.rank===2).at(-1) ?? members[0];
    const multiple = members.length>1 || lead.sources.filter(visibleReport).length>1;
    return {key, lead, members, priority:positions.get(lead.id) ?? order.length+(multiple ? 1 : 2)};
  }).sort((a,b)=>a.priority-b.priority);
  const network=eventNetwork(roots,paths.flatMap(p=>p.continuation ? [p,p.continuation] : [p]));
  roots.sort((a,b)=>Number(!!network.get(b.key)?.length)-Number(!!network.get(a.key)?.length));
  return {entries, labels, options, start, days, day, paths, order, positions, comparisons, roots, network, editionDay:plan?.day};
}

// A marker on an individual story needs a citation on that very story.
// Neither a sibling's link nor a shared topic is evidence for it.
export function readerLinks(stories:Story[], plan?:EditorialEdition) {
  const links=new Map<string,{root:string;inspect:string;count:number}>();
  if (!plan) return links;
  // A reciprocal edge always has two linked rows. Keep the published leads
  // as well, so grouped stories resolve to the same event keys as Explore.
  const leads=new Set(plan.items.map(item=>item.lead));
  const rows=stories.filter(s=>s.links?.length || leads.has(s.id));
  if (!rows.some(s=>s.links?.length)) return links;
  const {roots,network}=topicIndex(rows,undefined,plan);
  for (const root of roots) for (const edge of network.get(root.key) ?? []) {
    if (!edge.kind) continue;
    const id=edge.here.story.id;
    const current=links.get(id);
    if (current) current.count++;
    else links.set(id,{root:root.key,inspect:edge.key,count:1});
  }
  return links;
}

// Opening a link from the cover and paging through Connections use the
// very same cited edge. Cover items may be in reverse reading order.
export function connectionFor(index:ReturnType<typeof topicIndex>, pair:Pair, origin=pair.a.id) {
  const root=index.roots.find(r=>r.members.some(story=>story.id===origin));
  const edge=root && index.network.get(root.key)?.find(link=>link.topic===pair.topic &&
    link.here.story.id===origin && (link.there.story===pair.a || link.there.story===pair.b));
  return root && edge ? {root, edge} : undefined;
}

export function topicMap(index: ReturnType<typeof topicIndex>, selection: MapSelection) {
  const {entries, labels, paths, order} = index;
  if (selection.origin && selection.edge) {
    const pair=paths.flatMap(p=>p.continuation ? [p,p.continuation] : [p]).find(p=>p.key===selection.edge);
    const connection=pair && connectionFor(index,pair,selection.origin);
    if (connection) selection={topic:eventTopic,edge:connection.root.key,inspect:connection.edge.key};
  }
  if (selection.topic===eventTopic && index.roots.length) {
    const page = Math.max(0,index.roots.findIndex(root=>root.key===selection.edge));
    const rows = index.roots[page].members;
    return {topic:eventTopic, trail:selection.trail, inspect:selection.inspect, from:"", rows, total:rows.length, pages:index.roots.length, page, nodes:[], path:undefined};
  }
  if (order.length && (selection.topic == null || selection.topic === editionTopic)) {
    const page = Math.max(0,paths.findIndex(path=>path.key===selection.edge ||
      (path.continuation && path.continuation.key===selection.edge)));
    const path = paths[page];
    const rows = path ? [path.a,path.b] : order.filter(s=>index.comparisons.has(s.id));
    if (path?.continuation) rows.push(path.continuation.b);
    return {topic:editionTopic, inspect:selection.inspect, from:"", rows, total:rows.length, pages:paths.length, page, nodes:[], path};
  }
  const topic = selection.topic === "" || labels.has(selection.topic ?? "") ? selection.topic! : index.start;
  const all = new Map<string,Story>();
  const adjacent = new Map<string,Map<string,Story>>();
  for (const {story,keys,event} of entries) {
    if (topic && !keys.has(topic)) continue;
    if (!all.has(event)) all.set(event,story);
    for (const key of keys) if (key !== topic) {
      if (!adjacent.has(key)) adjacent.set(key,new Map());
      const rows = adjacent.get(key)!;
      if (!rows.has(event)) rows.set(event,story);
    }
  }
  const from = topic && selection.from && adjacent.has(selection.from) ? selection.from : "";
  const neighbors = [...adjacent].map(([key,rows])=>({key,label:labels.get(key)!,count:rows.size}))
    .sort((a,b)=>b.count-a.count || byKey(a.key,b.key));
  // Keep the way back in the same position while paging through other topics.
  const back = neighbors.filter(node => node.key === from);
  const others = neighbors.filter(node => node.key !== from);
  const size = 4 - back.length;
  const pages = Math.max(1, Math.ceil(others.length / size));
  const page = (selection.page ?? 0) % pages;
  const nodes = back.concat(others.slice(page * size, (page + 1) * size));
  const rows = [...(adjacent.get(from) ?? all).values()];
  return {topic,from,rows,total:all.size,pages,page,nodes,path:undefined};
}
