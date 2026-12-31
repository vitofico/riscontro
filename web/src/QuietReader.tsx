import {useEffect, useLayoutEffect, useRef, useState} from "react";
import {ArrowDown, ArrowLeft, ArrowRight, Check, X} from "lucide-react";
import {editionHeadline,dateLabel, originLink, reportingDate, type Language, type Story} from "./data";
import {editionCopy} from "./editionCopy";
import {deskCopy} from "./deskCopy";
import {SourceLink} from "./SourceLink";
import {Verification} from "./Verification";
import {sectionLabel} from "./evidence";
import {questionKinds, type Question} from "./profile";
import {matchesQuestion, minutes, readingText, resolveQuestion, type Part, type ReadingPlan} from "./quiet";
import {focusRegion} from "./navigation";
import {QuietArt} from "./QuietArt";
import "./quiet.css";

const questionLabels = {price:"qPrice",start:"qStart",scope:"qScope",outcome:"qOutcome"} as const;

export function Questions({lang, story, events, saved, update, openStory}:{
  openStory?:(id:string, question:string)=>void;
  lang:Language; story?:Story; events:Story[]; saved: Question[]; update:(questions:Question[])=>void;
}) {
  const t = editionCopy(lang);
  const [expanded,setExpanded] = useState(false);
  if (!story && !saved.length) return null;
  const watches = story ? (expanded ? questionKinds : []).map(kind=>saved.find(q=>q.kind===kind && matchesQuestion(q,story))
    ?? {id:story.id,event:story.episode?.key,kind}) : saved;
  const rows = watches.map(q=>({q,...resolveQuestion(q, events)}))
    .sort((a,b)=>Number(!!b.answer)-Number(!!a.answer));
  const answered = rows.filter(r=>r.answer).length;
  return <details className="question-list" onToggle={e => setExpanded(e.currentTarget.open)}>
    <summary>{story ? t("qFollow") : t("qMine")+" · "+saved.length}
      {!story && answered>0 && <span>{t("qAnswer")} · {answered}</span>}
    </summary>
    {story && <p>{t("qNote")}</p>}
    {saved.length>=40 && <p>{t("qLimit")}</p>}
    {rows.map(({q,story:related,answer})=>{
      const followed = saved.includes(q);
      const url = answer && originLink(answer.source.url);
      const title = t(questionLabels[q.kind]);
      return <div key={JSON.stringify([q.id,q.kind])}>
        {!story && (related && openStory ?
          <button className="question-story" id={`question-${q.kind}-${q.id}`}
            onClick={e => openStory(related.id, e.currentTarget.id)}>
            {related.title}<ArrowRight size={16} aria-hidden="true"/>
          </button> : <small>{t("qMissing")}</small>)}
        <strong>{title}</strong>
        {answer ? <>
          <small>{t("qAnswer")} · {dateLabel(answer.source.date,lang)}</small>
          <blockquote lang={answer.source.lang}>{answer.quote}</blockquote>
          {url ? <SourceLink lang={lang} source={answer.source} href={url}/> : <small>{answer.source.outlet}</small>}
        </> : followed && <small>{t("qWait")}</small>}
        {(followed || !answer) && <button disabled={!followed && saved.length>=40}
          onClick={e => {
            if (!story) {
              if (saved.length === 1) focusRegion("collection-picker");
              else e.currentTarget.closest("details")?.querySelector("summary")?.focus();
            }
            update(followed ? saved.filter(other=>other!==q) : [...saved,q]);
          }}>
          {t(followed?"qOff":"qOn")}<span className="visually-hidden"> · {title}{!story && related && " · "+related.title}</span>
        </button>}
      </div>;
    })}
  </details>;
}

export function QuietEntry({lang,plan,start,cover}:{cover?:boolean;lang:Language;plan:ReadingPlan;start:()=>void}) {
  const t = editionCopy(lang);
  const count = plan.parts.length;
  if (!count) return null;
  return <button className="quiet-entry" data-changes={plan.changes} onClick={start}>
    <QuietArt area="" small={!cover}/>
    <span><strong>{t(plan.changes?"sinceRead":cover?"readEdition":"quiet")}</strong>
      <small>{count} {t(count===1?"eventOne":"eventMany")} · {minutes(plan)} min</small>
    </span>
    <ArrowRight size={20} aria-hidden="true"/>
  </button>;
}

export function QuietReader({lang,plan,close,complete,open,suspended,events}:{
  events?:Story[];
  open?:(id:string)=>void; suspended:boolean;
  lang:Language; plan:ReadingPlan; close:()=>void; complete:(part:Part)=>void;
}) {
  const t = editionCopy(lang);
  const dialog = useRef<HTMLDialogElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const tail = useRef<HTMLHRElement>(null);
  const completed = useRef(new Set<Part>());
  const touch = useRef<{x:number;y:number} | null>(null);
  const [event,setEvent] = useState(0);
  const [index,setIndex] = useState(0);
  const [reached,mark] = useState(false);
  const part = plan.parts[event], story = part?.steps[index];
  const last = index===part?.steps.length-1;
  const final = last && event===plan.parts.length-1;
  const text = story && readingText(story);
  const reports = story ? [...new Map(part.members
    .filter(r=>r.id===story.id || r.episode?.step===story.episode?.step)
    .flatMap(r=>r.sources).filter(r=>!r.social && !r.context_only).map(r=>[r.id,r])).values()] : [];
  const title = t(plan.changes?"sinceRead":"quiet");

  useLayoutEffect(()=>{
    if (suspended) return;
    const node=dialog.current!;
    node.showModal();
    scroller.current?.focus({preventScroll:true});
    return ()=>node.close();
  },[suspended]);
  useLayoutEffect(()=>{
    const box=scroller.current;
    if (!box) return;
    box.scrollTop=0;
    box.focus({preventScroll:true});
    const end=tail.current;
    if (!end) return;
    const inspect=()=>{
      if (!document.hidden && document.hasFocus() && box.clientHeight &&
          end.getBoundingClientRect().bottom<=box.getBoundingClientRect().bottom+1) mark(true);
    };
    const observer = new ResizeObserver(inspect);
    observer.observe(box);
    observer.observe(box.firstElementChild!);
    box.addEventListener("scroll",inspect,{passive:true});
    window.addEventListener("focus",inspect);
    document.addEventListener("visibilitychange",inspect);
    inspect();
    return ()=>{
      observer.disconnect();
      box.removeEventListener("scroll",inspect);
      window.removeEventListener("focus",inspect);
      document.removeEventListener("visibilitychange",inspect);
    };
  },[event,index]);
  useEffect(()=>{
    if (reached && last && !completed.current.has(part)) {
      completed.current.add(part);
      complete(part);
    }
  },[reached,last,part,complete]);

  function move(direction:number) {
    if (!part || (direction>0 && !reached) || (direction<0 && !index && !event)) return;
    mark(false);
    if (direction>0 && last) {setEvent(event+1);setIndex(0);}
    else if (direction<0 && !index) {setEvent(event-1);setIndex(plan.parts[event-1].steps.length-1);}
    else setIndex(index+direction);
  }

  return <dialog ref={dialog} className="quiet-reader" aria-label={title} onCancel={e=>{e.preventDefault();close();}}
    onKeyDown={e=>{
      if (!e.altKey && !e.ctrlKey && !e.metaKey && !e.repeat && (e.key==="ArrowLeft" || e.key==="ArrowRight")) {
        e.preventDefault();
        move(e.key==="ArrowLeft"?-1:1);
      }
    }}>
    <div className="quiet-page">
      <div className="quiet-bar"><span>{title}</span>
        <button onClick={close} aria-label={t("quietExit")}><X aria-hidden="true"/></button>
      </div>
      {story && <div className="quiet-count">
        {t("quietEvent")} {event+1}/{plan.parts.length}
        {part.steps.length>1 && <> · {t("quietStep")} {index+1}/{part.steps.length}</>}
        <div><i style={{width:100*(event+(index+1)/part.steps.length)/plan.parts.length+"%"}}/></div>
      </div>}
      <div ref={scroller} className="quiet-scroll" tabIndex={-1} aria-labelledby="quiet-title" role="region"
        onTouchStart={e=>{
          const p=e.touches[0];
          touch.current=e.touches.length===1 ? {x:p.clientX,y:p.clientY} : null;
        }}
        onTouchCancel={()=>{touch.current=null;}}
        onTouchEnd={e=>{
          const start=touch.current;
          touch.current=null;
          if (!start || !window.getSelection()?.isCollapsed) return;
          const p=e.changedTouches[0];
          const dx=p.clientX-start.x,dy=p.clientY-start.y;
          if (Math.abs(dx)>Math.max(60,Math.abs(dy)*1.5)) move(dx<0?1:-1);
        }}>
        {story ? <div key={event+"-"+index} className="quiet-body">
          <QuietArt area={story.country}/>
          <div className="quiet-meta">{sectionLabel(story,lang)} · {reportingDate(story,lang)}</div>
          <h2 id="quiet-title" lang={story.display_lang || lang}>{editionHeadline(story)}</h2>
          {story.insight?.brief && <small>{deskCopy[lang].summary}</small>}
          {text && <p className="quiet-text" lang={story.insight?.brief?lang:story.display_lang || story.sources[0]?.lang || lang}>{text}</p>}
          <hr ref={tail}/>
          {open && <button className="quiet-open" onClick={()=>open(story.id)}>
            {t("openStory")} <ArrowRight size={17} aria-hidden="true"/>
          </button>}
          {story.insight && <div className="story-evidence">
            <Verification check={story.insight.check} lang={lang} events={events} sources={reports} shownText={text || undefined} scoped={!!story.insight.edition?.detail} headline={story.insight.check.fact===story.title?story.title:editionHeadline(story)}/>
          </div>}
          {!!reports.length && <details className="quiet-sources">
            <summary>{t("quietInfo")} · {reports.length}</summary>
            {reports.map(report=>{
              const url=originLink(report.url);
              return <div key={report.id}>
                {url?<SourceLink href={url} source={report} lang={lang}/>:<b>{report.outlet}</b>}
                <p lang={report.lang}>{report.title}</p>
                {report.text && report.text!==report.title && <p lang={report.lang}>{report.text}</p>}
              </div>;
            })}
          </details>}
        </div> : <div className="quiet-finish">
          <QuietArt area=""/>
          <Check size={32} aria-hidden="true"/>
          <h2 id="quiet-title">{t(plan.changes?"caught":"quietDone")}</h2>
          {plan.changes && <p>{t("allChanges")}</p>}
          <button onClick={close}>{t("quietBack")}</button>
        </div>}
      </div>
      {story && <div className="quiet-nav">
        <button disabled={!event&&!index} onClick={()=>move(-1)}><ArrowLeft size={17}/>{t("quietPrev")}</button>
        <button disabled={!reached} onClick={()=>move(1)}>
          {reached ? <>{t(final?"quietEnd":"quietNext")}<ArrowRight size={17}/></>
            : <>{t("quietScroll")}<ArrowDown size={17}/></>}
        </button>
      </div>}
    </div>
  </dialog>;
}
