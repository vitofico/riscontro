import { useState, useLayoutEffect, useRef, type ReactNode } from "react";
import { ArrowRight, BookOpen, Check, ChevronDown, Ellipsis, Network, Bookmark, X } from "lucide-react";
import { editionHeadline, originLink, preview, type EditorialEdition, type Language, type Story } from "./data";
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
  const now=new Date(), hour=now.getHours();
  const ux=editionCopy(lang);
  return <time className="folio-date" dateTime={day}>
    {d.toLocaleDateString(lang==="en"?"en-GB":lang,{dateStyle:"full"})}
    {d.toDateString()===now.toDateString() && " · "+ux(hour<12?"morning":hour<18?"afternoon":"evening")}
  </time>;
}

export function FolioNav({lang,go,tools,more,active}:{lang:Language;active:string;go:(scope:"all"|"explore"|"following")=>void; tools:boolean;more:()=>void}) {
  const t=translate(lang);
  return <nav className="folio-nav" aria-label={t("collections")}>
    <button data-section="all" aria-current={active==="all"?"page":undefined} onClick={()=>go("all")}><BookOpen/>{t("today")}</button>
    <button data-section="explore" aria-current={active==="explore"?"page":undefined} onClick={()=>go("explore")}><Network/>{t("explore")}</button>
    <button data-section="following" aria-current={active==="following"?"page":undefined} onClick={()=>go("following")}><Bookmark/>{t("following")}</button>
    <button aria-haspopup="dialog" aria-expanded={tools} onClick={more}><Ellipsis/>{editionCopy(lang)("sections")}</button>
  </nav>;
}

export function FolioMenu({lang,close,children}:{lang:Language;close:()=>void;children:ReactNode}) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return <dialog className="folio-menu" ref={ref} aria-labelledby="more-title"
    onCancel={close} onClick={e=>{ if(e.target===e.currentTarget) close(); }}>
    <div>
      <div className="menu-head"><h2 id="more-title">{editionCopy(lang)("sections")}</h2>
        <button aria-label={translate(lang)("close")} onClick={close}><X size={21}/></button>
      </div>
      {children}
    </div>
  </dialog>;
}

// A reading group describes coverage. It never supplies extra evidence for the lead's grade.
export function eventReports(story:Story, events:Story[], index?:EditorialEdition) {
  const key = story.episode?.key;
  const ids = new Set(index?.items.find(i=>i.lead===story.id || i.members.includes(story.id))?.members);
  const related = events.filter(s=>ids.has(s.id) || key && s.episode?.key===key);
  const reports = new Map<string,Story["sources"][number]>();
  for (const row of [story,...related]) for (const source of row.sources) {
    if (!source.social && !source.context_only && !source.local_only && !reports.has(source.id))
      reports.set(source.id,source);
  }
  return [...reports.values()];
}

function ReportLinks({reports,lang,headline}:{reports:Story["sources"];lang:Language;headline?:string}) {
  const format = new Intl.DateTimeFormat(lang, {month:"short",day:"numeric",hour:"numeric",minute:"2-digit"});
  return reports.map(s=>{
    const href = originLink(s.url);
    const published = Date.parse(s.published_at ?? "");
    const label = <>
      <small>{s.outlet} · {s.lang.toUpperCase()}{Number.isFinite(published) && " · "+format.format(published)}{href && " ↗"}</small>
      <span className={s.title===headline ? "visually-hidden" : undefined} lang={s.lang}>{s.title}</span>
    </>;
    return href ? <a key={s.id} href={href} target="_blank" rel="noopener noreferrer">{label}</a> : <div key={s.id}>{label}</div>;
  });
}

function context(story:Story) {
  const detail=story.insight?.edition?.detail || (story.summary_kind!=="related" && story.summary_kind!=="metadata" && story.summary?.trim());
  return detail && detail!==story.title.trim() && detail!==editionHeadline(story) ? preview(detail) : "";
}

// A translated or secondary summary may already name a different outlet.
// Only add a byline for text we can match to an original report.
export function connectionText(story:Story) {
  const text=context(story) || editionHeadline(story);
  const source=story.sources.find(s=>!s.social && !s.local_only && !s.context_only &&
    (s.text?.trim()===text || s.title.trim()===text));
  return {text,outlet:source?.outlet};
}

export function FolioStory({edition,story,index,lang,members,events,read,hidden,change,open,link,map,status,secondary}:{
  secondary?:boolean;
  edition?:EditorialEdition; story:Story; index:number; lang:Language; members?:Story[]; events:Story[]; read:boolean; hidden:boolean;
  change?:string; open:()=>void; link?:Pair;
  map:(topic:string)=>void;status?:string
}) {
  const [expanded,setExpanded]=useState(false);
  const ux=editionCopy(lang),t=translate(lang);
  const check=story.insight?.check;
  const headline=hidden?t("clipWatch"):editionHeadline(story);
  const start=link?.first===story;
  const deck=hidden || read ? "" : change || (!secondary && index===0 && !(start && expanded) && context(story));
  const section=hidden ? "" : story.insight?.edition?.section || sectionLabel(story,lang);
  const shared=link && section.toLowerCase()!==link.topic.toLowerCase() ? link.topic+" · " : "";
  const reports=hidden ? [] : eventReports(story,events,edition);
  const outlets=[...new Set(reports.map(r=>r.outlet).filter(Boolean))];
  const label=link && ux("connection")+" · "+link.topic;
  return <li className="folio-entry" data-linked={link ? start?"start":"end":undefined} data-lead={!read && !secondary && !index}>
    <div className="folio-row">
      <button className="card folio-headline" id={"card-"+index} data-story={story.id} data-episode={story.episode?.key}
        data-finished={read} onClick={open}>
        <span className="folio-section">{read && <Check size={14} aria-label={ux("read")}/>}
          {shared}{section}{status && " · "+status}</span>
        <strong lang={hidden?lang:story.display_lang || story.sources[0]?.lang}>{headline}</strong>
        {deck && <span className="folio-deck" data-long={!change && deck.length>240} lang={change?lang:story.display_lang || story.sources[0]?.lang}>{deck}</span>}
      </button>
      {check && !hidden && <Verification shield check={check} sources={(members??[story]).flatMap(s=>s.sources)} events={events}
        lang={lang} headline={check.fact===story.title ? story.title : headline} scoped={!!story.insight?.edition?.detail}/>}
    </div>
    {reports.length>1 && <details className="folio-reports">
      <summary>
        <span>{ux("episodeReports")} · {reports.length}</span>
        <span>{outlets.slice(0,2).join(" · ")}{outlets.length>2 && "\u00a0+"+(outlets.length-2)}</span>
        <ChevronDown size={18} aria-hidden="true"/>
      </summary>
      <div className="event-reports"><ReportLinks reports={reports} lang={lang} headline={headline}/></div>
    </details>}
    {link && start && <>
      <button className="folio-joint" aria-expanded={expanded} aria-label={label}
        onClick={e=>{
          const row = e.currentTarget.parentElement;
          setExpanded(!expanded);
          if(!expanded) requestAnimationFrame(()=>row?.querySelector(".folio-bridge")?.scrollIntoView({block:"nearest"}));
        }}>{expanded?"−":"+"}</button>
      {expanded && <div className="folio-bridge">
        <b>{link.topic}</b>
        {[link.first,link.last].map(s=>{
          const {text,outlet}=connectionText(s);
          return <p key={s.id}>{outlet && <small>{outlet}</small>}
            <span lang={s.display_lang||s.sources[0]?.lang}>{text}</span></p>;
        })}
        <button onClick={()=>map(link.topic)}>{t("explore")} <ArrowRight size={16}/></button>
      </div>}
    </>}
  </li>;
}
