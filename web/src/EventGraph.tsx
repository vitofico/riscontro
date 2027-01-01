import {useMemo, useState} from "react";
import {calendarDay, dateLabel, dateTime, developmentTime, originLink, type Language, type Story} from "./data";
import {SourceLink} from "./SourceLink";
import {deskCopy} from "./deskCopy";
import {verificationCopy} from "./verificationCopy";
import {EventCoverage, type Coverage} from "./EventCoverage";
import {editionCopy} from "./editionCopy";
import {translate} from "./i18n";
import "./previous.css";

// Each branch is a reporting chain. Never infer agreement from membership.
export function graphNodes(story:Story,events:Story[]) {
  const links=new Set(story.timeline.filter(id=>!story.links?.some(l=>l.id===id&&l.kind==="related")));
  const rows=events.filter(s=>s.id!==story.id &&
    (story.episode ? s.episode?.key===story.episode.key : links.has(s.id)));
  return reportBranches(story,rows);
}

export function reportBranches(story:Story, members:Story[]) {
  const rows=members.filter(s=>s.id!==story.id);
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
      if (seen.has(source.id)||source.social||source.context_only||source.local_only)continue;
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

// One explicit background report needs only one link. Do not infer the
// relationship from publication order or label a related event as a step.
export function singleBackground(story: Story, visible: Story[]) {
  if (story.episode || story.history_gap || story.timeline.length !== 1) return;
  const id = story.timeline[0];
  if (!story.links?.some(link => link.id === id && link.kind === "background")) return;
  const prior = visible.find(item => item.id === id);
  const source = prior?.sources[0];
  if (!prior || prior.episode || prior.id === story.id || !source || source.social ||
      source.local_only || source.context_only || source.clipped_title || !source.outlet.trim() ||
      !prior.title.trim() || prior.title.trim() === story.title.trim() ||
      story.sources.some(s=>s.id === source.id || (s.url && s.url === source.url))) return;
  if ([story,prior].some(row=>["correction","conflict"].includes(row.insight?.check.status ?? "") ||
      row.claims.some(c=>c.kind==="correction" || c.kind==="disputed"))) return;
  return prior;
}

type EventProps = {
  story:Story;events:Story[];lang:Language;open:(id:string)=>void;group?:Coverage
};

export function PreviousDevelopment({story,events,lang,open,group}:EventProps) {
  if (!group || !story.episode || story.history_gap || group.developments.length < 2) return null;
  // Coverage excludes superseded forecasts. The graph supplies the first
  // publication of each retained step, regardless of later wire copies.
  const steps = new Set(group.developments.map(s => s.episode?.step));
  const nodes = graphNodes(story, events).filter(node => steps.has(node.lead.episode?.step));
  const index = nodes.findIndex(node => node.lead.id === story.id);
  if (index < 1 || nodes.length !== steps.size) return null;
  const previous = nodes[index - 1], current = nodes[index];
  if (!previous.precise || !current.precise || previous.at >= current.at ||
      nodes[index - 2]?.at === previous.at || nodes[index + 1]?.at === current.at) return null;
  const prior = previous.lead;
  const source = prior.sources[0];
  if (!source || source.social || source.context_only || source.local_only || source.clipped_title ||
      !source.outlet.trim() || !prior.title.trim() || prior.history_gap ||
      prior.title.trim().toLowerCase() === story.title.trim().toLowerCase()) return null;
  const url = originLink(source.url);
  if (!url || story.sources.some(s => s.id === source.id || originLink(s.url) === url)) return null;
  // A correction in either step needs the full comparison, not a bare headline.
  if (group.members.some(s => (s.episode?.step === prior.episode?.step || s.episode?.step === story.episode?.step) &&
      (s.insight?.check.status === "correction" || s.insight?.check.status === "conflict" ||
       s.claims.some(c => c.kind === "correction" || c.kind === "disputed")))) return null;
  return <div className="previous-development">
    <div>
      <span>{translate(lang)("previousStory")}</span>
      <time dateTime={new Date(previous.at).toISOString()}>{dateTime(previous.at,lang)}</time>
      <SourceLink lang={lang} source={source} href={url}/>
    </div>
    <button lang={prior.display_lang || source.lang} onClick={() => open(prior.id)}>{prior.title}</button>
  </div>;
}

export function EventGraph({story,events,lang,open,group,stepsOnly}:EventProps & {stepsOnly?:boolean}){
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
  if (!nodes.some(node=>node.reports) || (stepsOnly && nodes.length < 2)) return coverage ?? null;
  const last=nodes.at(-1)!;
  return <>
    {updates.length > 0 && coverage}
    <details className="event-graph">
    <summary>{stepsOnly ? labels("developments")+" · "+nodes.length :
      t.graph+" · "+(nodes.length>1 ? labels("developments")+" "+nodes.length : labels("episodeReports")+" "+last.reports)}</summary>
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
