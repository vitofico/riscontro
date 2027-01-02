import {useMemo, useRef, useState, type ReactNode} from "react";
import {ArrowLeft, LocateFixed, Newspaper, X} from "lucide-react";
import {dateLabel, dateTime, editionHeadline, originLink, type Language, type Story, type EditorialEdition} from "./data";
import {deskCopy} from "./deskCopy";
import {editionCopy} from "./editionCopy";
import {translate} from "./i18n";
import {reportsFor, type Citation, type EventEdge, type EventRoot} from "./eventNetwork";
import {eventTopic, topicIndex, type MapSelection} from "./topicMap";
import {focusRegion} from "./navigation";
import {ReportTree} from "./ReportTree";
import {SourceLink} from "./SourceLink";
import "./network.css";

function relation(link:EventEdge, lang:Language) {
  const t=translate(lang);
  return link.topic || t(link.kind==="background" ? "backstory" : link.kind==="follow-up" ? "laterLink" :
    link.kind==="reaction" ? "reactionLink" : "relatedLink");
}

function explanation(edge:EventEdge, lang:Language) {
  if (edge.explanation) return edge.explanation;
  const labels=editionCopy(lang);
  const text=labels(edge.kind==="background" ? "mapBackground" : edge.kind==="follow-up" ? "mapFollowUp" :
    edge.kind==="reaction" ? "mapReaction" : "mapRelatedReport").replace("{outlet}",()=>edge.there.source.outlet);
  if (!edge.reason || edge.reason==="coverage") return text;
  return labels(("reason_"+edge.reason) as Parameters<typeof labels>[0])+" · "+text;
}

function Evidence({citation,lang}:{citation:Citation;lang:Language}) {
  const {source,story}=citation;
  const url=originLink(source.url);
  const at=Date.parse(source.published_at ?? "");
  const credit=source.joint_agencies?.join(" · ") || source.origin.trim();
  return <div className="network-citation">
    <div>{url ? <SourceLink lang={lang} source={source} href={url}/> : <b>{source.outlet}</b>}
      <time>{Number.isFinite(at) ? dateTime(at,lang) : dateLabel(source.date,lang)}</time></div>
    <strong lang={source.lang}>{source.title}</strong>
    {source.title!==story.title && <small>{editionCopy(lang)("eventDevelopment")} · {story.title}</small>}
    <small>{!credit || credit.toLowerCase()==="unknown" ? deskCopy[lang].unknown :
      editionCopy(lang)("mapSource")+" · "+credit}</small>
  </div>;
}

function Branches({count,selected,news=false,pick}:{count:number;selected:number;news?:boolean;pick:(i:number)=>void}) {
  return <svg className="network-fan" viewBox="0 0 100 60" preserveAspectRatio="none" aria-hidden="true">
    {Array.from({length:count},(_,i)=>{
      const x=100*(i+.5)/count;
      const d=news ? `M50 0 C50 26 ${x} 12 ${x} 60` : `M${x} 0 C${x} 44 50 14 50 60`;
      return <g key={i} data-active={i===selected} onClick={()=>pick(i)}>
        <path vectorEffect="non-scaling-stroke" d={d}/>
        <path vectorEffect="non-scaling-stroke" d={d} stroke="transparent" strokeWidth="20"/>
      </g>;
    })}
  </svg>;
}

function MapCanvas({children,lang}:{children:ReactNode;lang:Language}) {
  const [offset,setOffset]=useState({x:0,y:0});
  const drag=useRef<{id:number;x:number;y:number;moved:boolean}|null>(null);
  const displaced=offset.x!==0 || offset.y!==0;
  return <div className="network-field">
    {displaced && <button className="network-reset" aria-label={editionCopy(lang)("recenter")}
      onClick={()=>{setOffset({x:0,y:0});focusRegion("network-center")}}><LocateFixed size={19}/></button>}
    <div className="network-viewport"
      onPointerDown={e=>{
        if(e.isPrimary && e.button===0) drag.current={id:e.pointerId,x:e.clientX-offset.x,y:e.clientY-offset.y,moved:false};
      }}
      onPointerMove={e=>{
        const start=drag.current;
        if(!start || e.pointerId!==start.id || !e.buttons) return;
        const x=e.clientX-start.x,y=e.pointerType==="touch"?0:e.clientY-start.y;
        if(!start.moved && Math.hypot(x-offset.x,y-offset.y)<7) return;
        start.moved=true;
        const box=e.currentTarget;
        box.setPointerCapture(e.pointerId);
        const limit=(v:number,n:number)=>Math.min(n,Math.max(-n,v));
        setOffset({x:limit(x,box.clientWidth*.35),y:limit(y,box.clientHeight*.25)});
      }}
      onPointerCancel={()=>drag.current=null}
      onPointerUp={e=>{if(e.pointerId===drag.current?.id && !drag.current.moved) drag.current=null}}
      onClickCapture={e=>{
        if(e.detail && drag.current?.moved) e.stopPropagation();
        drag.current=null;
      }}
      onKeyDown={()=>{if(displaced) setOffset({x:0,y:0})}}>
      <div className="network-plane" style={{transform:`translate(${offset.x}px,${offset.y}px)`}}>{children}</div>
    </div>
  </div>;
}

type Props = {
  root:EventRoot; roots:EventRoot[]; links:EventEdge[]; lang:Language; trail?:string[]; picked?:string;
  change:(s:MapSelection)=>void; open:(id:string)=>void; reading?:string;
};

export function EventNetwork({root,roots,links,lang,trail=[],picked,change,open,reading}:Props) {
  const labels=editionCopy(lang);
  const reports=reportsFor(root);
  const trigger=useRef<HTMLElement|null>(null);
  const pick=(inspect?:string)=>{
    change({topic:eventTopic,edge:root.key,trail,inspect});
    if (inspect) {
      trigger.current=document.activeElement instanceof HTMLButtonElement ? document.activeElement : null;
      requestAnimationFrame(()=>document.getElementById("network-proof")?.scrollIntoView({block:"nearest"}));
    } else if(trigger.current?.isConnected) trigger.current.focus();
    else focusRegion("network-center");
  };
  const linkPage=2*Math.floor(Math.max(0,links.findIndex(l=>l.key===picked))/2);
  const reportPage=3*Math.floor(Math.max(0,reports.findIndex(r=>"report:"+r.source.id===picked))/3);
  const previous=roots.find(item=>item.key===trail.at(-1));
  const neighbors=links.slice(linkPage,linkPage+2);
  const news=reports.slice(reportPage,reportPage+3);
  const report=news.find(item=>"report:"+item.source.id===picked);
  const edge=report ? undefined : neighbors.find(item=>item.key===picked);
  const selected=edge ? undefined : report;
  function move(target:EventRoot,via?:string) {
    const next=previous===target ? trail.slice(0,-1) : [...trail,root.key].slice(-30);
    const inspect=via ?? links.find(l=>l.target===target)?.key;
    change({topic:eventTopic,edge:target.key,trail:next,inspect});
    focusRegion("network-center");
  }
  return <div className="network" onKeyDown={e=>{if(e.key==="Escape" && picked) pick()}}>
    {previous && <button className="network-return" onClick={()=>move(previous)}>
      <ArrowLeft size={17} aria-hidden="true"/>{labels("mapReturn")} · {editionHeadline(previous.lead)}
    </button>}
    <MapCanvas lang={lang}>
      {links.length>2 && <button className="network-page" onClick={()=>{
        pick(links[linkPage+2>=links.length?0:linkPage+2].key);
      }}>{labels("mapMoreLinks")} · {Math.floor(linkPage/2)+1}/{Math.ceil(links.length/2)}</button>}
      {neighbors.length>0 ? <>
        <div className="network-neighbors">
          {neighbors.map(link=><div key={link.key}>
            <button className="network-event" onClick={()=>move(link.target,link.key)}>
              <span lang={link.target.lead.display_lang}>{editionHeadline(link.target.lead)}</span>
            </button>
            <button className="network-edge" aria-pressed={link===edge} aria-controls="network-proof"
              aria-label={relation(link,lang)+" · "+editionHeadline(link.target.lead)}
              onClick={()=>pick(link.key)}>{relation(link,lang)}</button>
          </div>)}
        </div>
        <Branches pick={i=>pick(neighbors[i].key)} count={neighbors.length} selected={neighbors.findIndex(l=>l===edge)}/>
      </> : <p className="network-empty">{labels("mapNoLinks")}</p>}
      <button id="network-center" data-story={root.lead.id} onClick={()=>open(root.lead.id)}>
        <strong lang={root.lead.display_lang}>{editionHeadline(root.lead)}</strong>
        <span>{root.lead.id===reading ? "↑ "+labels("backToStory") : labels("openStory")+" →"}</span>
      </button>
      <Branches pick={i=>pick("report:"+news[i].source.id)} count={news.length} selected={news.findIndex(r=>r===selected)} news/>
      <div className="network-news">
        {news.map(({source},i)=><button key={source.id} aria-label={source.outlet+" · "+source.title} aria-pressed={news[i]===selected}
          aria-controls="network-proof" onClick={()=>pick("report:"+source.id)}>
          <Newspaper aria-hidden="true" size={18}/><b>{source.outlet}{reports.some(r=>r.source.id!==source.id && r.source.outlet===source.outlet) && " · "+(reportPage+i+1)}</b><span lang={source.lang}>{source.title}</span>
        </button>)}
      </div>
      {reports.length>3 && <button className="network-page" onClick={()=>{
        const offset=reportPage+3>=reports.length?0:reportPage+3;
        pick("report:"+reports[offset].source.id);
      }}>{labels("moreReports")} · {Math.floor(reportPage/3)+1}/{Math.ceil(reports.length/3)}</button>}
    </MapCanvas>
    <section id="network-proof" aria-live="polite" aria-atomic="true" hidden={!edge && !selected}>
      <button className="network-close" aria-label={translate(lang)("close")} onClick={()=>pick()}><X size={18}/></button>
      {edge ? <>
        <h2>{labels("mapWhy")}</h2>
        <p>{explanation(edge,lang)}</p>
        <div className="network-pair">
          <Evidence citation={edge.here} lang={lang}/>
          <Evidence citation={edge.there} lang={lang}/>
        </div>
      </> : selected && <>
        <h2>{labels("articles")}</h2>
        <Evidence citation={selected} lang={lang}/>
        {selected.story.id!==root.lead.id && <button className="network-page" data-story={selected.story.id}
          onClick={()=>open(selected.story.id)}>{labels("openStory")} →</button>}
      </>}
    </section>
    <details className="network-archive">
      <summary>{labels("allCoverage")} · {reports.length}</summary>
      <ReportTree lead={root.lead} members={root.members} lang={lang} open={open}/>
    </details>
  </div>;
}

// Keep exploration in the article. Reading a node is a separate action.
export function ReaderNetwork({story,events,plan,lang,open}:{
  story:Story;events:Story[];plan?:EditorialEdition;lang:Language;open:(id:string)=>void
}) {
  const index=useMemo(()=>topicIndex(events,undefined,plan),[events,plan]);
  const [selection,select]=useState<MapSelection>();
  const trigger=useRef<HTMLButtonElement>(null);
  const origin=index.roots.find(r=>r.members.some(s=>s.id===story.id));
  const links=origin && index.network.get(origin.key)?.filter(e=>e.kind && e.here.story.id===story.id);
  if (!origin || !links?.length) return null;
  const root=index.roots.find(r=>r.key===selection?.edge) ?? origin;
  return <section className="reader-links">
    <button ref={trigger} aria-expanded={!!selection} onClick={()=>select(selection ? undefined :
      {edge:origin.key,inspect:links[0].key})}>
      {editionCopy(lang)("reason_coverage")} · {links.length} <span aria-hidden="true">{selection?"−":"+"}</span>
    </button>
    {selection && <EventNetwork key={root.key} root={root} roots={index.roots} links={index.network.get(root.key)!}
      lang={lang} trail={selection.trail} picked={selection.inspect} change={select} reading={story.id}
      open={id=>{
        if (id!==story.id) return open(id);
        select(undefined);
        trigger.current?.focus();
      }}/>}
  </section>;
}
