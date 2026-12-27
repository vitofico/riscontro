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

type Passage = { node: HTMLElement; text: string; top: boolean };

// Only accept a single marked text run. Never include a neighbouring private
// report, citation label, form value or arbitrary selection from the document.
function selectedPassage(article: HTMLElement): Passage | undefined {
  const selection = document.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount !== 1) return;
  const range = selection.getRangeAt(0);
  const node = range.startContainer.parentElement;
  if (range.startContainer !== range.endContainer || !node?.dataset.passage ||
      !article.contains(node) || !node.getClientRects().length) return;
  const text = selection.toString().trim();
  if (!text) return;
  return { node, text, top: range.getBoundingClientRect().bottom > window.innerHeight * .65 };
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
  suggest: (text: string) => void;
}) {
  const tools = useRef<HTMLDivElement>(null);
  const [selection, setSelection] = useState<Passage>();
  useEffect(() => {
    const bar = tools.current;
    const article = bar?.closest("article");
    if (!bar || !article) return;
    const update = () => {
      if (!bar.contains(document.activeElement)) setSelection(selectedPassage(article));
    }
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !bar.hidden) {
        document.getSelection()?.removeAllRanges();
        setSelection(undefined);
      }
      if (e.altKey && e.key === "Enter" && !bar.hidden) {
        e.preventDefault();
        bar.querySelector("button")?.focus();
      }
    }
    document.addEventListener("selectionchange", update);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("selectionchange", update);
      document.removeEventListener("keydown", key);
    };
  }, []);
  return <div ref={tools} className="passage-actions" hidden={!selection}
    role="group" aria-label={translate(lang)("question")} aria-keyshortcuts="Alt+Enter"
    data-top={selection?.top}
    onMouseDown={e => e.preventDefault()}
    onBlur={e => { if (!e.currentTarget.contains(e.relatedTarget)) setSelection(undefined); }}>
    {selection && labels[lang].slice(0,3).map((text, action) =>
      action === 1 && selection.node.dataset.passage !== "original" ? null :
      <button key={text} type="button" onClick={() => {
        if (selection.node.dataset.passage && selection.node.isConnected && selection.node.getClientRects().length &&
            selection.node.textContent?.includes(selection.text)) {
          const draft=passageDraft(selection.text,lang,action);
          if(!draft.includes("«"+selection.text+"»") &&
              !window.confirm(labels[lang][action]+" · "+draft+"\n\n"+selection.text.slice(draft.slice(draft.indexOf("«")+1,-3).length))) return;
          document.getSelection()?.removeAllRanges();
          suggest(draft);
        }
        setSelection(undefined);
      }}>{text}</button>)}
    <button type="button" aria-label={translate(lang)("close")} onClick={() => setSelection(undefined)}>
      <X size={17} />
    </button>
  </div>;
}
