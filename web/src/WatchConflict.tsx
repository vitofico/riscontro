import { useState } from "react";
import { dateLabel, type Language } from "./data";
import { watchLimit } from "./watch";

const labels = {
  it: ["Modifiche da più dispositivi. Scegli le frasi da conservare.", "Sincronizza selezione"],
  en: ["Changes from multiple devices. Choose the phrases to keep.", "Sync selection"],
  de: ["Änderungen auf mehreren Geräten. Wähle die zu behaltenden Begriffe.", "Auswahl synchronisieren"],
  fr: ["Modifications sur plusieurs appareils. Choisissez les expressions à garder.", "Synchroniser la sélection"],
  es: ["Cambios en varios dispositivos. Elige las frases que quieres conservar.", "Sincronizar selección"],
};

const untilLabel={it:["Segui fino al","Sempre"], en:["Follow until","No expiry"], es:["Seguir hasta","Sin límite"],de:["Folgen bis","Unbefristet"],fr:["Suivre jusqu’au","Sans limite"]};
const storyLabel={it:"Notizia",en:"Story",es:"Noticia",de:"Artikel",fr:"Article"};
export function WatchConflict({dates,choices, story, lang, disabled, resolve}: {
  /** A story that left the edition has no title, only the date of the last reading or save. */
  story:(id:string)=>{title?:string,date?:string};
  dates:{id:string,local:string,server:string}[]; choices: string[]; lang: Language; disabled: boolean; resolve: (selection:string[],picked:Record<string,string>) => void;
}) {
  const [picked,pick]=useState<Record<string,string>>({});
  const [kept, setKept] = useState(choices);
  const [message, save] = labels[lang];
  return <fieldset disabled={disabled}>
    <legend>{choices.length>watchLimit?message:untilLabel[lang][0]}</legend>
    {dates.map(({id,local,server},i)=>{const {title,date}=story(id);return <fieldset key={id}>
      <legend>{untilLabel[lang][0]} · {title ?? storyLabel[lang]+" "+(i+1)+(date?" · "+dateLabel(date,lang):"")}</legend>
      {[local,server].map(day=><label key={day}><input type="radio" name={"expiry-"+id} checked={picked[id]===day}
        onChange={()=>pick(previous=>({...previous,[id]:day}))}/>{day || untilLabel[lang][1]}</label>)}
    </fieldset>})}
    {choices.length>watchLimit && <>
    {choices.map(phrase => <div key={phrase} style={{overflowWrap:"anywhere"}}>
      <label><input type="checkbox" checked={kept.includes(phrase)} onChange={() =>
        setKept(previous => previous.includes(phrase)
          ? previous.filter(item => item !== phrase) : [...previous, phrase])}/>
        {phrase}</label>
    </div>)}
    <output>{kept.length} / {watchLimit}</output>{" "}
    </>}
    <button disabled={kept.length > watchLimit || dates.some(({id})=>!Object.hasOwn(picked,id))} onClick={() => resolve(kept,picked)}>{save}</button>
  </fieldset>;
}
