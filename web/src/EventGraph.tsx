import {useMemo, useState} from "react";
import {calendarDay, dateLabel, dateTime, developmentTime, originLink, type Language, type Story} from "./data";
import {SourceLink} from "./SourceLink";
import {deskCopy} from "./deskCopy";
import {verificationCopy} from "./verificationCopy";
import {EventCoverage, type Coverage} from "./EventCoverage";
import {editionCopy} from "./editionCopy";

// Each branch is a reporting chain. Never infer agreement from membership.
export function graphNodes(story:Story,events:Story[]) {
  const links=new Set(story.timeline.filter(id=>!story.links?.some(l=>l.id===id&&l.kind==="related")));
  const rows=events.filter(s=>s.id!==story.id &&
    (story.episode ? s.episode?.key===story.episode.key : links.has(s.id)));
  const steps=new Map<string,Story[]>();
  // Keep the opened report as the link target for its step. Choose the
  // earliest visible account of every other step, even in a newest-first feed.
  rows.sort((a,b) => developmentTime(a)-developmentTime(b) || a.id.localeCompare(b.id));
  for (const s of [story,...rows]){
    const key=s.episode?JSON.stringify([s.episode.key,s.episode.step]):s.id;
    const step=steps.get(key)??[];
    step.push(s);
    steps.set(key,step);
  }
  return [...steps.values()].map(group=>{
    const lead=group[0];
    const chains=new Map<string,typeof story.sources>();
    const seen=new Set<string>();
    for(const source of group.flatMap(s=>s.sources)) {
      if (seen.has(source.id)||source.social||source.context_only)continue;
      seen.add(source.id);
      const origin=source.origin.trim().toLowerCase();
      const joint=source.joint_agencies?.map(name=>name.trim().toLowerCase()).sort();
      const key=joint?.length ? JSON.stringify(joint) :
        !origin || origin==="unknown" ? "unattributed:"+source.id : "origin:"+origin;
      const chain=chains.get(key)??[];
      chain.push(source);
      chains.set(key,chain);
    }
    const first = group.reduce((a,b) => developmentTime(a)<=developmentTime(b) ? a : b);
    const at = developmentTime(first);
    const precise = at===Date.parse(first.sources[0]?.published_at ?? "");
    return {lead,chains,at,precise,reports:seen.size};
  }).sort((a,b)=>a.at-b.at || a.lead.id.localeCompare(b.lead.id));
}

export function EventGraph({story,events,lang,open,group}:{
  story:Story;events:Story[];lang:Language;open:(id:string)=>void;group?:Coverage
}){
  const nodes=useMemo(()=>graphNodes(story,events),[story,events]);
  // Preserve the opening recap across automatic completion. Only show reports
  // still in this edition, even if a source changes while reading.
  const [atOpen] = useState(() => group?.updates.map(s => s.id) ?? []);
  const visible = new Map(group?.members.map(s => [s.id,s]));
  const recap = atOpen.map(id => visible.get(id)).filter((s): s is Story => !!s);
  const unseen = new Set(recap.map(s => s.episode?.step));
  const updates = recap.filter(s => s.id !== story.id);
  const coverage = group && <EventCoverage group={group} lang={lang} current={story} open={open} updates={updates}/>;
  const t=deskCopy[lang], v=verificationCopy[lang], labels=editionCopy(lang);
  if (!nodes.some(node=>node.reports)) return coverage ?? null;
  const last=nodes.at(-1)!;
  return <>
    {updates.length > 0 && coverage}
    <details className="event-graph">
    <summary>{t.graph} · {nodes.length>1 ? labels("developments")+" "+nodes.length : labels("episodeReports")+" "+last.reports}</summary>
    <ol>{nodes.map(({lead,chains,at,precise,reports})=>{
      const current=story.id===lead.id;
      const newest=nodes.length>1 && lead.id===last.lead.id && at>nodes[nodes.length-2].at;
      const fresh=lead.episode && unseen.has(lead.episode.step);
      const day=Number.isFinite(at)?calendarDay(at):lead.date;
      return <li key={lead.id} aria-current={current?"step":undefined}>
        <div className="step-time">
          <time dateTime={precise?new Date(at).toISOString():day}>{precise?dateTime(at,lang):dateLabel(day,lang)}</time>
          {current && nodes.length>1 && <span>{t.reading}</span>}
          {newest && <span>{t.newest}</span>}
          {fresh && <span>{t.fresh}</span>}
        </div>
        {current?<strong>{lead.title}</strong>:<button onClick={()=>open(lead.id)}>{lead.title}</button>}
        <details>
          <summary>{t.origins} {chains.size} · {labels("episodeReports")} {reports}</summary>
          {[...chains.values()].map(chain=>{
            const first=chain[0];
            const origin=first.joint_agencies?.join(" · ") || first.origin.trim();
            return <div key={first.id}>
              <b>{!origin || origin.toLowerCase()==="unknown" ? t.unknown : origin}</b>
              {chain.map(s=>{
                const url=originLink(s.url);
                const basis=lead.insight?.check.proofs.find(p=>p.source===s.id)?.basis;
                const label=basis&&Object.hasOwn(v,basis)?v[basis as keyof typeof v]:null;
                return <p key={s.id}>{url?<SourceLink href={url} source={s} lang={lang}/>:s.outlet}
                  {label&&" · "+label}<br/><span lang={s.lang}>{s.title}</span></p>;
              })}
            </div>;
          })}
        </details>
      </li>;
    })}</ol>
    {!updates.length && coverage}
    </details>
  </>;
}
