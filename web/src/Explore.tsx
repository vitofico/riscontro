import { ArrowLeft, ArrowRight, Check, ChevronDown, Plus } from "lucide-react";
import { editionHeadline, dateLabel, headlineTime, storyDate, type Language } from "./data";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import { watched, watchLimit, words } from "./watch";
import { focusRegion } from "./navigation";
import { editionTopic, type MapSelection, type topicIndex, type topicMap } from "./topicMap";
import "./explore.css";

type Model = ReturnType<typeof topicMap>;
export function Explore({index, map, lang, change, watch, update, open, limit, more}: {
  index: ReturnType<typeof topicIndex>; map: Model; lang: Language;
  change: (next: MapSelection) => void; watch: string[]; update: (next: string[]) => void;
  open: (id: string) => void; limit: number; more: () => void;
}) {
  const t = translate(lang), ux = editionCopy(lang);
  const {labels, day, days, options} = index;
  const {topic, from, rows, nodes, total, page, pages} = map;
  const daily = topic === editionTopic;
  const connected = index.paths.size > 0;
  const editionLabel = ux(connected ? "connections" : "inEdition");
  const name = daily ? editionLabel : labels.get(topic) ?? t("mapAll");
  const existing = watch.find(item => words(item) === words(name));
  const full = !existing && watch.length >= watchLimit;
  const hint = !topic ? "mapStart" : nodes.length ? "mapHint" : "mapNone";
  function pick(key: string, previous?: string) {
    change({topic:key, day, from:previous});
    focusRegion("map-topic");
  }
  function branches(items: Model["nodes"], lower = false) {
    if (!items.length) return null;
    return <div className={"map-branch" + (lower ? " lower" : "")}>
      {items.map(item => <button key={item.key} type="button" className="map-node"
        data-linked={item.key===from}
        aria-pressed={daily ? item.key===from : undefined}
        onClick={() => daily ? change({topic,from:item.key,day,page}) : pick(item.key, item.key === from ? undefined : topic)}>
        {!daily && item.key === from && <><ArrowLeft size={17} aria-hidden="true"/><span className="visually-hidden">{t("mapBack")} </span></>}
        <span>{item.label}</span>
        {!daily && item.key !== from && <span className="map-count"><span className="visually-hidden">{t(topic ? "mapBoth" : "mapStories")} </span>{item.count}</span>}
      </button>)}
      <svg viewBox="0 0 100 32" preserveAspectRatio="none" aria-hidden="true">
        {items.map((item, i) => <path key={item.key} data-linked={item.key === from}
          d={items.length === 1 ? "M50 0V32" : i ? "M76 0C76 21 50 9 50 32" : "M24 0C24 21 50 9 50 32"}/>)}
      </svg>
    </div>;
  }
  // A single topic is already selected. Skip the redundant button.
  const single=daily && index.groups.size===1;
  const picker=(
    <label className="map-hub">
      <span aria-hidden="true">{name}</span><ChevronDown size={18} aria-hidden="true"/>
      <select id="map-topic" aria-label={ux("topic")} value={topic}
        onChange={e=>pick(e.target.value)}>
        {index.groups.size>0 && <option value={editionTopic}>{editionLabel}</option>}
        <option value="">{t("mapAll")}</option>
        {options.map(key=><option key={key} value={key}>{labels.get(key)}</option>)}
      </select>
    </label>
  );
  return <section className="topic-map" data-single={single} data-daily={daily} data-connected={daily && connected} aria-labelledby="collection-title">
    <div className="map-header">
      <h1 id="collection-title" tabIndex={-1}>{t("mapTitle")}</h1>
      {days.length>1 && <select aria-label={t("mapDates")} value={daily && index.editionDay ? index.editionDay : day}
        onChange={e=>change(daily ? {topic:"",day:e.target.value} : {topic,from,day:e.target.value})}>
        <option value="">{t("mapDates")}</option>
        {days.map(value=><option key={value} value={value}>{dateLabel(value,lang)}</option>)}
      </select>}
    </div>
    <div className="map-columns">
      {!single && <div className="map-side">
        {!from && <p id="map-hint">{t(hint)}</p>}
        <div className="map-field" role="group" aria-label={t("mapTitle")} aria-describedby={from ? undefined : "map-hint"}>
          {branches(nodes.slice(0,2))}
          {picker}
          {branches(nodes.slice(2),true)}
        </div>
        <div className="map-controls">
          {!daily && topic && watched([name]).length>0 && <button type="button" disabled={full}
            onClick={()=>update(existing ? watch.filter(item=>item!==existing) : watched([...watch,name]))}>
            {existing ? <Check size={17} aria-hidden="true"/> : <Plus size={17} aria-hidden="true"/>}
            {t(existing ? "mapUnwatch" : "mapWatch")}
          </button>}
          {pages>1 && <button type="button" onClick={()=>change({topic,from,day,page:(page+1)%pages})}>
            {t("mapMore")} · {page+1}/{pages} <ArrowRight size={16} aria-hidden="true"/>
          </button>}
        </div>
        {!daily && topic && (existing || full) && <small role="status">{full ? t("watchFull") : t("mapWatching")+" · "+existing}</small>}
      </div>}
      <section className="map-results" aria-labelledby="map-results-title">
        <div className="map-caption">
          <h2 id="map-results-title" aria-live="polite">
            <small>{t(from && !daily ? "mapBoth" : "mapStories")} · {rows.length}</small>
            {daily ? from : from ? labels.get(from)+" + "+name : name}
          </h2>
          {single && picker}
          {from && total > rows.length && <button type="button" onClick={()=>pick(topic)}>{t("mapShow")} · {total}</button>}
        </div>
        {rows.slice(0,limit).map((story,i)=><button type="button" key={story.id}
          className="map-story" data-story={story.id} data-end={i===rows.length-1}
          id={"map-story-"+i} onClick={()=>open(story.id)}>
          <span>
            <small>{daily ? <><b>{index.positions.has(story.id) ? ux("mapLead")+" "+index.positions.get(story.id) : ux("mapExtra")}</b>
              {[story.sources[0]?.outlet,headlineTime(story,lang)].filter(Boolean).join(" · ")}</>
              : [story.sources[0]?.outlet,storyDate(story,lang)].filter(Boolean).join(" · ")}</small>
            <strong lang={story.display_lang || story.sources[0]?.lang}>{editionHeadline(story)}</strong>
          </span><ArrowRight size={18} aria-hidden="true"/>
        </button>)}
        {limit<rows.length && <button className="map-load" onClick={()=>{more();focusRegion("map-story-"+limit)}}>{ux("more")}</button>}
      </section>
    </div>
  </section>;
}
