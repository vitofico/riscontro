import {originLink,developmentTime,type Language,type Story} from "./data";
import {activeThread,type Profile} from "./profile";
import {matchWatch} from "./watch";
import {deskCopy} from "./deskCopy";
import {SourceLink} from "./SourceLink";
import {Verification} from "./Verification";

type Groups = ReadonlyMap<string,{members:Story[]; developments:Story[]}>;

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

export function InsightLine({story,lang,profile,members,detail=false}:{
  story:Story;lang:Language;profile:Profile;members?:Story[];detail?:boolean
}) {
  const insight=story.insight;
  if (!insight) return null;
  const t=deskCopy[lang];
  const watch=matchWatch(profile.watch,story,profile.watchRules);
  const personal=activeThread(profile,story)?t.follows:watch?t.matched+" · "+watch:
    profile.pins.includes(story.country)?t.pinned+" · "+story.country:undefined;
  const sources=(members??[story]).flatMap(s=>s.sources);
  const [impact,reason]=t[insight.impact].split(" · ");
  return <div className="story-evidence">
    <div className="impact-line">
      <span data-impact={insight.impact}>{impact}{reason && <span className="impact-reason"> · {reason}</span>}</span>
      {personal && <span>{personal}</span>}
    </div>
    {detail && insight.brief && <div className="desk-brief">
      <b>{t.summary}</b><p>{insight.brief.summary}</p>
      {insight.brief.sources.map(id=>{
        const row=sources.find(s=>s.id===id&&!s.social&&!s.local_only);
        const url=row&&originLink(row.url);
        return url&&row?<SourceLink key={id} href={url} source={row} lang={lang}/>:null;
      })}
    </div>}
    <Verification check={insight.check} sources={sources} lang={lang}/>
  </div>;
}
