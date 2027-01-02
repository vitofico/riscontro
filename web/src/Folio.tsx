import { useEffect, useState, useLayoutEffect, useRef, type ReactNode } from "react";
import { ArrowRight, BookOpen, Check, ChevronDown, Ellipsis, Network, Bookmark, X } from "lucide-react";
import { dateLabel, editionHeadline, originLink, preview, type EditorialEdition, type Language, type Story } from "./data";
import { archiveDay, type LeadPair } from "./topicMap";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import { sectionLabel } from "./evidence";
import { Verification } from "./Verification";
import "./folio.css";

// Keep the initial DOM small. Appending a batch leaves scroll and focus in place.
export function ContinueList({more,lang,count}:{more:()=>void;lang:Language;count:number}) {
  const button=useRef<HTMLButtonElement>(null);
  const next=useRef(more);
  next.current=more;
  useEffect(()=>{
    const target=button.current;
    if(!target || !("IntersectionObserver" in window)) return;
    const observer=new IntersectionObserver(entries=>{
      if(entries.some(entry=>entry.isIntersecting) && document.activeElement!==target) {
        observer.disconnect();
        next.current();
      }
    },{rootMargin:"600px 0px"});
    observer.observe(target);
    return ()=>observer.disconnect();
  },[count]);
  return <button className="map-load" ref={button} onClick={more}>{editionCopy(lang)("more")}</button>;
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
    <button aria-current={["all","explore","following"].includes(active)?undefined:"page"} aria-haspopup="dialog" aria-expanded={tools} onClick={event=>{
      // WebKit does not focus a button on pointer activation. Give the
      // native dialog the right place to return on dismissal.
      event.currentTarget.focus({preventScroll:true});
      more();
    }}><Ellipsis/>{editionCopy(lang)("sections")}</button>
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

// The complete list keeps its original order for citations. On the cover,
// give one dated, original-language account per other substantive step.
export function reportSections(story: Story, events: Story[], reports: Story["sources"], lang: Language) {
  const episode = story.episode;
  const direct = new Set(story.sources.map(s=>s.id));
  const lead = reports.filter(s=>direct.has(s.id)).slice(0,3);
  const used = new Set(lead.map(s=>s.id));
  const visible = new Set(reports.map(s=>s.id));
  const seen = new Set([episode?.step]);
  const changes: Story["sources"] = [];
  if (episode && reports.length > 4) {
    const candidates = events.flatMap(row=>{
      const stage = row.episode;
      if (!stage || stage.key!==episode.key || stage.rank<=0 || !stage.step) return [];
      return row.sources.filter(s=>visible.has(s.id) && !direct.has(s.id) && !s.retrospective &&
        !s.update_only && !s.social && !s.local_only && !s.context_only && s.lang===lang &&
        s.title.trim() && !s.title.includes("?") && s.title.trim()!==story.title.trim())
        .map(source=>({source,step:stage.step,time:Date.parse(source.published_at ?? "") || 0}));
    });
    candidates.sort((a,b)=>b.time-a.time || (a.source.id < b.source.id ? -1 : a.source.id > b.source.id ? 1 : 0));
    for (const {source,step} of candidates) {
      if (seen.has(step) || used.has(source.id)) continue;
      seen.add(step);
      used.add(source.id);
      changes.push(source);
      if (changes.length===3) break;
    }
  }
  if (reports.length<=4) return {lead:reports,changes,rest:[]};
  const rest = reports.filter(s=>!used.has(s.id));
  if (!changes.length) lead.push(...rest.splice(0,3-lead.length));
  return {lead,changes,rest};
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

function ReportDisclosure({story,events,reports,lang,headline}:{
  story:Story;events:Story[];reports:Story["sources"];lang:Language;headline:string
}) {
  const ux=editionCopy(lang);
  const [limit,setLimit]=useState(0);
  const panel=useRef<HTMLDivElement>(null);
  const outlets=[...new Set(reports.map(r=>r.outlet).filter(Boolean))];
  const {lead,changes,rest}=reportSections(story,events,reports,lang);
  const remaining=rest.length-limit;
  return <details className="folio-reports">
    <summary onClick={()=>setLimit(0)}>
      <span>{ux("episodeReports")} · {reports.length}</span>
      <span>{outlets.slice(0,2).join(" · ")}{outlets.length>2 && "\u00a0+"+(outlets.length-2)}</span>
      <ChevronDown size={18} aria-hidden="true"/>
    </summary>
    <div className="event-reports" ref={panel}>
      <ReportLinks reports={lead} lang={lang} headline={headline}/>
      {changes.length>0 && <><h3>{ux("developments")}</h3>
        <ReportLinks reports={changes} lang={lang}/></>}
      {limit>0 && rest.length>0 && <><h3>{ux("allCoverage")}</h3>
        <ReportLinks reports={rest.slice(0,limit)} lang={lang} headline={headline}/></>}
      {remaining>0 && <button className="more-reports" type="button" onClick={()=>{
        const offset=panel.current?.querySelectorAll(":scope > a").length ?? 0;
        setLimit(limit+6);
        requestAnimationFrame(()=>panel.current?.querySelectorAll<HTMLAnchorElement>(":scope > a")[offset]?.focus());
      }}>{ux("moreReports")} · {remaining} <ChevronDown size={16} aria-hidden="true"/></button>}
    </div>
  </details>;
}

function context(story:Story) {
  const headline=editionHeadline(story);
  const detail=story.insight?.edition?.detail;
  const text=detail || (story.summary_kind!=="related" && story.summary_kind!=="metadata" && story.summary?.trim());
  if (!text || text===story.title.trim() || text===headline) return "";
  // Keep the full publisher excerpt in the reader when a long headline
  // already tells the story. Always keep the editorial detail and updates.
  if (!detail && headline.length>=100 && headline.length+text.length>280) return "";
  return preview(text);
}

// Scope each sticky heading to its own list so the next day pushes it away.
// Keep global card indices for focus restoration and incremental loading.
export function StoryList({cards,byDay,lang,folio,today,hidden,children}:{
  cards:Story[];byDay:boolean;lang:Language;folio:boolean;today:boolean;hidden:boolean;
  children:(story:Story,index:number)=>ReactNode;
}) {
  if (!byDay) return <ol className={folio?"folio-stories":"reader-list"} role="list" hidden={hidden} data-today={today}>
    {cards.map(children)}
  </ol>;
  const days = new Map<string,ReactNode[]>();
  cards.forEach((card,index)=>{
    const day = archiveDay(card);
    if (!days.has(day)) days.set(day,[]);
    days.get(day)!.push(children(card,index));
  });
  return [...days].map(([day,rows])=><div key={day} className="folio-day-group" hidden={hidden}>
    {day && <h2 className="folio-day"><time dateTime={day}>{dateLabel(day,lang)}</time></h2>}
    <ol className="folio-stories" role="list">{rows}</ol>
  </div>);
}

export function FolioStory({edition,story,index,lang,events,read,hidden,change,open,link,related,map,status,secondary,match,showEvent,timeline}:{
  secondary?:boolean;match?:ReactNode;showEvent?:()=>void;timeline?:{count:number;open:()=>void};
  edition?:EditorialEdition; story:Story; index:number; lang:Language; events:Story[]; read:boolean; hidden:boolean;
  change?:string; open:()=>void; link?:LeadPair; related?:{key:string;topic:string};
  map?:(edge:string)=>void;status?:string
}) {
  const ux=editionCopy(lang),t=translate(lang);
  const check=story.insight?.check;
  const headline=hidden?t("clipWatch"):editionHeadline(story);
  const start=link?.first===story;
  const deck=hidden || read ? "" : change || (!secondary && index===0 && context(story));
  const section=hidden ? "" : story.insight?.edition?.section || sectionLabel(story,lang);
  const shared=link && section.toLowerCase()!==link.topic.toLowerCase() ? link.topic+" · " : "";
  const reports=hidden ? [] : eventReports(story,events,edition);
  const path = start ? link : related;
  const branch = !hidden && !link && !path && timeline;
  const label = path && (start ? ux("connection") : ux("mapExtra")+" · "+path.topic);
  return <li className="folio-entry" data-linked={link ? start?"start":"end":branch || path ? "branch" : undefined} data-lead={!read && !secondary && !index}>
    <div className="folio-row">
      <button className="card folio-headline" id={"card-"+index} data-story={story.id} data-episode={story.episode?.key}
        data-finished={read} onClick={open}>
        <span className="folio-section">{read && <Check size={14} aria-label={ux("read")}/>}
          {shared}{section}{status && " · "+status}</span>
        <strong lang={hidden?lang:story.display_lang || story.sources[0]?.lang}>{headline}</strong>
        {deck && <span className="folio-deck" data-long={!change && deck.length>240} lang={change?lang:story.display_lang || story.sources[0]?.lang}>{deck}</span>}
      </button>
      {check && !hidden && <Verification shield check={check} sources={story.sources} events={events}
        lang={lang} headline={check.fact===story.title ? story.title : headline} scoped={!!story.insight?.edition?.detail}/>}
    </div>
    {match}
    {reports.length>1 && <ReportDisclosure story={story} events={events} reports={reports} lang={lang} headline={headline}/>}
    {branch && <button className="folio-joint" onClick={branch.open}>
      {ux("reason_coverage")} · {branch.count} <ArrowRight size={17} aria-hidden="true"/>
    </button>}
    {showEvent && <button className="folio-joint" onClick={showEvent}><Network size={15}/>{ux("eventMap")}</button>}
    {!hidden && path && map && <button type="button" className="folio-joint"
      aria-label={start ? label+" · "+path.topic : label} onClick={()=>map(path.key)}>
      {label} <ArrowRight size={17} aria-hidden="true"/>
    </button>}
  </li>;
}
