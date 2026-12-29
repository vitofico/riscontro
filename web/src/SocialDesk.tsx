import { defaultFilters, filterLabels, filterLeads } from "./socialFilters";
import { translate } from "./i18n";
import "./socialFilters.css";
import { Fragment, useState } from "react";
import { readerCopy } from "./readerCopy";
import { PreviewTitle } from "./Reader";
import { SourceLink } from "./SourceLink";
import { date, originLink, type Article, type Story, type Language } from "./data";
import { signal, signalCopy, normalize } from "./signals";

export function Signal({story,lang,detail=false}:{story:Story;lang:Language;detail?:boolean}) {
  const copy=signalCopy[lang];
  const level=signal(story);
  const badge=<span className={"signal "+level}>{detail && copy.level+" · "}{copy[level]}</span>;
  return detail ? <details className="signal-note">
    <summary>{badge}</summary>
    <p>{copy.help}</p>
  </details> : badge;
}

export function SocialDesk({posts,events,choose,lang,explore,soften,more}:{
  more?:()=>Promise<void>;
  soften?: boolean;
  explore: (post:Article)=>React.ReactNode;
  posts:Article[]; events:Story[]; choose:(id:string)=>void; lang:Language;
}) {
  const copy=signalCopy[lang];
  const labels = filterLabels[lang];
  const r = readerCopy(lang);
  const t = translate(lang);
  const [loading,setLoading]=useState(false);
  const [failed,setFailed]=useState(false);
  const [all, showAll] = useState(false);
  const display = new Intl.DisplayNames(lang, { type: "language" });
  const [filters, setFilters] = useState(defaultFilters);
  const [expanded,expand]=useState("");
  const [lookup,find]=useState("");
  const accounts = [...new Set(posts.map((post) => post.outlet))].sort();
  const languages = [...new Set(posts.map((post) => post.lang))].sort();
  // Keep the selected value visible if a refresh removes the last matching post.
  if (filters.account && !accounts.includes(filters.account)) accounts.push(filters.account);
  if (filters.language && !languages.includes(filters.language)) languages.push(filters.language);
  const results = filterLeads(posts, events, filters);
  function update(changes: Partial<typeof filters>) {
    setFilters({ ...filters, ...changes });
    expand("");
    find("");
  }
  const [windowLabel,groupLabel,hiddenLabel,sharedLabel]={
    en:["Any time","Group by story","Unavailable links","Shared terms"],
    de:["Alle Zeiten","Nach Thema gruppieren","Nicht verfügbare Links","Gemeinsame Begriffe"],
    fr:["Toutes les dates","Grouper par sujet","Liens indisponibles","Termes communs"],
    es:["Cualquier fecha","Agrupar por noticia","Enlaces no disponibles","Términos en común"],
    it:["Tutte le date","Raggruppa per notizia","Collegamenti non disponibili","Termini in comune"]
  }[lang];
  function select(key: "account"|"language"|"related"|"order", options: [string, string][]) {
    return (
      <select aria-label={labels[key]} value={filters[key]}
        onChange={(e) => update({ [key]: e.target.value })}>
        <option value="">{labels[key]}</option>
        {options.map(([value, label]) => (
          <option value={value} key={value}>{label}</option>
        ))}
      </select>
    );
  }
  const term = normalize(lookup);
  const matches = term.length >= 3 ? events.filter(e =>
    [e.title, ...e.sources.map(s => s.title)].some(t => normalize(t).includes(term))
  ) : [];
  function storyLink(s: Story) {
    return <button key={s.id} onClick={() => choose(s.id)}>
      <PreviewTitle story={s} lang={lang} soften={soften} /> →
    </button>;
  }
  return <details className="social-desk">
    <summary>{copy.leads} · {posts.length}{more?"+":""}</summary>
    {more&&<button disabled={loading} onClick={async()=>{
      setLoading(true);
      try{await more();setFailed(false)}catch{setFailed(true)}finally{setLoading(false)}
    }}>{loading?t("loading"):failed?t("retry"):copy.leads+" +"}</button>}
    <small>{copy.notice}</small>
    <input type="search" aria-label={copy.search} placeholder={copy.search} value={filters.query}
      onChange={(e) => update({ query: e.target.value })}/>
    <div className="social-filters">
      {select("account", accounts.map((name) => [name, name]))}
      {select("language", languages.map(code => [code, /^[a-z]{2,3}$/i.test(code) ? display.of(code) ?? code : code]))}
      {select("related", [["linked", labels.linked], ["unlinked", labels.unlinked]])}
      {select("order", [["newest", labels.newest], ["oldest", labels.oldest]])}
      <select aria-label={windowLabel} value={filters.hours} onChange={e=>update({hours:e.target.value})}>
        <option value="">{windowLabel}</option>
        {[1,6,12,24,48].map(n=><option key={n} value={n}>{n} h</option>)}
      </select>
      <label><input type="checkbox" checked={!!filters.scope} onChange={e=>update({scope:e.target.checked?"story":""})}/>{copy.related} · {r("headline")}</label>
      <label><input type="checkbox" checked={!!filters.group} onChange={e=>update({group:e.target.checked?"yes":""})}/>{groupLabel}</label>
    </div>
    <div className="social-count">
      <small role="status">{t("matchesCount")} · {results.length} / {posts.length}</small>
      <button type="button" disabled={!Object.values(filters).some(Boolean)}
        onClick={() => update(defaultFilters)}>{labels.reset}</button>
    </div>
    {!results.length && <p>{copy.empty}</p>}
    <div className="social-list">
      {results.map(({post, links,hidden,others})=>{
        const url=originLink(post.url);
        const credit = post.outlet + " · " + date(post.date,lang);
        return <section key={post.id}>
          <small>{credit}</small>
          <p lang={post.lang}>{post.title}</p>
          {url && <a href={url} aria-label={[copy.post, credit, t("newWindow")].join(" · ")} target="_blank" rel="noopener noreferrer">{copy.post} ↗</a>}
          {others.map(a=><p key={a.id}>{originLink(a.url)?<SourceLink href={originLink(a.url)!} lang={lang} source={a}/>:a.outlet} · <span lang={a.lang}>{a.title}</span></p>)}
          {!!hidden&&<small>{hiddenLabel} · {hidden}</small>}
          <small>{links.length ? copy.related : hidden?"":copy.none}</small>
          {links.map(s=><Fragment key={s.id}>{storyLink(s)}
            {!!post.reasons?.[s.id]?.length&&<small>{sharedLabel} · {post.reasons[s.id].join(" · ")}</small>}
          </Fragment>)}
          {explore(post)}
          <button aria-label={copy.find+" · "+credit} aria-expanded={expanded===post.id} onClick={()=>{
            expand(expanded===post.id?"":post.id);find("");showAll(false);
          }}>{copy.find}</button>
          {expanded===post.id && <>
            <input type="search" autoFocus placeholder={copy.find} aria-label={copy.find}
              aria-describedby="related-count" value={lookup}
              onChange={e => { find(e.target.value); showAll(false); }} />
            <small id="related-count" role="status">
              {term.length < 3 ? r("findHint") : matches.length
                ? t("matchesCount") + " · " + matches.length : copy.none}
            </small>
            {(all ? matches : matches.slice(0, 5)).map(storyLink)}
            {!all && matches.length > 5 &&
              <button onClick={() => showAll(true)}>{r("moreResults")}</button>}
          </>}
        </section>;
      })}
    </div>
  </details>;
}
