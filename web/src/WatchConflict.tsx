import { useState } from "react";
import type { Language } from "./data";
import { watchLimit } from "./watch";

const labels = {
  it: ["Modifiche da più dispositivi. Scegli le frasi da conservare.", "Sincronizza selezione"],
  en: ["Changes from multiple devices. Choose the phrases to keep.", "Sync selection"],
  de: ["Änderungen auf mehreren Geräten. Wähle die zu behaltenden Begriffe.", "Auswahl synchronisieren"],
  fr: ["Modifications sur plusieurs appareils. Choisissez les expressions à garder.", "Synchroniser la sélection"],
  es: ["Cambios en varios dispositivos. Elige las frases que quieres conservar.", "Sincronizar selección"],
};

export function WatchConflict({choices, lang, disabled, resolve}: {
  choices: string[]; lang: Language; disabled: boolean; resolve: (selection:string[]) => void;
}) {
  const [kept, setKept] = useState(choices);
  const [message, save] = labels[lang];
  return <fieldset disabled={disabled}>
    <legend>{message}</legend>
    {choices.map(phrase => <div key={phrase} style={{overflowWrap:"anywhere"}}>
      <label><input type="checkbox" checked={kept.includes(phrase)} onChange={() =>
        setKept(previous => previous.includes(phrase)
          ? previous.filter(item => item !== phrase) : [...previous, phrase])}/>
        {phrase}</label>
    </div>)}
    <output>{kept.length} / {watchLimit}</output>{" "}
    <button disabled={kept.length > watchLimit} onClick={() => resolve(kept)}>{save}</button>
  </fieldset>;
}
