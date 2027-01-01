import {useMemo} from "react";
import {ArrowRight} from "lucide-react";
import {dateLabel, dateTime, editionHeadline, originLink, type Language, type Story} from "./data";
import {deskCopy} from "./deskCopy";
import {editionCopy} from "./editionCopy";
import {reportBranches} from "./EventGraph";
import {SourceLink} from "./SourceLink";

export function ReportTree({lead,members,lang,open}:{
  lead:Story; members:Story[]; lang:Language; open:(id:string)=>void
}) {
  const steps=useMemo(()=>reportBranches(lead,members),[lead,members]);
  const t=deskCopy[lang], labels=editionCopy(lang);
  const reports=new Set(steps.flatMap(step=>[...step.chains.values()].flat().map(s=>s.id)));
  return <div className="report-tree">
    <div className="tree-root" aria-live="polite" aria-atomic="true">
      <small>{labels("developments")} · {steps.length} &nbsp; {labels("episodeReports")} · {reports.size}</small>
      <h2 lang={lead.display_lang || lead.sources[0]?.lang}>{editionHeadline(lead)}</h2>
    </div>
    <ol className="tree-fork">
      {steps.map(({lead:story,at,precise,chains})=><li key={story.id}>
        <button className="tree-step" data-story={story.id} onClick={()=>open(story.id)}>
          <span>
            <time>{precise ? dateTime(at,lang) : dateLabel(story.date,lang)}</time>
            {story.title===editionHeadline(lead) ? <strong>{labels("openStory")}<span className="visually-hidden"> · {story.title}</span></strong>
              : <strong lang={story.display_lang || story.sources[0]?.lang}>{story.title}</strong>}
          </span>
          <ArrowRight size={18} aria-hidden="true"/>
        </button>
        <ul className="tree-fork">
          {[...chains].map(([key,chain])=>{
            const origin=chain[0].joint_agencies?.join(" · ") || chain[0].origin.trim();
            return <li key={key}>
              <span className="tree-origin">{!origin || origin.toLowerCase()==="unknown" ? t.unknown : origin}</span>
              <ul className="tree-fork">
                {chain.map(source=>{
                  const url=originLink(source.url);
                  return <li key={source.id} className="tree-report">
                    {url ? <SourceLink lang={lang} source={source} href={url}/> : <b>{source.outlet}</b>}
                    {source.title.trim()!==story.title.trim() && <span lang={source.lang}>{source.title}</span>}
                  </li>;
                })}
              </ul>
            </li>;
          })}
        </ul>
      </li>)}
    </ol>
  </div>;
}
