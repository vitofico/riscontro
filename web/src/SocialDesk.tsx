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
  const [query,edit]=useState("");
  const [expanded,expand]=useState("");
  const [lookup,find]=useState("");
  const terms=normalize(query).split(" ");
  const results=posts.filter(p=>terms.every(t=>normalize(p.outlet+" "+p.title).includes(t)));
  const byId=new Map(events.map(e=>[e.id,e]));
  const matches=normalize(lookup).length >= 3 ? events.filter(e=>
    [e.title,...e.sources.map(s=>s.title)].some(t=>normalize(t).includes(normalize(lookup)))
  ).slice(0,5) : [];
  return <details className="social-desk">
    <summary>{copy.leads} · {posts.length}</summary>
    <small>{copy.notice}</small>
    <input type="search" aria-label={copy.search} placeholder={copy.search} value={query}
      onChange={e=>{edit(e.target.value);expand("");}}/>
    {!results.length && <p>{copy.empty}</p>}
    <div className="social-list">
      {results.map(post=>{
        const url=originLink(post.url);
        const links=(post.related??[]).flatMap(id=>byId.get(id)??[]);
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
