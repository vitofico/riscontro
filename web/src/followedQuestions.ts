import {developmentTime, type Story} from "./data";
import {storyIds, type Question} from "./profile";

export function matchesQuestion(q:Question, story:Story) {
  return storyIds(story).includes(q.id) || (!!q.event && q.event === story.episode?.key);
}

// Resolve from today's visible sources every time. A withdrawn or muted quote
// must disappear, even if a previous edition had already answered the question.
export function resolveQuestion(q:Question, events:Story[]) {
  const root = events.find(s=>s.id===q.id) ?? events.find(s=>s.aliases?.includes(q.id));
  const key = root?.episode?.key ?? q.event;
  // A delayed reprint must not outrank a later decision or correction.
  const groups = new Map<string,{rows:Story[],time:number}>();
  for (const s of events) {
    if (s!==root && (!key || s.episode?.key!==key)) continue;
    const name=s.episode?.step ?? "";
    const group=groups.get(name) ?? {rows:new Array<Story>(),time:Infinity};
    group.rows.push(s);
    group.time=Math.min(group.time,developmentTime(s));
    groups.set(name,group);
  }
  const steps=[...groups.values()].sort((a,b)=>b.time-a.time);
  for (const {rows} of steps) {
    if (rows.some(s=>["conflict","correction"].includes(s.insight?.check.status ?? ""))) break;
    for (const s of rows) {
      const hint = s.insight?.answers?.find(a=>a.kind===q.kind);
      if (!hint?.quote.trim()) continue;
      const source = rows.flatMap(r=>r.sources).find(r=>r.id===hint.source &&
        !r.social && !r.local_only && !r.context_only && r.text?.includes(hint.quote));
      if (source) return {story:s, answer:{source,quote:hint.quote}};
    }
  }
  return {story:root ?? steps[0]?.rows[0], answer:undefined};
}
