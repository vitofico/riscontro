import { developmentTime, type EditorialEdition, type Story } from "./data";

const byKey = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0;

export type MapSelection = { topic?: string; from?: string; day?: string; page?: number };
export const editionTopic = "@edition";

// The daily map is an index of the exact paths available from the reader.
// Check both endpoints after filtering. Never infer an edge from a shared desk.
export function editionPaths(stories: Story[], plan?: EditorialEdition) {
  if (!plan) return [];
  const byId = new Map(stories.map(s => [s.id, s]));
  const leads = new Set(plan.items.map(i => i.lead));
  const paths = plan.connections.filter(e => leads.has(e.from) && leads.has(e.to));
  for (const {lead, related} of plan.items) {
    if (related?.from === lead && !leads.has(related.to)) paths.push(related);
  }
  return paths.flatMap(({from,to,topic}) => {
    const a=byId.get(from), b=byId.get(to);
    if (!a || !b || a===b || !topic.trim() || a.timeline.includes(to) || b.timeline.includes(from)
      || (a.episode && a.episode.key===b.episode?.key)) return [];
    return [{a,b,topic}];
  });
}

// Keep the first lead and both completion groups stable. Move only a matching
// partner, and never turn a related report from outside the five into a lead.
export type LeadPair = {first:Story;last:Story;topic:string};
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
    const pair = {first,last,topic:edge.topic};
    pairs.set(first.id,pair);
    pairs.set(last.id,pair);
    ordered.push(last);
  }
  return {ordered,pairs};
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
  const paths = new Map<string,Set<Story>>();
  for (const {a,b,topic} of editionPaths(entries.map(e=>e.story),plan)) {
    if (!paths.has(topic)) paths.set(topic,new Set());
    paths.get(topic)!.add(a).add(b);
  }
  // Use the published reading order, stable as the reader finishes stories.
  const visible = new Map(entries.map(({story})=>[story.id,story]));
  const leads = plan?.items.flatMap(({lead})=>visible.get(lead) ?? []) ?? [];
  const order = plan ? pairLeads(leads,plan,()=>false).ordered : [];
  const positions = new Map(order.map((story,i)=>[story.id,i+1]));
  // An edition with no explicit paths is still a better starting point
  // than the most syndicated topic in the archive. A section is a filter,
  // never a connection. Only include the visible leads, in edition order.
  const groups = new Map(paths);
  if (!paths.size && plan && (!day || day === plan.day)) {
    for (const story of order) {
      if (story.date !== plan.day) continue;
      const section = story.insight?.edition?.section?.trim() || story.topic.trim();
      if (!section) continue;
      if (!groups.has(section)) groups.set(section,new Set());
      groups.get(section)!.add(story);
    }
  }
  return {entries, labels, options, start, days, day, paths, groups, positions, editionDay:plan?.day};
}

export function topicMap(index: ReturnType<typeof topicIndex>, selection: MapSelection) {
  const {entries, labels} = index;
  if (index.groups.size && (selection.topic == null || selection.topic === editionTopic)) {
    const groups = [...index.groups];
    const pages = Math.ceil(groups.length / 4);
    const page = (selection.page ?? 0) % pages;
    const nodes = groups.slice(page*4,page*4+4).map(([key,rows])=>({key,label:key,count:rows.size}));
    const from = nodes.find(n=>n.key===selection.from)?.key ?? nodes[0].key;
    const rows = [...index.groups.get(from)!];
    return {topic:editionTopic, from, rows, total:rows.length, pages, page, nodes};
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
  return {topic,from,rows,total:all.size,pages,page,nodes};
}
