import { developmentTime, type Story } from "./data";

const byKey = (a: string, b: string) => a < b ? -1 : a > b ? 1 : 0;

export type MapSelection = { topic?: string; from?: string; day?: string; page?: number };

// Each edge needs a single visible story carrying both labels. Grouping by
// event happens afterwards so two unrelated reports cannot invent an edge.
export function topicIndex(stories: Story[], requestedDay?: string) {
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
  return {entries, labels, options, start, days, day};
}

export function topicMap(index: ReturnType<typeof topicIndex>, selection: MapSelection) {
  const {entries, labels} = index;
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
