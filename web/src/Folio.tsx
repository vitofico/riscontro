import { useState } from "react";
import { ArrowRight, BookOpen, Check, Ellipsis, Network, Bookmark } from "lucide-react";
import { editionHeadline, preview, type EditorialEdition, type Language, type Story } from "./data";
import { editionPaths } from "./topicMap";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import { sectionLabel } from "./evidence";
import { Verification } from "./Verification";
import "./folio.css";

// Keep the first lead and both completion groups stable. Move only a matching
// partner, and never turn a related report from outside the five into a lead.
type Pair = {first:Story;last:Story;topic:string};
export function pairLeads(rows: Story[], index: EditorialEdition, read: (s:Story)=>boolean) {
  const paths = editionPaths(rows,index);
  const rest = rows.slice(), ordered: Story[]=[];
  const pairs = new Map<string,Pair>();
  while (rest.length) {
    const first = rest.shift()!;
    ordered.push(first);
    const i=rest.findIndex(s=>read(s)===read(first) && paths.some(p=>
      p.a===first && p.b===s || p.b===first && p.a===s));
    if(i<0) continue;
    const [last]=rest.splice(i,1);
    const edge=paths.find(p=>p.a===first && p.b===last || p.b===first && p.a===last)!;
    const pair = {first,last,topic:edge.topic};
    pairs.set(first.id,pair);
    pairs.set(last.id,pair);
    ordered.push(last);
  }
  return {ordered,pairs};
}

export function FolioDate({lang,day}:{lang:Language;day:string}) {
  const d = new Date(day+"T12:00:00");
  const hour=new Date().getHours();
  const ux=editionCopy(lang);
  return <time className="folio-date" dateTime={day}>
    {d.toLocaleDateString(lang==="en"?"en-GB":lang,{dateStyle:"full"})}
    {" · "}{ux(hour<12?"morning":hour<18?"afternoon":"evening")}
  </time>;
}

export function FolioNav({lang,go,tools,more,active}:{lang:Language;active:string;go:(scope:"all"|"explore"|"following")=>void; tools:boolean;more:()=>void}) {
  const t=translate(lang);
  return <nav className="folio-nav" aria-label={t("collections")}>
    <button data-section="all" aria-current={active==="all"?"page":undefined} onClick={()=>go("all")}><BookOpen/>{t("today")}</button>
    <button data-section="explore" aria-current={active==="explore"?"page":undefined} onClick={()=>go("explore")}><Network/>{t("explore")}</button>
    <button data-section="following" aria-current={active==="following"?"page":undefined} onClick={()=>go("following")}><Bookmark/>{t("following")}</button>
    <button aria-expanded={tools} onClick={more}><Ellipsis/>{editionCopy(lang)("sections")}</button>
  </nav>;
}

function context(story:Story) {
  const detail=story.insight?.edition?.detail || (story.summary_kind!=="related" && story.summary?.trim());
  return detail && detail!==story.title.trim() && detail!==editionHeadline(story) ? preview(detail) : "";
}

export function FolioStory({story,index,lang,members,events,read,hidden,change,open,link,map,status,secondary}:{
  secondary?:boolean;
  story:Story; index:number; lang:Language; members?:Story[]; events:Story[]; read:boolean; hidden:boolean;
  change?:string; open:()=>void; link?:Pair;
  map:(topic:string)=>void;status?:string
}) {
  const [expanded,setExpanded]=useState(false);
  const ux=editionCopy(lang),t=translate(lang);
  const check=story.insight?.check;
  const headline=hidden?t("clipWatch"):editionHeadline(story);
  const deck=hidden || read ? "" : change || (!secondary && index===0 && context(story));
  const section=hidden ? "" : story.insight?.edition?.section || sectionLabel(story,lang);
  const shared=link && section.toLowerCase()!==link.topic.toLowerCase() ? link.topic+" · " : "";
  const start=link?.first===story;
  const label=link && ux("connection")+" · "+link.topic;
  return <li className="folio-entry" data-linked={link ? start?"start":"end":undefined} data-lead={!secondary && !index}>
    <div className="folio-row">
      <button className="card folio-headline" id={"card-"+index} data-story={story.id} data-episode={story.episode?.key}
        data-finished={read} onClick={open}>
        <span className="folio-section">{read && <Check size={14} aria-label={ux("read")}/>}
          {shared}{section}{status && " · "+status}</span>
        <strong lang={hidden?lang:story.display_lang || story.sources[0]?.lang}>{headline}</strong>
        {deck && <span className="folio-deck" lang={change?lang:story.display_lang || story.sources[0]?.lang}>{deck}</span>}
      </button>
      {check && !hidden && <Verification shield check={check} sources={(members??[story]).flatMap(s=>s.sources)} events={events}
        lang={lang} headline={check.fact===story.title ? story.title : headline} scoped={!!story.insight?.edition?.detail}/>}
    </div>
    {link && start && <>
      <button className="folio-joint" aria-expanded={expanded} aria-label={label}
        onClick={e=>{
          const row = e.currentTarget.parentElement;
          setExpanded(!expanded);
          if(!expanded) requestAnimationFrame(()=>row?.querySelector(".folio-bridge")?.scrollIntoView({block:"nearest"}));
        }}>{expanded?"−":"+"}</button>
      {expanded && <div className="folio-bridge">
        <b>{link.topic}</b>
        {[link.first,link.last].map(s=><p key={s.id}><small>{s.sources[0]?.outlet}</small>
          <span lang={s.display_lang||s.sources[0]?.lang}>{context(s) || editionHeadline(s)}</span></p>)}
        <button onClick={()=>map(link.topic)}>{t("explore")} <ArrowRight size={16}/></button>
      </div>}
    </>}
  </li>;
}
