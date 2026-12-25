import {useState, type ReactNode} from "react";
import {originLink, type Article, type Claim, type Language} from "./data";
import {readingCopy} from "./reading";
import {studio} from "./studioCopy";
import {BookOpen, Check, Copy, Bookmark, ChevronRight, ChevronLeft} from "lucide-react";

export const angles = ["general","timeline","people","numbers","impact","causes","evidence","voices","next","glossary","geography","costs","method","rules","updates"] as const;
export const library = ["qdates","qpeople","qdata","qcompare","qorigin","qclaim","qcontext","qmissing","qlimits","qchange","qterms","qcorrect"] as const;
const filters = ["all","figures","single","multi","marked"] as const;

export function citedText(claims:Claim[], sources:Article[]) {
  const ids = [...new Set(claims.flatMap(c=>c.sources))];
  const reports = ids.map(id=>sources.find(s=>s.id===id && !s.social && !s.local_only));
  if (reports.some(s=>!s) || claims.some(c=>!c.sources.length)) return "";
  return claims.map(c=>c.text+" "+[...new Set(c.sources)].map(id=>"["+(ids.indexOf(id)+1)+"]").join(" ")).join("\n\n")
    +"\n\n"+reports.map((s,i)=>"["+(i+1)+"] "+s!.outlet+" · "+s!.title+" "+(originLink(s!.url)??"")).join("\n");
}

export function matchText(c:Claim, query:string, source:string, filter:typeof filters[number], marked:boolean) {
  const count = new Set(c.sources).size;
  return (!source || c.sources.includes(source)) && c.text.toLowerCase().includes(query.trim().toLowerCase()) &&
    ({all:true,figures:/\p{N}/u.test(c.text),single:count===1,multi:count>1,marked})[filter];
}

export function Studio({claims,sources,lang,busy,explain,children}:{
  claims:Claim[]; sources:Article[]; lang:Language; busy:boolean; explain:(text:string)=>void;
  children:(claims:Claim[],actions:(claim:Claim)=>ReactNode)=>ReactNode;
}) {
  const l=studio[lang];
  const [query,find]=useState("");
  const [filter,pick]=useState<typeof filters[number]>("all");
  const [source,limit]=useState("");
  const [large,enlarge]=useState(false);
  const [space,spread]=useState(false);
  const [focus,guide]=useState(false);
  const [open,expand]=useState(false);
  const [page,go]=useState(0);
  const [marks,mark]=useState(new Set<Claim>());
  const [copied,confirm]=useState("");
  const [manual,fallback]=useState("");
  const ids=[...new Set(claims.flatMap(c=>c.sources))];
  const matches=claims.filter(c=>matchText(c,query,source,filter,marks.has(c)));
  const pos=Math.max(0,Math.min(matches.length-1,page));
  const shown=focus?matches.slice(pos,pos+1):matches;
  const text=citedText(shown,sources);
  const count=claims.map(c=>c.text).join(" ").match(/\S+/gu)?.length??0;
  return <div className={"studio"+(large?" large":"")+(space?" spacious":"")}>
    <details onToggle={e=>expand(e.currentTarget.open)}>
      <summary><BookOpen size={16}/> {l.tools} · {count} {l.words}</summary>
      <input type="search" value={query} placeholder={l.find} aria-label={l.find}
        onChange={e=>{find(e.target.value);go(0)}}/>
      <div className="studio-row">{filters.map(id=><button key={id} aria-pressed={id===filter}
        onClick={()=>{pick(id);go(0)}}>{l[id]}{id==="marked"?" · "+marks.size:""}</button>)}</div>
      <label>{l.source}
        <select value={source} onChange={e=>{limit(e.target.value);go(0)}}>
          <option value="">{l.all} · {ids.length}</option>
          {ids.map(id=>{const s=sources.find(r=>r.id===id);return s && <option key={id} value={id}>{s.outlet} · {s.title}</option>})}
        </select>
      </label>
      <div className="studio-row">
        <button aria-pressed={large} onClick={()=>enlarge(!large)}>{l.larger}</button>
        <button aria-pressed={space} onClick={()=>spread(!space)}>{l.spacing}</button>
        <button aria-pressed={focus} onClick={()=>{guide(!focus);go(0)}}>{l.focus}</button>
        <button disabled={!text} onClick={async()=>{
          try {await navigator.clipboard.writeText(text);confirm(text);fallback("")} catch {fallback(text)}
        }}>{text && copied===text?<><Check size={16}/>{l.copied}</>:<><Copy size={16}/>{l.copy}</>}</button>
      </div>
      {text && manual===text && <textarea readOnly aria-label={l.copy} value={text} onFocus={e=>e.target.select()}/>}
    </details>
    {(source||query||filter!=="all") && <button className="prep" onClick={()=>{limit("");find("");pick("all");go(0)}}>
      {l.clear} · {matches.length}/{claims.length}</button>}
    {!shown.length && <p role="status">{l.empty}</p>}
    {focus && matches.length>0 && <>
      <progress value={pos+1} max={matches.length} aria-label={l.paragraph}/>
      <div className="studio-row">
        <button disabled={pos===0} onClick={()=>go(pos-1)} aria-label={l.prev}><ChevronLeft/></button>
        <button onClick={()=>guide(false)}>{l.all} · {pos+1}/{matches.length}</button>
        <button disabled={pos===matches.length-1} onClick={()=>go(pos+1)} aria-label={l.nextpage}><ChevronRight/></button>
      </div>
    </>}
    {children(shown,c=>(open||focus) && <div className="studio-row">
      <button aria-pressed={marks.has(c)} onClick={()=>{
        const next=new Set(marks); if(next.has(c)) next.delete(c); else next.add(c);mark(next);
      }}><Bookmark size={15}/>{marks.has(c)?l.unmark:l.mark} · {claims.indexOf(c)+1}</button>
      <button disabled={busy} onClick={()=>explain(c.text)}>{readingCopy[lang].explain}</button>
    </div>)}
  </div>
}
