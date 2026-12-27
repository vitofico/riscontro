import { useState, type ReactNode } from "react";
import type { Article, Language } from "./data";
import { reportCopy } from "./reportCopy";
import { indexReports } from "./readerEvidence";
import { normalize } from "./signals";
import "./reports.css";

export const initialReports = { query: "", language: "", only: false, newest: false };

export function reportTime(source: Article) {
  const published = Date.parse(source.published_at ?? "");
  if (Number.isFinite(published)) return published;
  const day = Date.parse(source.date + "T00:00:00Z");
  return Number.isFinite(day) ? day : -Infinity;
}

// Keep original indexes even for timeline citations and sorted reports.
export function reportRows(refs: Article[], count: number, citation: string, filter: typeof initialReports) {
  const index = indexReports(refs);
  const reports = refs.slice(0, count).filter((s, i) => index.get(s.id) === i);
  const originals = reports.filter(s => !s.social);
  const terms = normalize(filter.query).split(" ");
  const matches = originals.filter(s =>
    (!filter.language || s.lang === filter.language) &&
    (!filter.only || s.text.trim()) &&
    terms.every(term => normalize(s.outlet + " " + s.title).includes(term))
  );
  if (filter.newest) matches.sort((a, b) => reportTime(b) - reportTime(a));
  const rows = [...matches, ...reports.filter(s => s.social)];
  const pinned = citation && !rows.some(s => s.id === citation)
    ? refs.find(s => s.id === citation) : undefined;
  return { index, originals, matches, rows, pinned };
}

export function ReportList({ refs, count, citation, lang, children }: {
  refs: Article[];
  count: number;
  citation: string;
  lang: Language;
  children: (source: Article, index: number) => ReactNode;
}) {
  const [filter, set] = useState(initialReports);
  const { index, originals, matches, rows, pinned } = reportRows(refs, count, citation, filter);
  const languages = [...new Set(originals.map(s => s.lang).filter(Boolean))].sort();
  if (filter.language && !languages.includes(filter.language)) languages.push(filter.language);
  const active = filter.query || filter.only || filter.language || filter.newest;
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
            onChange={e => set({ ...filter, newest: e.target.checked })}/>{t("newest")}</label>
        </div>
      </details>
      {!matches.length && <span role="status">{t("empty")}</span>}
      {active && <button className="prep" type="button" onClick={() => set(initialReports)}>{t("reset")}</button>}
    </div>}
    {pinned && <>
      <small>{t("pinned")}</small>
      {children(pinned, index.get(pinned.id)!)}
    </>}
    {matches.map(s => children(s, index.get(s.id)!))}
    {rows.length>matches.length && <section>
      <h3>{({en:"Social leads",it:"Segnalazioni social",es:"Pistas de redes sociales",fr:"Pistes des réseaux sociaux",de:"Soziale Medien"})[lang]} · {rows.length-matches.length}</h3>
      {rows.slice(matches.length).map(s=>children(s,index.get(s.id)!))}
    </section>}
  </>;
}
