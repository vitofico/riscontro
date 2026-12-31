import { useEffect, useRef,useState } from "react";
import { ArrowLeft, Ruler } from "lucide-react";

export function ReadingBar({back, label, position, total,lang,children}: {
  children?:React.ReactNode;
  lang:import("./data").Language;
  back: () => void;
  label: string;
  position: number;
  total: number;
}) {
  const [ruler,setRuler]=useState(false);
  const marker=useRef<HTMLSpanElement>(null);
  const rulerName={en:"Reading ruler",es:"Guía de lectura",it:"Guida alla lettura",fr:"Guide de lecture",de:"Lesehilfe"}[lang];
  function move(direction:number){
    const node=marker.current;
    const root=bar.current?.closest("article");
    if(!node||!root)return;
    const current=node.getBoundingClientRect().top;
    const area=window.visualViewport;
    const top=(area?.offsetTop??0)+65;
    const bottom=(area?.offsetTop??0)+(area?.height??innerHeight)-40;
    const target=document.elementsFromPoint(innerWidth/2,current+4).find(x=>root.contains(x)&&!bar.current?.contains(x));
    const step=parseFloat(getComputedStyle(target??root).lineHeight)||24;
    const next=current+direction*step;
    if(next<top||next>bottom)window.scrollBy({top:direction*step,behavior:"instant"});
    else node.style.top=next+"px";
  }
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const node = bar.current;
    const article = node?.closest("article");
    if (!node || !article) return;
    let last = window.scrollY;
    const update = () => {
      const top = article.getBoundingClientRect().top;
      // Ignore jitter from mobile browser chrome and small changes in layout.
      if (top >= -12 || window.scrollY < last - 8) node.removeAttribute("data-away");
      else if (window.scrollY > last + 12) node.dataset.away = "";
      else return;
      last = window.scrollY;
    };
    window.addEventListener("scroll", update, {passive: true});
    return () => window.removeEventListener("scroll", update);
  }, []);
  return <div className="reading-bar" ref={bar}>
    <button className="back back-brief" onClick={back}><ArrowLeft size={17}/>{label}</button>
    <button type="button" aria-pressed={ruler} title={rulerName} aria-label={rulerName} onClick={()=>setRuler(!ruler)}
      onKeyDown={e=>{if(ruler&&(e.key==="ArrowUp"||e.key==="ArrowDown")){e.preventDefault();move(e.key==="ArrowUp"?-1:1);}}}><Ruler size={18} aria-hidden="true"/></button>
    {ruler && <span className="reading-ruler" aria-hidden ref={marker}/>}
    {children}
    {!children && total > 1 && position >= 0 && <small>{position + 1} / {total}</small>}
  </div>;
}
