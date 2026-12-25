import { defaultFilters, filterLabels, filterLeads } from "./socialFilters";
import { translate } from "./i18n";
import "./socialFilters.css";
import { useState } from "react";
import { date, originLink, type Article, type Story, type Language } from "./data";
import { signal, signalCopy, normalize } from "./signals";

export function Signal({story,lang,detail=false}:{story:Story;lang:Language;detail?:boolean}) {
  const copy=signalCopy[lang];
  const level=signal(story);
  const badge=<span className={"signal "+level}>{copy.level} · {copy[level]}</span>;
  return detail ? <details className="signal-note">
    <summary>{badge}</summary>
    <p>{copy.help}</p>
  </details> : badge;
}

export function SocialDesk({posts,events,choose,lang,explore}:{
  explore: (post:Article)=>React.ReactNode;
  posts:Article[]; events:Story[]; choose:(id:string)=>void; lang:Language;
}) {
  const copy=signalCopy[lang];
  const labels = filterLabels[lang];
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
  function select(key: Exclude<keyof typeof filters, "query">, options: [string, string][]) {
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
  const matches=normalize(lookup).length >= 3 ? events.filter(e=>
    [e.title,...e.sources.map(s=>s.title)].some(t=>normalize(t).includes(normalize(lookup)))
  ).slice(0,5) : [];
  return <details className="social-desk">
    <summary>{copy.leads} · {posts.length}</summary>
    <small>{copy.notice}</small>
    <input type="search" aria-label={copy.search} placeholder={copy.search} value={filters.query}
      onChange={(e) => update({ query: e.target.value })}/>
    <div className="social-filters">
      {select("account", accounts.map((name) => [name, name]))}
      {select("language", languages.map((code) => [code, code.toUpperCase()]))}
      {select("related", [["linked", labels.linked], ["unlinked", labels.unlinked]])}
      {select("order", [["newest", labels.newest], ["oldest", labels.oldest]])}
    </div>
    <div className="social-count">
      <small role="status">{translate(lang)("matchesCount")} · {results.length} / {posts.length}</small>
      <button type="button" disabled={!Object.values(filters).some(Boolean)}
        onClick={() => update(defaultFilters)}>{labels.reset}</button>
    </div>
    {!results.length && <p>{copy.empty}</p>}
    <div className="social-list">
      {results.map(({post, links})=>{
        const url=originLink(post.url);
        return <section key={post.id}>
          <small>{post.outlet} · {date(post.date,lang)}</small>
          <p lang={post.lang}>{post.title}</p>
          {url && <a href={url} target="_blank" rel="noopener noreferrer">{copy.post} ↗</a>}
          <small>{links.length ? copy.related : copy.none}</small>
          {links.map(s=><button key={s.id} onClick={()=>choose(s.id)}>{s.title} →</button>)}
          {explore(post)}
          <button aria-expanded={expanded===post.id} onClick={()=>{
            expand(expanded===post.id?"":post.id);find("");
          }}>{copy.find}</button>
          {expanded===post.id && <>
            <input type="search" placeholder={copy.find} aria-label={copy.find} value={lookup} onChange={e=>find(e.target.value)}/>
            {normalize(lookup).length>=3 && !matches.length && <small>{copy.none}</small>}
            {matches.map(s=><button key={s.id} onClick={()=>choose(s.id)}>{s.title} →</button>)}
          </>}
        </section>;
      })}
    </div>
  </details>;
}
