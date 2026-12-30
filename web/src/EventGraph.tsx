import {useMemo} from "react";
import {originLink,published,storyDate,type Language,type Story} from "./data";
import {SourceLink} from "./SourceLink";
import {deskCopy} from "./deskCopy";
import {verificationCopy} from "./verificationCopy";
import {editionCopy} from "./editionCopy";

// Each branch is a reporting chain. Never infer agreement from membership.
export function graphNodes(story:Story,events:Story[]) {
  const links=new Set(story.timeline.filter(id=>!story.links?.some(l=>l.id===id&&l.kind==="related")));
  const rows=events.filter(s=>s.id!==story.id &&
    (story.episode ? s.episode?.key===story.episode.key : links.has(s.id)));
  const steps=new Map<string,Story[]>();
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
      const key=!origin||origin==="unknown"?source.id:origin;
      const chain=chains.get(key)??[];
      chain.push(source);
      chains.set(key,chain);
    }
    return {lead,chains,at:Math.min(...group.map(published))};
  }).sort((a,b)=>a.at-b.at);
}

export function EventGraph({story,events,lang,open}:{
  story:Story;events:Story[];lang:Language;open:(id:string)=>void
}){
  const nodes=useMemo(()=>graphNodes(story,events),[story,events]);
  const t=deskCopy[lang], v=verificationCopy[lang];
  const count=nodes.reduce((n,x)=>n+x.chains.size,0);
  if (!count) return null;
  return <details className="event-graph">
    <summary>{t.graph} · {nodes.length} {editionCopy(lang)("developments").toLowerCase()}</summary>
    <ol>{nodes.map(({lead,chains})=><li key={lead.id} aria-current={story.id===lead.id?"step":undefined}>
      <time>{storyDate(lead,lang)}</time>
      {story.id===lead.id?<strong>{lead.title}</strong>:<button onClick={()=>open(lead.id)}>{lead.title}</button>}
      <details>
        <summary>{t.origins} · {chains.size}</summary>
        {[...chains.values()].map(chain=><div key={chain[0].id}>
          <b>{chain[0].origin || chain[0].outlet}</b>
          {chain.map(s=>{
            const url=originLink(s.url);
            const basis=lead.insight?.check.proofs.find(p=>p.source===s.id)?.basis;
            const label=basis&&Object.hasOwn(v,basis)?v[basis as keyof typeof v]:null;
            return <p key={s.id}>{url?<SourceLink href={url} source={s} lang={lang}/>:s.outlet}
              {label&&" · "+label}<br/><span lang={s.lang}>{s.title}</span></p>;
          })}
        </div>)}
      </details>
    </li>)}</ol>
  </details>;
}
