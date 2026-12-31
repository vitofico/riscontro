import {developmentTime, type Story} from "./data";
import type {Coverage} from "./EventCoverage";
import {unfinished} from "./progress";
import {lastRead, record, storyIds, type Profile, type Question} from "./profile";

export type Part = {steps: Story[]; members: Story[]};
export type ReadingPlan = {changes: boolean; parts: Part[]};

export function readingText(story:Story) {
  const summary = story.summary_kind !== "metadata" && story.summary_kind !== "related" && story.summary.trim();
  const report = story.sources.find(s=>!s.social && !s.context_only && s.text?.trim());
  const text = story.insight?.edition?.detail || story.insight?.brief?.summary || summary || report?.text?.trim();
  return text && text !== story.title.trim() ? text : "";
}

export function readingPlan(rows:Story[], groups:Map<string,Coverage>, profile:Profile, single=false):ReadingPlan {
  const changed:Part[] = [], fresh:Part[] = [];
  const seen = new Set<string>();
  for (const row of rows) {
    const group = row.episode && groups.get(row.episode.key);
    if (group && row.episode) {
      if (seen.has(row.episode.key)) continue;
      seen.add(row.episode.key);
    }
    const previous = lastRead(profile,row);
    const members = group?.members ?? [row];
    const updates = group?.updates ?? (previous && previous.version !== (row.read_version ?? row.version) ? [row] : []);
    if (!single && !profile.paused && updates.length) {
      changed.push({members,steps:[...updates].reverse()});
    } else if (fresh.length < 5 && (single || profile.paused || !(group?.caughtUp ?? previous))) {
      fresh.push({members,steps:group?.developments.length ? [...group.developments].reverse() : [row]});
    }
  }
  return changed.length ? {changes:true,parts:changed} : {changes:false,parts:fresh};
}

export function minutes(plan:ReadingPlan) {
  const words = plan.parts.flatMap(p=>p.steps).reduce((n,s) =>
    n + 12 + (s.title+" "+readingText(s)).trim().split(/\s+/).length,0);
  return Math.max(1,Math.ceil(words/180));
}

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

// A newer revision and a saved long-form article both take precedence.
export function finishPart(part:Part,events:Story[],profile:Profile) {
  if (profile.paused) return profile;
  const current=new Map(events.map(s=>[s.id,s.read_version??s.version]));
  const at=Date.now();
  return part.members.reduce((p,row)=>{
    const version=row.read_version??row.version;
    if (current.get(row.id)!==version || lastRead(p,row)?.version===version || unfinished(p,row)?.article) return p;
    return record(p,row,at);
  },profile);
}
