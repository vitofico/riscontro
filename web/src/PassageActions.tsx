import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { type Language } from "./data";
import { translate } from "./i18n";

const labels = {
  it: ["Spiega", "Traduci", "Chiedi", "Spiega questo passaggio", "Traduci questo passaggio in italiano"],
  en: ["Explain", "Translate", "Ask", "Explain this passage", "Translate this passage into English"],
  es: ["Explicar", "Traducir", "Preguntar", "Explica este pasaje", "Traduce este pasaje al español"],
  fr: ["Expliquer", "Traduire", "Demander", "Explique ce passage", "Traduis ce passage en français"],
  de: ["Erklären", "Übersetzen", "Fragen", "Erkläre diese Stelle", "Übersetze diese Stelle ins Deutsche"],
};

const notes={
  en:["Select text within one passage.","Draft preview","Omitted text","Return to passage"],
  es:["Selecciona texto de un solo pasaje.","Vista previa","Texto omitido","Volver al pasaje"],
  fr:["Sélectionnez un seul passage.","Aperçu","Texte omis","Retour au passage"],
  it:["Seleziona un solo passaggio.","Anteprima","Testo omesso","Torna al passaggio"],
  de:["Nur einen Abschnitt auswählen.","Vorschau","Ausgelassener Text","Zurück zum Abschnitt"]
};
type Passage = { node: HTMLElement; text: string; top: boolean };

function passage(node:Node){
  const element=node instanceof Element?node:node.parentElement;
  return element?.closest<HTMLElement>("[data-passage]");
}
function eligible(node:HTMLElement){
  return !!node.dataset.passage && !!node.getClientRects().length &&
    !node.querySelector("*:not(b,strong,em,i,mark)") &&
    !node.querySelector("[hidden],[aria-hidden],[data-passage]");
}

function selectedPassage(article:HTMLElement):Passage|undefined{
  const selection=document.getSelection();
  if(!selection||selection.isCollapsed||selection.rangeCount!==1)return;
  const range=selection.getRangeAt(0);
  const node=passage(range.startContainer);
  if(!node||!article.contains(node)||!eligible(node))return;
  const text=selection.toString().trim();
  if(!text)return;
  const viewport=window.visualViewport;
  // Reserve space for both touch handles and use the larger clear edge.
  const rect=range.getBoundingClientRect();
  const start=viewport?.offsetTop??0;
  const above=rect.top-start-32;
  const below=start+(viewport?.height??innerHeight)-rect.bottom-44;
  const top=above>below;
  if(node!==passage(range.endContainer)||!node.textContent?.includes(text))return {node,text:"",top};
  return {node,text,top};
}

export function passageDraft(text: string, lang: Language, action: number) {
  const prefix = action === 2 ? "" : labels[lang][action + 3] + " ";
  const chars = Array.from(text);
  const room = (action===2 ? 840 : 1000) - Array.from(prefix).length - 3;
  let excerpt=text;
  if(chars.length>room){
    const segments=new Intl.Segmenter(lang,{granularity:"grapheme"});
    let length=0;
    excerpt="";
    for(const {segment} of segments.segment(text)){
      length+=Array.from(segment).length;
      if(length>=room) break;
      excerpt+=segment;
    }
    const last=Math.max(...[". ","? ","! "].map(end=>excerpt.lastIndexOf(end)));
    if(last>excerpt.length*.8) excerpt=excerpt.slice(0,last+1);
    excerpt+="…";
  }
  return prefix + "«" + excerpt + "» ";
}

export function PassageActions({lang, suggest}: {
  lang: Language;
  suggest: (text: string,node:HTMLElement) => void;
}) {
  const [preview,review]=useState<{draft:string;rest:string;action:number;passage:Passage}>();
  const modal=useRef<HTMLDialogElement>(null);
  useEffect(()=>{if(preview)modal.current?.showModal()},[preview]);
  function accept(p:Passage,text:string){
    if(eligible(p.node)&&p.node.isConnected&&p.node.textContent?.includes(p.text)){
      document.getSelection()?.removeAllRanges();
      suggest(text,p.node);
    }
    setSelection(undefined);
    review(undefined);
  }
  const tools = useRef<HTMLDivElement>(null);
  const [selection, setSelection] = useState<Passage>();
  useEffect(() => {
    const bar = tools.current;
    const article = bar?.closest("article");
    if (!bar || !article) return;
    const viewport=window.visualViewport;
    const update = () => {
      if(viewport){
        bar.style.setProperty("--visible-top",viewport.offsetTop+"px");
        bar.style.setProperty("--visible-bottom",Math.max(0,innerHeight-viewport.height-viewport.offsetTop)+"px");
        bar.style.setProperty("--visible-width",viewport.width+"px");
        bar.style.setProperty("--visible-left",viewport.offsetLeft+"px");
        bar.style.setProperty("--visible-height",viewport.height+"px");
      }
      if (!bar.contains(document.activeElement)) setSelection(selectedPassage(article));
      else if (document.activeElement instanceof HTMLElement) {
        const button=document.activeElement.getBoundingClientRect();
        const bounds=bar.getBoundingClientRect();
        if (button.bottom>bounds.bottom) bar.scrollTop+=button.bottom-bounds.bottom;
        if (button.top<bounds.top) bar.scrollTop-=bounds.top-button.top;
      }
    }
    const key = (e: KeyboardEvent) => {
      if(modal.current?.open)return;
      if(e.altKey && e.key==="Enter" && bar.hidden && article.contains(document.activeElement)){
        const node=passage(document.activeElement!);
        if(node&&eligible(node)){
          e.preventDefault();
          const sentence=new Intl.Segmenter(lang,{granularity:"sentence"}).segment(node.textContent??"").containing(0);
          if(!sentence)return;
          setSelection({node,text:sentence.segment.trim(),top:node.getBoundingClientRect().bottom>innerHeight/2});
          requestAnimationFrame(()=>bar.querySelector("button")?.focus());
        }
      }
      if(e.altKey&&e.shiftKey&&["ArrowDown","ArrowUp"].includes(e.key)&&article.contains(document.activeElement)){
        const nodes=[...article.querySelectorAll<HTMLElement>("[data-passage]")].filter(eligible);
        if(!nodes.length)return;
        e.preventDefault();
        const at=nodes.indexOf(document.activeElement as HTMLElement);
        const node=nodes[at<0?0:(at+(e.key==="ArrowUp"?-1:1)+nodes.length)%nodes.length];
        node.tabIndex=-1;
        node.focus();
      }
      if (e.key === "Escape" && !bar.hidden) {
        document.getSelection()?.removeAllRanges();
        setSelection(undefined);
      }
      if (e.altKey && e.key === "Enter" && !bar.hidden) {
        e.preventDefault();
        bar.querySelector("button")?.focus();
      }
    }
    update();
    viewport?.addEventListener("resize",update);
    viewport?.addEventListener("scroll",update);
    document.addEventListener("selectionchange", update);
    document.addEventListener("keydown", key);
    return () => {
      viewport?.removeEventListener("resize",update);
      viewport?.removeEventListener("scroll",update);
      document.removeEventListener("selectionchange", update);
      document.removeEventListener("keydown", key);
    };
  }, [lang]);
  return <><div ref={tools} className="passage-actions" hidden={!selection}
    role="group" aria-label={translate(lang)("question")} aria-keyshortcuts="Alt+Enter"
    data-top={selection?.top}
    onMouseDown={e => e.preventDefault()}
    onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setSelection(undefined); }}>
    {selection&&!selection.text&&<small role="status">{notes[lang][0]}</small>}
    {selection?.text && labels[lang].slice(0,3).map((text, action) =>
      action === 1 && selection.node.dataset.passage !== "original" ? null :
      <button key={text} type="button" onClick={() => {
        const draft=passageDraft(selection.text,lang,action);
        if(!draft.includes("«"+selection.text+"»")){
          const rest=selection.text.slice(draft.slice(draft.indexOf("«")+1,-3).length);
          review({draft,rest,action,passage:selection});
        }else accept(selection,draft);
      }}>{text}</button>)}
    <button type="button" aria-label={translate(lang)("close")} onClick={() => setSelection(undefined)}>
      <X size={17} />
    </button>
  </div>
    {preview&&<dialog ref={modal} className="draft-preview" aria-label={notes[lang][1]} onCancel={()=>review(undefined)}>
      <h3>{notes[lang][1]}</h3><blockquote>{preview.draft}</blockquote>
      <h3>{notes[lang][2]}</h3><blockquote>{preview.rest}</blockquote>
      <button onClick={()=>accept(preview.passage,preview.draft)}>{labels[lang][preview.action]}</button>
      <button onClick={()=>{review(undefined);preview.passage.node.scrollIntoView({block:"center"})}}>{notes[lang][3]}</button>
    </dialog>}
  </>;
}
