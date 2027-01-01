import { ContinueList, FolioStory } from "./Folio";
import { Fragment } from "react";
import { ArrowLeft, ArrowRight, Check, ChevronDown, Plus } from "lucide-react";
import { editionHeadline, dateLabel, headlineTime, type Language, type Story, type EditorialEdition } from "./data";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import { watched, watchLimit, words } from "./watch";
import { focusRegion } from "./navigation";
import { EventNetwork } from "./NetworkView";
import { archiveDay, connectionFor, editionTopic, eventTopic, type MapSelection, type topicIndex, type topicMap } from "./topicMap";
import "./explore.css";

type Model = ReturnType<typeof topicMap>;
export function Explore({index, map, lang, change, watch, update, open, limit, more, edition, events}: {
  edition?:EditorialEdition; events:Story[];
  index: ReturnType<typeof topicIndex>; map: Model; lang: Language;
  change: (next: MapSelection) => void; watch: string[]; update: (next: string[]) => void;
  open: (id: string) => void; limit: number; more: () => void;
}) {
  const t = translate(lang), ux = editionCopy(lang);
  const {labels, options} = index;
  const {topic, from, rows, nodes, total, page, pages, path} = map;
  if (topic===eventTopic && index.roots.length) {
    const root=index.roots[page];
    const select=(edge:string)=>change({topic:eventTopic,edge});
    return <section className="topic-map event-map" aria-labelledby="collection-title">
      <div className="map-header">
        <h1 id="collection-title" tabIndex={-1}>{ux("eventMap")}</h1>
        <div className="map-controls">
          {index.order.length>0 && <button onClick={()=>change({topic:editionTopic})}>{ux("connections")}</button>}
          <button onClick={()=>change({topic:index.start})}>{ux("browseTopics")}</button>
        </div>
      </div>
      <div className="event-switch">
        <label className="map-hub">
          <span aria-hidden="true">{ux("eventOne")} · {page+1} / {pages}</span>
          <ChevronDown size={18} aria-hidden="true"/>
          <select id="map-event" aria-label={ux("eventMap")} value={root.key} onChange={e=>select(e.target.value)}>
            {index.roots.map(({lead,key})=><option key={key} value={key}>{editionHeadline(lead)}</option>)}
          </select>
        </label>
        {pages>1 && <div className="map-pager">
          <button aria-label={ux("prevEvent")} onClick={()=>select(index.roots[(page+pages-1)%pages].key)}><ArrowLeft aria-hidden="true"/></button>
          <button aria-label={ux("nextEvent")} onClick={()=>select(index.roots[(page+1)%pages].key)}><ArrowRight aria-hidden="true"/></button>
        </div>}
      </div>
      <EventNetwork key={root.key} root={root} roots={index.roots} links={index.network.get(root.key)!} trail={map.trail} picked={map.inspect} lang={lang} change={change} open={open}/>
    </section>;
  }
  const daily = topic === editionTopic;
  const connection = path && connectionFor(index,path);
  const groups = new Map<string,{story:Story; i:number}[]>();
  rows.slice(0,limit).forEach((story,i)=>{
    const day = daily ? story.date : archiveDay(story);
    if (!groups.has(day)) groups.set(day,[]);
    groups.get(day)!.push({story,i});
  });
  const connected = index.paths.length > 0;
  const editionLabel = ux(connected ? "connections" : "inEdition");
  const name = daily ? editionLabel : labels.get(topic) ?? t("mapAll");
  const existing = watch.find(item => words(item) === words(name));
  const full = !existing && watch.length >= watchLimit;
  const hint = !topic ? "mapStart" : nodes.length ? "mapHint" : "mapNone";
  function pick(key: string, previous?: string) {
    change({topic:key, from:previous});
    const emptyEdition = key===editionTopic && !connected && !index.comparisons.size;
    focusRegion(emptyEdition ? "collection-title" : "map-topic");
  }
  function branches(items: Model["nodes"], lower = false) {
    if (!items.length) return null;
    return <div className={"map-branch" + (lower ? " lower" : "")}>
      {items.map(item => <button key={item.key} type="button" className="map-node"
        data-linked={item.key===from}
        onClick={() => pick(item.key, item.key === from ? undefined : topic)}>
        {item.key === from && <><ArrowLeft size={17} aria-hidden="true"/><span className="visually-hidden">{t("mapBack")} </span></>}
        <span>{item.label}</span>
        {item.key !== from && <span className="map-count"><span className="visually-hidden">{t(topic ? "mapBoth" : "mapStories")} </span>{item.count}</span>}
      </button>)}
      <svg viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true">
        {items.map((item, i) => <path key={item.key} data-linked={item.key === from}
          d={items.length === 1 ? "M50 0V32" : i ? "M76 0C76 21 50 9 50 32" : "M24 0C24 21 50 9 50 32"}/>)}
      </svg>
    </div>;
  }
  function step(delta: number) {
    const next = index.paths[(page + delta + pages) % pages];
    change({topic, edge:next.key});
  }
  const picker=(
    <label className="map-hub">
      <span aria-hidden="true">{name}</span><ChevronDown size={18} aria-hidden="true"/>
      <select id="map-topic" aria-label={ux("topic")} value={topic}
        onChange={e=>pick(e.target.value)}>
        {index.order.length>0 && <option value={editionTopic}>{editionLabel}</option>}
        <option value="">{t("mapAll")}</option>
        {options.map(key=><option key={key} value={key}>{labels.get(key)}</option>)}
      </select>
    </label>
  );
  return <section className="topic-map" data-single={daily && pages===1} data-daily={daily} data-connected={daily && connected} aria-labelledby="collection-title">
    <div className="map-header">
      <h1 id="collection-title" tabIndex={-1}>{t(daily ? "explore" : "mapTitle")}</h1>
      {index.roots.length>0 && <button className="map-load" onClick={()=>change({topic:eventTopic})}>{ux("eventMap")}</button>}
      {daily && index.editionDay && <time className="map-day" dateTime={index.editionDay}>{dateLabel(index.editionDay,lang)}</time>}
    </div>
    <div className="map-columns">
      {!daily && <div className="map-side">
        {!from && <p id="map-hint">{t(hint)}</p>}
        <div className="map-field" role="group" aria-label={t("mapTitle")} aria-describedby={from ? undefined : "map-hint"}>
          {branches(nodes.slice(0,2))}
          {picker}
          {branches(nodes.slice(2),true)}
        </div>
        <div className="map-controls">
          {topic && watched([name]).length>0 && <button type="button" disabled={full}
            onClick={()=>update(existing ? watch.filter(item=>item!==existing) : watched([...watch,name]))}>
            {existing ? <Check size={17} aria-hidden="true"/> : <Plus size={17} aria-hidden="true"/>}
            {t(existing ? "mapUnwatch" : "mapWatch")}
          </button>}
          {pages>1 && <button type="button" onClick={()=>change({topic,from,page:(page+1)%pages})}>
            {t("mapMore")} · {page+1}/{pages} <ArrowRight size={16} aria-hidden="true"/>
          </button>}
        </div>
        {topic && (existing || full) && <small role="status">{full ? t("watchFull") : t("mapWatching")+" · "+existing}</small>}
      </div>}
      <section className="map-results" aria-labelledby="map-results-title">
        <div className="map-caption">
          <h2 id="map-results-title" aria-live="polite" aria-atomic="true">
            {!daily && <small>{t(from ? "mapBoth" : "mapStories")} · {rows.length}</small>}
            {daily ? path?.topic ?? (rows.length ? ux("compareHeadlines") : ux("connections")) : from ? labels.get(from)+" + "+name : name}
            {path && pages>1 && <span className="visually-hidden"> {page+1} / {pages}</span>}
          </h2>
          {daily && rows.length>0 && picker}
          {from && total > rows.length && <button type="button" onClick={()=>pick(topic)}>{t("mapShow")} · {total}</button>}
        </div>
        {daily && pages>1 && <div className="map-pager">
          <button type="button" aria-label={ux("previousConnection")} onClick={()=>step(-1)}>
            <ArrowLeft size={19} aria-hidden="true"/>
          </button>
          <span>{page+1} / {pages}</span>
          <button type="button" aria-label={ux("nextConnection")} onClick={()=>step(1)}>
            <ArrowRight size={19} aria-hidden="true"/>
          </button>
        </div>}
        {daily && !path && <p className="map-unlinked">{ux("noConnections")}</p>}
        {daily && !rows.length && <button className="map-load" onClick={()=>pick("")}>{ux("browseTopics")} <ArrowRight size={17} aria-hidden="true"/></button>}
        {connection && path ? <EventNetwork key={path.key} root={connection.root} roots={index.roots}
          links={index.network.get(connection.root.key)!} lang={lang} picked={map.inspect ?? connection.edge.key}
          change={next=>change(next.edge===connection.root.key
            ? {topic:editionTopic,edge:path.key,inspect:next.inspect ?? ""} : next)} open={open}/>
          : [...groups].map(([date,items])=><div key={date} className="map-group">
          {!daily && date && <time className="map-day" dateTime={date}>{dateLabel(date,lang)}</time>}
          {edition && !daily ? <ol className="folio-stories" role="list">
            {items.map(({story,i})=>{
              const root=index.roots.find(r=>r.members.includes(story));
              return <FolioStory key={story.id} edition={edition} story={story} index={i} lang={lang}
                events={events} hidden={false} read={false} secondary open={()=>open(story.id)}
                showEvent={root && index.network.get(root.key)?.length ? ()=>{change({topic:eventTopic,edge:root.key});focusRegion("network-center")} : undefined}/>;
            })}
          </ol> : items.map(({story,i})=>{
          const pair = daily && !path ? index.comparisons.get(story.id) : undefined;
          return <Fragment key={story.id}>
          {i===1 && path?.explanation && <p className="map-explanation">{path.explanation}</p>}
          {i===2 && path?.continuation && <p className="map-explanation">{path.continuation.explanation}</p>}
          <button type="button"
          className="map-story" data-story={story.id} data-end={i===rows.length-1}
          id={"map-story-"+i} onClick={()=>open(story.id)}>
          {pair ? <span className="map-coverage">
            {pair.map(source=><span key={source.id}>
              <small>{source.outlet}</small>
              <strong lang={source.lang}>{source.title}</strong>
            </span>)}
          </span> : <span>
            <small>{daily ? <><b>{index.positions.has(story.id) ? ux("mapLead")+" "+index.positions.get(story.id) : ux("mapExtra")}</b>
              {[story.sources[0]?.outlet,headlineTime(story,lang)].filter(Boolean).join(" · ")}</>
              : [story.sources[0]?.outlet,headlineTime(story,lang,date)].filter(Boolean).join(" · ")}</small>
            <strong lang={story.display_lang || story.sources[0]?.lang}>{editionHeadline(story)}</strong>
          </span>}<ArrowRight size={18} aria-hidden="true"/>
          </button>
        </Fragment>})}
        </div>)}
        {limit<rows.length && <ContinueList count={limit} lang={lang} more={more}/>}
      </section>
    </div>
  </section>;
}
