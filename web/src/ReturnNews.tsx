import { editionCopy } from "./editionCopy";
import { useState } from "react";
import type { Language, Story, Budget, Claim } from "./data";
import { translate } from "./i18n";
import type { Profile } from "./profile";

export function returnReports(story:Story, ids:string[]) {
  // A truncated cursor cannot identify which reports are new.
  const fresh = ids.length >= 32 ? [] : story.sources.filter(s=>!ids.includes(s.id) && !s.social && !s.context_only);
  const correction = story.claims.find(c=>c.kind==="correction" && c.sources.length &&
    c.sources.every(id=>story.sources.some(s=>s.id===id)) && c.sources.some(id=>fresh.some(s=>s.id===id)));
  return {fresh, correction};
}

export function ReturnNews({story,earlier,lang,jump,ask}:{
  ask?: {api:import("./session").Requester;token:string;allowed:()=>boolean;busy:boolean;run:(f:()=>Promise<void>)=>void;onBudget:(b:Budget)=>void};
  story:Story; earlier:Profile["read"][string]; lang:Language; jump:(id:string)=>void
}) {
  const t = translate(lang);
  const {fresh,correction} = returnReports(story,earlier.ids);
  const [claims,show]=useState<Claim[]>();
  const copy=editionCopy(lang);
  const date = new Date(earlier.at);
  return <section className="return-news" data-correction={!!correction}>
    <h3>{t("since")} {Number.isFinite(date.getTime()) &&
      <time>{date.toLocaleString(lang,{day:"numeric",month:"short",hour:"2-digit",minute:"2-digit"})}</time>}</h3>
    {correction ? <>
      <strong>{t("correction")}</strong><p>{correction.text}</p>
      {correction.sources.map(id=><button key={id} onClick={()=>jump(id)}>
        {story.sources.find(s=>s.id===id)?.outlet} →</button>)}
    </> : fresh.length ? <>
      <small>{t("newSource")} · {fresh.length}</small>
      {fresh.slice(0,2).map(s=><button key={s.id} onClick={()=>jump(s.id)}>
        <span lang={s.lang}>{s.title}</span><small>{s.outlet} →</small></button>)}
    </> : <p>{t("changed")}</p>}
    {ask && fresh.length>0 && story.sources.some(s=>earlier.ids.includes(s.id)) && !claims &&
      <button disabled={ask.busy} onClick={()=>{
        if(!ask.allowed())return;
        ask.run(async()=>{
          const response=await ask.api<{claims:Claim[];budget:Budget}>("events/"+encodeURIComponent(story.id)+"/changes",{
            ids:earlier.ids,version:story.version,lang,token:ask.token||undefined});
          ask.onBudget(response.budget);show(response.claims);
        });
      }}>{copy("only_changes")} →</button>}
    {claims&&<div role="status">{claims.length?claims.map((claim,i)=><div key={i}>
      <p>{claim.text}</p>{claim.sources.map(id=><button key={id} onClick={()=>jump(id)}>
        {story.sources.find(s=>s.id===id)?.outlet} →</button>)}
    </div>):copy("no_changes")}</div>}
  </section>;
}
