import { useState, type ReactNode } from "react";
import {dateLabel,originLink,type Article,type Language} from "./data";
import { SourceLink } from "./SourceLink";
import { reportCopy } from "./reportCopy";
import { indexReports } from "./readerEvidence";
import { normalize } from "./signals";
import "./reports.css";

export const initialReports = { query: "", language: "", only: false, newest: false, oldest:false, revised:false, excerpts:false, cited:false, families:false };

export function reportTime(source: Article) {
  const published = Date.parse(source.published_at ?? "");
  if (Number.isFinite(published)) return published;
  const day = Date.parse(source.date + "T00:00:00Z");
  return Number.isFinite(day) ? day : -Infinity;
}

// Keep original indexes even for timeline citations and sorted reports.
export function reportRows(refs: Article[], count: number, citation: string, filter: typeof initialReports, used:string[] = [], reporting:Article[] = []) {
  // Timeline citations retain their original indexes, including when a
  // cited report is also available through this event's coverage.
  const all = [...refs, ...reporting];
  const index = indexReports(all);
  const ids = new Set([...refs.slice(0,count), ...reporting].map(s=>s.id));
  const reports = Array.from(ids, id => all[index.get(id)!]);
  const originals = reports.filter(s => !s.social);
  const terms = normalize(filter.query).split(" ");
  const matches = originals.filter(s =>
    (!filter.language || s.lang === filter.language) &&
    (!filter.only || s.text.trim()) &&
    (!filter.cited || used.includes(s.id)) &&
    terms.every(term => normalize([s.outlet,s.title,s.byline,filter.excerpts&&!s.local_only?s.text:""].join(" ")).includes(term))
  );
  if (filter.newest) matches.sort((a, b) => reportTime(b) - reportTime(a));
  if(filter.oldest)matches.sort((a,b)=>(Number.isFinite(reportTime(a))?reportTime(a):Infinity)-(Number.isFinite(reportTime(b))?reportTime(b):Infinity));
  if(filter.revised)matches.sort((a,b)=>(Date.parse(b.updated_at??"")||reportTime(b))-(Date.parse(a.updated_at??"")||reportTime(a)));
  const rows = [...matches, ...reports.filter(s => s.social)];
  const pinned = citation && !rows.some(s => s.id === citation)
    ? refs.find(s => s.id === citation) : undefined;
  return { index, originals, matches, rows, pinned };
}

export function ReportList({ refs, count, citation, lang, children,used=[], reporting=[] }: {
  reporting?:Article[];
  used?:string[];
  refs: Article[];
  count: number;
  citation: string;
  lang: Language;
  children: (source: Article, index: number) => ReactNode;
}) {
  const [filter, set] = useState(initialReports);
  const [pair,pick]=useState(["",""]);
  const compare={en:"Compare originals",es:"Comparar originales",it:"Confronta originali",fr:"Comparer les originaux",de:"Originale vergleichen"}[lang];
  const { index, originals, matches, rows, pinned } = reportRows(refs, count, citation, filter,used,reporting);
  const languages = [...new Set(originals.map(s => s.lang).filter(Boolean))].sort();
  if (filter.language && !languages.includes(filter.language)) languages.push(filter.language);
  const active = Object.values(filter).some(Boolean);
  const names={
    en:["Search excerpts","Cited only","Oldest first","Last revised","Group by origin"],
    it:["Cerca negli estratti","Solo citati","Prima i meno recenti","Ultima modifica","Raggruppa per origine"],
    es:["Buscar en extractos","Solo citados","Más antiguos primero","Última revisión","Agrupar por origen"],
    de:["Auszüge durchsuchen","Nur zitierte","Älteste zuerst","Zuletzt geändert","Nach Ursprung gruppieren"],
    fr:["Rechercher dans les extraits","Cités seulement","Les plus anciens","Dernière révision","Grouper par origine"]
  }[lang];
  const groups=new Map<string,Article[]>();
  if(filter.families)for(const report of matches){
    const name=report.origin && report.origin!=="unknown"?report.origin:report.outlet;
    groups.set(name,[...(groups.get(name)??[]),report]);
  }
  const t = reportCopy(lang);
  return <>
    {originals.length > 0 && <div className="report-tools">
      <details>
        <summary>{t("filters")} · <span role="status">{matches.length} / {originals.length}</span></summary>
        <div>
          <label>{t("query")}
            <input type="search" value={filter.query} onChange={e => set({ ...filter, query: e.target.value })}/>
          </label>
          {(languages.length > 1 || filter.language) && <select aria-label={t("all")} value={filter.language}
            onChange={e => set({ ...filter, language: e.target.value })}>
            <option value="">{t("all")}</option>
            {languages.map(lang => <option key={lang} value={lang}>{lang.toUpperCase()}</option>)}
          </select>}
          <label><input type="checkbox" checked={filter.only}
            onChange={e => set({ ...filter, only: e.target.checked })}/>{t("only")}</label>
          <label><input type="checkbox" checked={filter.newest}
            onChange={e => set({ ...filter, newest: e.target.checked,oldest:false,revised:false })}/>{t("newest")}</label>
          {(["excerpts","cited","oldest","revised","families"] as const).map((field,i)=>
            <label key={field}><input type="checkbox" checked={filter[field]}
              disabled={field==="cited" && !used.length && !filter.cited}
              onChange={e=>set({...filter,...(field==="oldest"||field==="revised"?{newest:false,oldest:false,revised:false}:{}),[field]:e.target.checked})}/>{names[i]}</label>)}

        </div>
      </details>
      {!matches.length && <span role="status">{t("empty")}</span>}
      {active && <button className="prep" type="button" onClick={() => set(initialReports)}>{t("reset")}</button>}
    </div>}
    {originals.length>1&&<details className="compare-originals">
      <summary>{compare}</summary>
      <div>{pair.map((id,i)=>{
        const source=originals.find(a=>a.id===id);
        const url=source&&originLink(source.url);
        return <section key={i}>
          <select aria-label={compare+" "+(i+1)} value={source?id:""} onChange={e=>pick(pair.map((v,j)=>j===i?e.target.value:v))}>
            <option value="">—</option>
            {originals.map(a=><option key={a.id} disabled={a.id===pair[1-i]} value={a.id}>{a.outlet} · {a.title}</option>)}
          </select>
          {source&&<div lang={source.lang}>
            <small lang={lang}>{[source.lang.toUpperCase(),dateLabel(source.date,lang)].filter(Boolean).join(" · ")}</small>
            <strong>{source.title}</strong>
            <p>{source.text}</p>
            {pair.every(Boolean)&&<DistinctFigures source={source} other={originals.find(a=>a.id===pair[1-i])} lang={lang}/>}
            {url&&<SourceLink href={url} lang={lang} source={source}/>}
          </div>}
        </section>;
      })}</div>
    </details>}
    {pinned && <>
      <small>{t("pinned")} · {[
        filter.language&&filter.language!==pinned.lang?t("all")+" × "+filter.language:"",
        filter.only&&!pinned.text.trim()?t("only"):"",
        filter.cited&&!used.includes(pinned.id)?names[1]:"",
        filter.query&&!reportRows([pinned],1,"",{...initialReports,query:filter.query,excerpts:filter.excerpts}).matches.length?t("query")+" × "+filter.query:""
      ].filter(Boolean).join(" · ")}</small>
      {children(pinned, index.get(pinned.id)!)}
    </>}
    {filter.families?[...groups].map(([name,reports])=><details key={name} open={reports.some(s=>s.id===citation)}>
      <summary>{name} · {reports.length}</summary>{reports.map(s=>children(s,index.get(s.id)!))}
    </details>):matches.map(s=>children(s,index.get(s.id)!))}
    {rows.length>matches.length && <section>
      <h3>{({en:"Social leads",it:"Segnalazioni social",es:"Pistas de redes sociales",fr:"Pistes des réseaux sociaux",de:"Soziale Medien"})[lang]} · {rows.length-matches.length}</h3>
      {rows.slice(matches.length).map(s=>children(s,index.get(s.id)!))}
    </section>}
  </>;
}

export function uniqueFigures(source:Article,other:Article){
  const details=(s:Article)=>[s.title,s.text].flatMap(t=>t.match(/(?<![\p{L}\d])\d+(?:[.,]\d+)?(?:\s?(?:%|€|USD|EUR|km|kg))?(?![\p{L}\d])/gu)??[]);
  const key=(s:string)=>s.replace(/\s/g,"").replace(",",".");
  const shared=new Set(details(other).map(key));
  return [...new Set(details(source).filter(s=>!shared.has(key(s))))];
}
function DistinctFigures({source,other,lang}:{source:Article;other?:Article;lang:Language}){
  if(!other)return null;
  const figures=uniqueFigures(source,other);
  return figures.length?<small>{{en:"Figures only in this excerpt or title",es:"Cifras solo en este extracto o titular",it:"Cifre solo in questo estratto o titolo",fr:"Chiffres propres à cet extrait ou titre",de:"Zahlen nur in diesem Auszug oder Titel"}[lang]} · {figures.map(s=><mark key={s}>{s} </mark>)}</small>:null;
}
