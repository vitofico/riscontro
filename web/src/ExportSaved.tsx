import { useEffect, useRef, useState } from "react";
import { Download } from "lucide-react";
import { offlineEdition, downloadSaved, matchesDownload, type ExportOptions } from "./offline";
import { readerCopy } from "./readerCopy";
import { translate } from "./i18n";
import { sensitive, type Language, type Story } from "./data";
import { selectionChanges,changeSelection, inSaveRange, currentReports, matchesExport, needsExport } from "./exportSelection";
import "./exportSelection.css";

const labels = {
  en: ["Choose stories", "Title or publication", "Include matches", "Exclude matches", "Only new or updated stories", "Current reports"],
  it: ["Scegli le notizie", "Titolo o testata", "Includi risultati", "Escludi risultati", "Solo notizie nuove o aggiornate", "Articoli attuali"],
  es: ["Elegir noticias", "Título o medio", "Incluir resultados", "Excluir resultados", "Solo noticias nuevas o actualizadas", "Artículos actuales"],
  fr: ["Choisir les sujets", "Titre ou média", "Inclure les résultats", "Exclure les résultats", "Seulement les sujets nouveaux ou actualisés", "Articles actuels"],
  de: ["Beiträge auswählen", "Titel oder Medium", "Treffer hinzufügen", "Treffer entfernen", "Nur neue oder aktualisierte Beiträge", "Aktuelle Berichte"],
};

export function ExportSaved({
  stories,
  events,
  lang,
  live,
  history,
  savedDays,
  soften,
  onDownload,
}: {
  stories: Story[];
  events: Story[];
  lang: Language;
  live: boolean;
  history?: import("./profile").Profile["exports"];
  soften: boolean;
  savedDays?:import("./profile").Profile["savedDays"];
  onDownload: (downloaded: Story[],options: ExportOptions) => void;
}) {
  const r = readerCopy(lang),
    t = translate(lang);
  const [options, setOptions] = useState<ExportOptions>({});
  const [appearance, setAppearance] = useState(false);
  const [file, setFile] = useState<ReturnType<typeof downloadSaved>>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!file) return;
    const release = () => setFile(undefined);
    const timer = window.setTimeout(release, 30000);
    window.addEventListener("pagehide", release);
    return () => {
      window.removeEventListener("pagehide", release);
      window.clearTimeout(timer);
      URL.revokeObjectURL(file.url);
    };
  }, [file]);
  // Keep explicit selections and privacy options when filtering saved stories.
  // Discard any old manual download if the visible edition changes.
  const revision = JSON.stringify(stories.map(s => [s.id, s.version]));
  useEffect(() => {
    setFile(undefined);
    setFailed(false);
  }, [revision]);
  const [selection, setIds] = useState<Set<string>>();
  useEffect(()=>{measureSize(undefined);remember(undefined)},[revision]);
  const ids = selection ?? new Set(stories.map(s => s.id));
  const [previous,remember]=useState<Set<string>>();
  const [language,chooseLanguage]=useState("");
  const [size,measureSize]=useState<number>();
  const extra={
    en:["Undo","Hidden selections","Estimate size","Edition title","One story per page","Language"],
    it:["Annulla","Selezioni nascoste","Stima dimensioni","Titolo edizione","Una notizia per pagina","Lingua"],
    es:["Deshacer","Selecciones ocultas","Estimar tamaño","Título de edición","Una noticia por página","Idioma"],
    fr:["Annuler","Sélections masquées","Estimer la taille","Titre de l’édition","Un article par page","Langue"],
    de:["Rückgängig","Ausgeblendete Auswahl","Größe schätzen","Ausgabetitel","Ein Artikel pro Seite","Sprache"]
  }[lang];
  const [from,setFrom]=useState("");
  const [to,setTo]=useState("");
  const [startDate,endDate,unknown]={
    en:["Saved from","Saved through","Save date unknown"],
    it:["Salvate dal","Salvate fino al","Data di salvataggio sconosciuta"],
    es:["Guardadas desde","Guardadas hasta","Fecha de guardado desconocida"],
    de:["Gespeichert ab","Gespeichert bis","Speicherdatum unbekannt"],
    fr:["Enregistrés du","Enregistrés au","Date d’enregistrement inconnue"]
  }[lang];
  const [query, search] = useState("");
  const [choose, placeholder, include, exclude, fresh, reports] = labels[lang];
  const selected = stories.filter(s => ids.has(s.id));
  const delta=selectionChanges(selected,history,lang,options);
  const title = (s: Story) => soften && sensitive(s) ? t("clipWatch") : s.title;
  const matches = stories.filter(s => inSaveRange(s,savedDays,from,to)&& (!language || s.sources.some(a=>!a.social&&a.lang===language)) && matchesExport(title(s), s, query));
  const matchedCount = matches.filter(s => ids.has(s.id)).length;
  function invalidate() {
    measureSize(undefined);
    setFile(undefined);
    setFailed(false);
  }
  function select(next: Set<string>) {
    remember(ids);
    setIds(next);
    invalidate();
  }
  function start() {
    if (!selected.length) return;
    const { typeface, measure } = document.documentElement.dataset;
    try {
      setFile(
        downloadSaved(selected, events, lang, live, {
          ...options,
          sans: appearance && typeface === "sans",
          narrow: appearance && measure === "narrow",
        }),
      );
      setFailed(false);
    } catch {
      setFile(undefined);
      setFailed(true);
      return;
    }
    onDownload(selected,options);
  }
  return (
    <div className="export-saved">
      <button
        disabled={!selected.length}
        className="download-saved"
        aria-describedby="offline-note"
        onClick={start}
      >
        <Download size={16} /> {t("offline")} · {selected.length}
      </button>
      <small id="offline-note">
        {t("fileNote")} {soften && selected.some(sensitive) && <strong>{r("fullExport")}</strong>}
      </small>
      <details className="export-picker">
        <summary>{choose} · {selected.length}/{stories.length}</summary>
        <input type="search" aria-label={placeholder} placeholder={placeholder}
          value={query} onChange={e => search(e.target.value)} />
        <label>{startDate}<input type="date" max={to} value={from} onChange={e=>setFrom(e.target.value)}/></label>
        <label>{endDate}<input type="date" min={from} value={to} onChange={e=>setTo(e.target.value)}/></label>
        {(from||to)&&<small>{unknown} · {stories.filter(s=>!inSaveRange(s,savedDays,"0001-01-01","")).length}</small>}
        <label>{extra[5]}<select value={language} onChange={e=>chooseLanguage(e.target.value)}>
          <option value="">—</option>
          {[...new Set(stories.flatMap(s=>s.sources.filter(a=>!a.social).map(a=>a.lang)))].sort().map(code=>
            <option key={code} value={code}>{code.toUpperCase()}</option>)}
        </select></label>
        {(query.trim()||language||from||to) && <small role="status">
          {t("matchesCount")} · {matches.length} · {choose} · {matchedCount}/{selected.length} · {extra[1]} · {selected.length-matchedCount}
        </small>}
        <div className="bulk">
          <button disabled={!matches.length} onClick={() => select(changeSelection(ids, matches, true))}>{include}</button>
          <button disabled={!matches.length} onClick={() => select(changeSelection(ids, matches, false))}>{exclude}</button>
          {previous && <button onClick={()=>{setIds(previous);remember(undefined);invalidate()}}>{extra[0]}</button>}
          {(query.trim()||language||from||to) && <button disabled={!matches.length}
            onClick={() => select(new Set(matches.map(s => s.id)))}>
            {r("onlyResults")}
          </button>}
          <details>
            <summary>{{en:"Changes since previous download requests",it:"Modifiche dalle precedenti richieste di download",es:"Cambios desde solicitudes de descarga anteriores",fr:"Modifications depuis les demandes de téléchargement précédentes",de:"Änderungen seit früheren Downloadanfragen"}[lang]} · +{delta.added.length} Δ{delta.revised.length} −{delta.removed.length}</summary>
            <a download={"riscontro-"+lang+"-changes.json"} href={"data:application/json;charset=utf-8,"+encodeURIComponent(JSON.stringify({language:lang,options,...delta},null,2))}>JSON ↓</a>
            <ul>{[...delta.added,...delta.revised,...delta.removed].map(id=>{
              const item=stories.find(s=>s.id===id);
              return <li key={id}>{delta.added.includes(id)?"+":delta.revised.includes(id)?"Δ":"−"} {item?title(item):id}</li>;
            })}</ul>
          </details>
          <button onClick={() => select(new Set(matches.filter(s => needsExport(s, history, lang,options)).map(s => s.id)))}>{fresh}</button>
        </div>
        <div className="choices">
          {!matches.length && <small>{t("emptyFeed")}</small>}
          {matches.map(s => (
            <label key={s.id}>
              <input type="checkbox" checked={ids.has(s.id)}
                onChange={e => select(changeSelection(ids, [s], e.target.checked))} />
              <span lang={soften && sensitive(s) ? lang : s.display_lang || s.sources[0]?.lang}>{title(s)}</span>
            </label>
          ))}
        </div>
        <small aria-live="polite">{t("saved")} · {selected.length}/{stories.length} · {reports} · {currentReports(selected)}</small>
      </details>
      <details>
        <summary>{r("options")}</summary>
        <label>{extra[3]}<input maxLength={120} value={options.editionTitle??""} onChange={e=>{invalidate();setOptions({...options,editionTitle:e.target.value})}}/></label>
        <label><input type="checkbox" checked={!!options.printPages} onChange={e=>{invalidate();setOptions({...options,printPages:e.target.checked})}}/>{extra[4]}</label>
        <button disabled={!selected.length} onClick={()=>{
          const { typeface, measure } = document.documentElement.dataset;
          const html=offlineEdition(selected,events,lang,live,new Date(),{...options,sans:appearance&&typeface==="sans",narrow:appearance&&measure==="narrow"});
          measureSize(new Blob([html]).size);
        }}>{extra[2]} {size!==undefined && Math.ceil(size/1024)+" KiB"}</button>
        {(["current", "noUrls", "noTime", "neutral", "revisit"] as const).map(
          (key) => (
            <label key={key}>
              <input
                type="checkbox"
                name={key}
                checked={!!options[key]}
                disabled={key === "revisit" && options.noUrls}
                onChange={(e) => {
                  setOptions({
                    ...options,
                    [key]: e.target.checked,
                    ...(key === "noUrls" && e.target.checked
                      ? { revisit: false }
                      : {}),
                  });
                  invalidate();
                }}
              />
              {r(key)} {key === "revisit" && options.noUrls && r("linksRequired")}
            </label>
          ),
        )}
        <label>
          <input
            type="checkbox"
            checked={appearance}
            onChange={(e) => {
              setAppearance(e.target.checked);
              invalidate();
            }}
          />
          {r("appearance")}
        </label>
      </details>
      <div role="status">
        {failed
          ? <>{r("failed")} <button className="prep" onClick={start}>{t("retry")}</button></>
          : file && (
              <>
                {r("started")} · {({
                  en:"Check your downloads to confirm the file was saved.",
                  it:"Controlla i download per verificare il salvataggio.",
                  es:"Comprueba en Descargas si se guardó el archivo.",
                  fr:"Vérifiez que le fichier figure dans vos téléchargements.",
                  de:"Prüfe in den Downloads, ob die Datei gespeichert wurde."
                })[lang]}{" "}
                <a href={file.url} download={file.filename}>
                  {r("manual")}
                </a>
                <VerifyFile key={file.url} expected={file.blob} lang={lang}/>
              </>
            )}
      </div>
    </div>
  );
}

function VerifyFile({expected,lang}:{expected:Blob;lang:Language}) {
  const [choose,yes,no,unreadable]={
    en:["Check a downloaded file on this device","File verified","File does not match","Could not read the file"],
    it:["Controlla un file scaricato su questo dispositivo","File verificato","Il file non corrisponde","File non leggibile"],
    es:["Comprobar un archivo descargado en este dispositivo","Archivo verificado","El archivo no coincide","No se pudo leer el archivo"],
    fr:["Vérifier un fichier téléchargé sur cet appareil","Fichier vérifié","Le fichier ne correspond pas","Fichier illisible"],
    de:["Heruntergeladene Datei auf diesem Gerät prüfen","Datei bestätigt","Datei stimmt nicht überein","Datei nicht lesbar"]
  }[lang];
  const [result,setResult]=useState<"match"|"mismatch"|"error">();
  const version=useRef(0);
  return <div className="verify-file">
    <label>{choose}
      <input type="file" accept=".html,text/html" onChange={async event=>{
        const current=++version.current;
        setResult(undefined);
        const candidate=event.target.files?.[0];
        if (!candidate) return;
        try {
          const match=await matchesDownload(expected,candidate);
          if(current===version.current)setResult(match?"match":"mismatch");
        } catch { if(current===version.current)setResult("error"); }
      }}/>
    </label>
    {result&&<strong data-result={result}>{result==="match"?yes:result==="mismatch"?no:unreadable}</strong>}
  </div>;
}
