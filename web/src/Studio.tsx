import {createPortal} from "react-dom";
import {useEffect,useRef,useState, type ReactNode} from "react";
import {normalize} from "./query";
import {originCount,originLink, type Article, type Claim, type Language} from "./data";
import {readingCopy} from "./reading";
import {studio} from "./studioCopy";
import {BookOpen, Check, Copy, Bookmark, ChevronRight, ChevronLeft} from "lucide-react";

export const filters = ["all","figures","measure","disputed","single","multi","independent","marked"] as const;

function copyIssue(claims:Claim[],sources:Article[]) {
  const refs=claims.flatMap(c=>c.sources.map(id=>sources.find(s=>s.id===id)));
  if(claims.some(c=>!c.sources.length)||refs.some(s=>!s)) return "missing";
  return refs.some(s=>s?.social || s?.local_only) ? "restricted" : undefined;
}

export function citedText(claims:Claim[], sources:Article[], markdown=false, revision="") {
  if(!claims.length)return "";
  const ids = [...new Set(claims.flatMap(c=>c.sources))];
  const reports = ids.map(id=>sources.find(s=>s.id===id && !s.social && !s.local_only));
  if (reports.some(s=>!s) || claims.some(c=>!c.sources.length)) return "";
  const literal=(s:string)=>markdown?s.replace(/[\\*_<>[\]#\x60]/gu,"\\$&"):s;
  return (revision?literal(revision)+"\n\n":"")+claims.map(c=>literal(c.text)+" "+[...new Set(c.sources)].map(id=>"["+(ids.indexOf(id)+1)+"]").join(" ")).join("\n\n")
    +"\n\n"+reports.map((s,i)=>(markdown?"- ":"")+"["+(i+1)+"] "+literal(s!.outlet+" · "+s!.title+(s!.date?" · "+s!.date:""))+" "+(originLink(s!.url)??"")).join("\n");
}

// Month names as the interface languages write them in a date.
const months=(langs:Language[])=>langs.flatMap(lang=>{
  const format=new Intl.DateTimeFormat(lang,{day:"numeric",month:"long",timeZone:"UTC"});
  return Array.from({length:12},(_,i)=>format.formatToParts(Date.UTC(2026,i,1)).find(p=>p.type==="month")!.value);
}).flatMap(name=>[name,name[0].toUpperCase()+name.slice(1)]).join("|");
// A round number that opens a sentence before a noun is a count: 2000 morti.
const years=/(?!(?<=^|[.!?]\s)\d\d00\s+\p{L}{4,})\b(?:19|20)\d{2}(?:-\d{2}-\d{2})?\b(?!\s*(?:%|€|USD|EUR))/gu;
const dayMonth=new RegExp(String.raw`(?<![\p{N}.,])(?:\d{1,2}\s*[-–]\s*)?\d{1,2}(?:st|nd|rd|th|er|º|°|\.)?\s+(?:(?:de|of)\s+)?(?:${months(["it","es","en","fr","de"])})(?!\p{L})`,"gu");
// Only English puts the month first. "In May 12 people" is a count.
const monthDay=new RegExp(String.raw`(?<!\p{L}|\b[Ii][mn]\s)(?:${months(["en"])})\s+\d{1,2}(?:st|nd|rd|th)?(?:\s*[-–]\s*\d{1,2})?(?![\p{L}\p{N}]|[.,]\p{N}|\s*[%€])`,"gu");
// The mark for a year keeps "By May 2026 12 people" from reading as May 12.
const measured=(text:string)=>/\p{N}/u.test(text.replace(years,"·").replace(dayMonth,"").replace(monthDay,""));

export function matchText(c:Claim, query:string, source:string, filter:typeof filters[number], marked:boolean, sources:Article[]=[]) {
  const count = new Set(c.sources).size;
  return (!source || c.sources.includes(source)) && normalize(c.text).includes(normalize(query.trim())) &&
    ({all:true,measure:measured(c.text),disputed:c.kind==="disputed",figures:/\p{N}/u.test(c.text),single:count===1,multi:count>1,
      independent:filter==="independent" && originCount({sources:sources.filter(s=>c.sources.includes(s.id) && s.origin && s.outlet && !s.context_only)})>1,marked})[filter];
}

function layout(){
  try{return localStorage.getItem("riscontro.studio.layout")??"";}catch{return "";}
}
export function Studio({version,claims,sources,lang,busy,explain,children,toolSlot}:{
  version:number;
  toolSlot: HTMLDivElement | null;
  claims:Claim[]; sources:Article[]; lang:Language; busy:boolean; explain?:(text:string)=>void;
  children:(claims:Claim[],actions?: (claim:Claim)=>ReactNode)=>ReactNode;
}) {
  const l=studio[lang];
  const [query,find]=useState("");
  const [filter,pick]=useState<typeof filters[number]>("all");
  const [source,limit]=useState("");
  const [large,enlarge]=useState(()=>layout().includes("L"));
  const [space,spread]=useState(()=>layout().includes("S"));
  useEffect(()=>{
    try{localStorage.setItem("riscontro.studio.layout",(large?"L":"")+(space?"S":""));}catch{/* Storage optional */}
  },[large,space]);
  const [undo,setUndo]=useState<Map<string,string>>();
  const [markdown,setMarkdown]=useState(false);
  const [header,setHeader]=useState(false);
  const [focus,guide]=useState(false);
  const [open,expand]=useState(false);
  const [page,go]=useState(0);
  const [marks,mark]=useState(new Map<string,string>());
  const identity=(c:Claim)=>JSON.stringify([claims.indexOf(c),c.kind,c.sources]);
  const marked=(c:Claim)=>marks.get(identity(c))===c.text;
  const changed=claims.some(c=>marks.has(identity(c)) && !marked(c));
  const [copied,confirm]=useState("");
  const [manual,fallback]=useState("");
  const manualArea=useRef<HTMLTextAreaElement>(null);
  async function copy(value:string){
    try{await navigator.clipboard.writeText(value);confirm(value);fallback("");}
    catch{confirm("");fallback(value);requestAnimationFrame(()=>manualArea.current?.focus());}
  }
  const ids=[...new Set(claims.flatMap(c=>c.sources))];
  const matches=claims.filter(c=>matchText(c,query,source,filter,marked(c),sources));
  const pos=Math.max(0,Math.min(matches.length-1,page));
  const shown=focus?matches.slice(pos,pos+1):matches;
  const text=citedText(shown,sources,markdown,header?l.version+" "+version:"");
  function refine(q:string,s:string,f:typeof filter){
    const next=claims.filter(c=>matchText(c,q,s,f,marked(c),sources));
    go(Math.max(0,next.indexOf(matches[pos])));
    find(q);limit(s);pick(f);
  }
  const issue=copyIssue(shown,sources);
  const subset=issue?shown.filter(c=>!copyIssue([c],sources)):[];
  const excluded=shown.filter(c=>!subset.includes(c));
  const approved=citedText(subset,sources,markdown,header?l.version+" "+version:"");
  const blocked=!!manual&&manual===(text||approved);
  const [nextMark,omit]={
    en:["Next mark","Excluded paragraphs"],it:["Segno successivo","Paragrafi esclusi"],
    es:["Siguiente marca","Párrafos excluidos"],fr:["Repère suivant","Paragraphes exclus"],
    de:["Nächste Markierung","Ausgeschlossene Absätze"]
  }[lang];
  return <div data-subset={shown.length !== claims.length} className={"studio"+(large?" large":"")+(space?" spacious":"")}>
    {(source||query||filter!=="all") && <button className="prep" onClick={()=>{limit("");find("");pick("all");go(0)}}>
      {l.clear} · {matches.length}/{claims.length}</button>}
    {undo && <button className="prep" onClick={()=>{mark(undo);setUndo(undefined)}}>{l.undo}</button>}
    {!shown.length && <p role="status">{l.empty}</p>}
    {focus && matches.length>0 && <>
      <small role="status">{l.paragraph} · {claims.indexOf(matches[pos])+1}/{claims.length}</small>
      <progress value={pos+1} max={matches.length} aria-label={l.paragraph}/>
      <div className="studio-row">
        <button disabled={pos===0} onClick={()=>go(pos-1)} aria-label={l.prev}><ChevronLeft/></button>
        <button onClick={()=>guide(false)}>{l.all} · {pos+1}/{matches.length}</button>
        <button disabled={pos===matches.length-1} onClick={()=>go(pos+1)} aria-label={l.nextpage}><ChevronRight/></button>
      </div>
    </>}
    {children(shown,open||focus ? c=><div className="studio-row">
      <button aria-pressed={marked(c)} onClick={()=>{
        const next=new Map(marks);
        setUndo(marked(c)?marks:undefined);
        if(marked(c)) next.delete(identity(c)); else next.set(identity(c),c.text);
        mark(next);
      }}><Bookmark size={15}/>{marked(c)?l.unmark:l.mark} · {claims.indexOf(c)+1}</button>
      {!focus&&matches.some(marked)&&<button onClick={e=>{
        const current=matches.indexOf(c);
        const next=matches.findIndex((claim,i)=>i>current&&marked(claim));
        const target=e.currentTarget.closest(".studio")?.querySelectorAll<HTMLElement>("[data-claim]")[next<0?matches.findIndex(marked):next];
        if(target){target.tabIndex=-1;target.focus({preventScroll:true});target.scrollIntoView({block:"center"});}
      }}>{nextMark}</button>}
      {focus&&<details><summary>{l.source}</summary>{sources.filter(s=>c.sources.includes(s.id)&&!s.local_only&&!s.social).map(s=>
        <p key={s.id} lang={s.lang}>{s.outlet} · {s.title}<br/>{s.text}</p>)}</details>}
      {explain && <button disabled={busy} onClick={()=>explain(c.text)}>{readingCopy[lang].explain}</button>}
    </div> : undefined)}
    {toolSlot && createPortal(<details className="studio-tools" onToggle={e=>expand(e.currentTarget.open)}>
      <summary><BookOpen size={16}/> {l.tools}</summary>
      {changed && <small role="status">{({
        en:"A marked paragraph changed. Review it before marking again.",
        it:"Un paragrafo segnato è cambiato. Controllalo prima di segnarlo di nuovo.",
        es:"Cambió un párrafo marcado. Revísalo antes de volver a marcarlo.",
        fr:"Un paragraphe marqué a changé. Vérifiez-le avant de le marquer à nouveau.",
        de:"Ein markierter Absatz wurde geändert. Prüfe ihn vor dem erneuten Markieren."
      })[lang]}</small>}
      <input type="search" value={query} placeholder={l.find} aria-label={l.find}
        onChange={e=>{refine(e.target.value,source,filter)}}/>
      <div className="studio-row">{filters.map(id=><button key={id} aria-pressed={id===filter}
        onClick={()=>{refine(query,source,id)}}>{l[id]}{" · "+claims.filter(c=>matchText(c,query,source,id,marked(c),sources)).length}</button>)}</div>
      <label>{l.source}
        <select value={source} onChange={e=>{refine(query,e.target.value,filter)}}>
          <option value="">{l.all} · {ids.length}</option>
          {ids.map(id=>{const s=sources.find(r=>r.id===id);return s && <option key={id} value={id}>{s.outlet} · {s.title}</option>})}
        </select>
      </label>
      <div className="studio-row">
        <button aria-pressed={large} onClick={()=>enlarge(!large)}>{l.larger}</button>
        <button aria-pressed={space} onClick={()=>spread(!space)}>{l.spacing}</button>
        <button aria-pressed={focus} onClick={()=>{guide(!focus);go(0)}}>{l.focus}</button>
        {(large||space)&&<button onClick={()=>{spread(false);enlarge(false)}}>{l.typography}</button>}
        <button aria-pressed={markdown} onClick={()=>setMarkdown(!markdown)}>Markdown</button>
        <button aria-pressed={header} onClick={()=>setHeader(!header)}>{l.version} {version}</button>
        <button disabled={!text} onClick={()=>copy(text)}>{text && copied===text?<><Check size={16}/>{l.copied}</>:<><Copy size={16}/>{l.copy}</>}</button>
      </div>
      {issue && <small role="status">{l[issue]}</small>}
      {approved&&<details key={JSON.stringify([shown.map(identity),approved])}>
        <summary>{l.copy} · {subset.length}/{shown.length}</summary>
        <strong>{omit} · {excluded.map(c=>claims.indexOf(c)+1).join(", ")}</strong>
        <textarea ref={manualArea} readOnly value={approved} aria-label={l.copy} onFocus={e=>e.target.select()}/>
        <button onClick={()=>copy(approved)}>
          {copied===approved?l.copied:l.copy} · {subset.length}
        </button>
      </details>}
      <small role="status" className={blocked?undefined:"visually-hidden"}>{blocked?l.blocked:copied&&copied===(text||approved)?l.copied:""}</small>
      {text && blocked && <textarea ref={manualArea} readOnly aria-label={l.copy} value={text} onFocus={e=>e.target.select()}/>}
    </details>, toolSlot)}
  </div>
}
