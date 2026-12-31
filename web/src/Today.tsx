import {editionHeadline,originLink,developmentTime,type Language,type Story} from "./data";
import {lastRead,activeThread,type Profile} from "./profile";
import {matchWatch} from "./watch";
import {deskCopy} from "./deskCopy";
import {SourceLink} from "./SourceLink";
import {Verification} from "./Verification";
import type {EditorialEdition} from "./data";
import {editionPaths} from "./topicMap";

type Groups = ReadonlyMap<string,{members:Story[]; developments:Story[]}>;

export function TopicLinks({edition,story,events,open,skip}:{
  skip?:string;
  edition?:EditorialEdition; story:Story; events:Story[]; open:(id:string)=>void
}) {
  if (!edition?.items.some(i=>i.lead===story.id)) return null;
  const paths=editionPaths(events,edition).flatMap(({a,b,topic})=>{
    const row=a.id===story.id ? b : b.id===story.id ? a : undefined;
    if (!row || row.id===skip || story.timeline.includes(row.id)) return [];
    return [<button key={row.id} type="button" onClick={()=>open(row.id)}>
      <small>{topic} →</small>
      <span lang={row.display_lang || row.sources[0]?.lang}>{editionHeadline(row)}</span>
    </button>];
  });
  return paths.length ? <div className="topic-links">{paths}</div> : null;
}

// Keep the reader's unfinished step when it represents a selected episode.
// Never reinsert a story removed by source filtering or a local dismissal.
export function editorialStories(rows:Story[], groups:Groups, edition?:EditorialEdition) {
  if (!edition?.items.length) return rows.slice(0,5);
  const visible = new Map<string,Story>();
  for (const story of rows) {
    visible.set(story.id,story);
    if (story.episode) for (const member of groups.get(story.episode.key)?.members ?? [])
      visible.set(member.id,story);
  }
  const result = new Set<Story>();
  for (const {lead} of edition.items.slice(0,5)) {
    const story = visible.get(lead);
    if (story) result.add(story);
  }
  return result.size ? [...result] : rows.slice(0,5);
}

// Use the first report of a stage, not the latest wire that repeated it.
export function todayRows(rows:Story[], groups:Groups, featured:boolean) {
  const stages = new Map<string,number>();
  for (const {members} of groups.values()) {
    for (const s of members) {
      const key=JSON.stringify([s.episode?.key,s.episode?.step]);
      stages.set(key,Math.min(stages.get(key)??Infinity,developmentTime(s)));
    }
  }
  const time=(s:Story)=>stages.get(JSON.stringify([s.episode?.key,s.episode?.step])) ?? developmentTime(s);
  const recent = [...rows].sort((a,b)=>time(b)-time(a)||a.id.localeCompare(b.id));
  const top:Story[]=[];
  if (featured && recent.length) {
    const score=(s:Story)=>s.insight?.impact==="safety"?2:s.insight?.impact==="policy"?1:0;
    const pool=recent.filter(s=>s.date===recent[0].date).sort((a,b)=>score(b)-score(a));
    const subjects=new Set<string>();
    for (const diverse of [true,false]) for (const s of pool) {
      const subject=s.topic_key||s.topic;
      if(top.length===3)break;
      if (top.includes(s) || diverse && subjects.has(subject)) continue;
      top.push(s);
      subjects.add(subject);
    }
  }
  return {rows:top.concat(recent.filter(s=>!top.includes(s))),count:top.length};
}

export function briefSource(sources:Story["sources"],id:string) {
  return sources.find(s=>s.id===id&&!s.social&&!s.local_only&&originLink(s.url));
}

// Never infer a change from a topic edge, a saved story or a stale revision.
export function catchUp(story:Story,events:Story[],profile:Profile,lang:Language) {
  if (profile.paused || !story.insight?.edition) return;
  const labels=deskCopy[lang].gap;
  const cursor=lastRead(profile,story);
  if (cursor) {
    if (cursor.version===(story.read_version??story.version)) return;
    const added=story.sources.filter(s=>!s.social&&!s.context_only&&!s.local_only&&!cursor.ids.includes(s.id));
    if (added.length && cursor.ids.length<32) return labels.added+" · "+[...new Set(added.map(s=>s.outlet))].join(", ");
    return;
  }
  const id=story.insight.edition.previous;
  const prev=id && events.find(s=>s.id===id);
  if (!prev || lastRead(profile,prev)?.version!==(prev.read_version??prev.version)) return;
  return story.insight.edition.detail ? deskCopy[lang].inReport+" · "+story.insight.edition.detail
    : labels.previous+" · "+prev.title;
}

export function InsightLine({story,lang,profile,members,events,shownText,meta,detail=false}:{
  story:Story;lang:Language;profile:Profile;members?:Story[];events?:Story[];shownText?:string;meta?:React.ReactNode;detail?:boolean
}) {
  const insight=story.insight;
  if (!insight) return null;
  const t=deskCopy[lang];
  const watch=matchWatch(profile.watch,story,profile.watchRules);
  const personal=activeThread(profile,story)?t.follows:watch?t.matched+" · "+watch:
    profile.pins.includes(story.country)?t.pinned+" · "+story.country:undefined;
  const sources=(members??[story]).flatMap(s=>s.sources);
  const [,reason]=t[insight.impact].split(" · ");
  if (meta) return <div className="story-evidence feed-evidence">
    {personal && <small>{personal}</small>}
    <Verification events={events} shownText={shownText} check={insight.check} sources={sources} lang={lang} meta={meta} headline={insight.check.fact===story.title ? story.title : editionHeadline(story)} scoped={!!insight.edition?.detail}/>
  </div>;
  return <div className="story-evidence">
    {(reason || personal) && <div className="impact-line">
      {reason && <span data-impact={insight.impact}>{detail ? t[insight.impact] : reason}</span>}
      {personal && <span>{personal}</span>}
    </div>}
    {detail && insight.brief && <div className="desk-brief">
      <b>{t.summary}</b><p>{insight.brief.summary}</p>
      {insight.brief.sources.map(id=>{
        const row=briefSource(sources,id);
        const url=row&&originLink(row.url);
        return url&&row?<SourceLink key={id} href={url} source={row} lang={lang}/>:null;
      })}
    </div>}
    <Verification events={events} shownText={shownText} check={insight.check} sources={sources} lang={lang} headline={insight.check.fact===story.title ? story.title : editionHeadline(story)} scoped={!!insight.edition?.detail}/>
  </div>;
}
