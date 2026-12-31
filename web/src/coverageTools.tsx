import { editionCopy } from "./editionCopy";
import { Fragment, useEffect, useId, useMemo, useRef, useState } from "react";
import { BellPlus, Send, Sparkles, X } from "lucide-react";
import {
  date,
  dateTime,
  published,
  leadSource,
  type Story,
  type Claim,
  type Budget,
  type Language,
} from "./data";
import { translate } from "./i18n";
import { Claims, Evidence, PreviewTitle } from "./Reader";
import { type Requester } from "./session";
import { readerCopy } from "./readerCopy";
import { indexReports, evidenceFor } from "./readerEvidence";
import { type WatchRule,type WatchRules,watchLimit, watched, words, matchWatches } from "./watch";
import "./coverageTools.css";

export function WatchSettings({
  lang,
  watch,rules,
  soften,
  change,
  events,
  choose,
  unseen,
  hidden,
  hide,
}: {
  hidden: boolean;
  soften?: boolean;
  hide: (hidden: boolean) => void;
  lang: Language;
  watch: string[];
  rules?:WatchRules;
  change: (list: string[],rules?:WatchRules) => void;
  events: Story[];
  choose: (id: string) => void;
  unseen: (s: Story) => boolean;
}) {
  const t = translate(lang),
    r = readerCopy(lang);
  const [value, setValue] = useState("");
  const [editing, edit] = useState("");
  const [removed, remember] = useState<{ index: number; phrase: string; rule?:WatchRule }>();
  const [notice, announce] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const section = useRef<HTMLElement>(null);
  const undoButton = useRef<HTMLButtonElement>(null);
  const active = watch.includes(editing) ? editing : "";
  const full = watch.length >= watchLimit && !active;
  const candidate = watched([value])[0];
  const duplicate = watch.find(
    (p) => p !== active && words(p) === words(value),
  );
  const length = [...value.trim()].length;
  const invalid = !!value.trim() && (!candidate || !!duplicate);
  const valid = !!candidate && !invalid && !full;
  // A phrase can be paused until a date.
  const today = new Date().toISOString().slice(0,10);
  const matches = useMemo(() => {
    const found = new Map<string, Story[]>();
    if (!hidden) {
      for (const event of events) {
        for (const phrase of matchWatches(watch,event,rules)) {
          if (!found.has(phrase)) found.set(phrase, []);
          found.get(phrase)!.push(event);
        }
      }
    }
    return found;
  }, [hidden,events,watch,rules,today]);
  function draftRules(name:string){
    return active&&rules&&Object.hasOwn(rules,active)?{...rules,[name]:rules[active]}:rules;
  }
  const examples =
    valid && !hidden
      ? events.filter((e) => matchWatches([candidate],e,draftRules(candidate)).length)
      : [];
  function preview(stories: Story[],phrase:string) {
    return (
      <ul>
        {stories.map((s) => (
          <li key={s.id}>
            <button
              type="button"
              className="citation-index"
              onClick={() => choose(s.id)}
            >
              <PreviewTitle story={s} lang={lang} soften={soften} />
            </button>
            <small>{[s.title,s.summary,...s.sources.filter(a=>!a.social).flatMap(a=>[a.title,a.text])].some(field=>[phrase,...(rules?.[phrase]?.aliases??[])].some(term=>(" "+words(field)+" ").includes(" "+words(term)+" ")))?t("sources"):r("topics")}</small>
          </li>
        ))}
      </ul>
    );
  }
  function reset() {
    edit("");
    setValue("");
    requestAnimationFrame(() => input.current?.focus());
  }
  const undo = removed &&
    watch.length < watchLimit &&
    watched([...watch, removed.phrase]).length > watch.length && (
      <button
        ref={undoButton}
        className="prep"
        type="button"
        onClick={() => {
          const next = [...watch];
          next.splice(removed.index, 0, removed.phrase);
          change(next,removed.rule?{...rules,[removed.phrase]:removed.rule}:rules);
          remember(undefined);
          announce(r("added") + " · " + removed.phrase);
          requestAnimationFrame(() =>
            section.current?.querySelectorAll<HTMLElement>(".watch-row summary")[next.indexOf(removed.phrase)]?.focus());
        }}
      >
        {r("undo")} · {removed.phrase}
      </button>
    );
  return (
    <section className="watch-settings" ref={section}>
      <h3>
        <BellPlus size={17} />
        {t("watchTitle")}{" "}
        <small>
          {watch.length}/{watchLimit}
        </small>
      </h3>
      <p>
        {t("watchHint")} {r("watchNote")}
      </p>
      <button
        className="prep"
        aria-pressed={hidden}
        onClick={() => hide(!hidden)}
      >
        {r("conceal")}
      </button>
      {!hidden && (
        <>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (!valid) return;
              const next = active
                ? watch.map((p) => (p === active ? candidate : p))
                : [...watch, candidate];
              change(next,draftRules(candidate));
              announce(
                (active ? r("edit") : r("added")) +
                  " · " +
                  candidate +
                  " · " +
                  next.length +
                  "/" +
                  watchLimit,
              );
              reset();
            }}
          >
            <input
              ref={input}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              disabled={full}
              aria-label={t("watchTitle")}
              placeholder={t("watchExample")}
              autoComplete="off"
              aria-invalid={invalid}
              aria-describedby="phrase-validation"
            />
            <button className="primary" disabled={!valid}>
              {active ? r("edit") : t("follow")}
            </button>
            {active && (
              <button type="button" className="prep" onClick={reset}>
                {t("close")}
              </button>
            )}
          </form>
          <small id="phrase-validation" role="status">
            {full ? (
              t("watchFull")
            ) : (
              <>
                {" "}
                {length}/64{" "}
                {value.trim()&&<b> → {words(value)} </b>}
                {length > 64 && " · " + (length - 64) + " " + r("excess")}{" "}
                {duplicate
                  ? r("duplicate") + " · " + duplicate
                  : invalid
                    ? t("watchValid")
                    : ""}
              </>
            )}
          </small>
          {valid && (
            <div>
              <small>
                {active &&
                  active + " · " + (matches.get(active)?.length ?? 0) + " → "}
                {r("matched")} · {examples.length}
              </small>
              {preview(examples.slice(0, 3),candidate)}
            </div>
          )}
          <small role="status">{notice}</small>
          {watch.map((phrase, index) => {
            const hits = matches.get(phrase) ?? [];
            const last = hits.reduce<Story | undefined>(
              (latest, s) =>
                !latest || published(s) > published(latest) ? s : latest,
              undefined,
            );
            return (
              <Fragment key={phrase}>
              {index === removed?.index && undo}
              <div className="watch-row">
                <details onChange={() => announce("")}>
                  <summary>
                    {phrase} · {r("matched")} {hits.length} · {t("updates")}{" "}
                    {hits.filter(unseen).length}{" "}
                    {last && " · " + date(last.date, lang)}
                  </summary>
                  <WatchOptions lang={lang}
                    rule={rules&&Object.hasOwn(rules,phrase)?rules[phrase]:{}}
                    save={rule=>{
                      change(watch,{...rules,[phrase]:rule});
                      announce(r("optionsSaved") + " · " + phrase);
                    }}/>
                  {preview(hits,phrase)}
                </details>
                <button
                  type="button"
                  className="prep"
                  aria-label={r("edit") + " " + phrase}
                  onClick={() => {
                    edit(phrase);
                    setValue(phrase);
                    requestAnimationFrame(() => input.current?.focus());
                  }}
                >
                  {r("edit")}
                </button>
                <div className="watch-tags">
                  <button
                    type="button"
                    aria-label={t("unfollow") + " " + phrase}
                    onClick={() => {
                      change(watch.filter((s) => s !== phrase));
                      remember({ phrase,index,rule:rules&&Object.hasOwn(rules,phrase)?rules[phrase]:undefined });
                      announce(r("removed") + " · " + phrase);
                      if (active === phrase) {
                        edit("");
                        setValue("");
                      }
                      requestAnimationFrame(() => undoButton.current?.focus());
                    }}
                  >
                    <X size={15} />
                  </button>
                </div>
              </div>
              </Fragment>
            );
          })}
          {removed && removed.index >= watch.length && undo}
        </>
      )}
    </section>
  );
}

type Response = {
  status?: "insufficient_query";
  claims: Claim[];
  events: Story[];
  budget: Budget;
};
type Props = {
  historyDays?:number;
  lang: Language;
  api: Requester;
  feed: Story[];
  scope: string;
  query: string;
  choose: (id: string) => void;
  hidden: boolean;
  soften?: boolean;
  events: Story[];
  token: string;
  busy: boolean;
  allowed: () => boolean;
  run: (action: () => Promise<void>) => void;
  onBudget: (b: Budget) => void;
};

export function AskEdition({
  historyDays,
  lang,
  api,
  feed,
  scope,
  query,
  choose,
  hidden,
  soften,
  events,
  token,
  busy,
  allowed,
  run,
  onBudget,
}: Props) {
  const t = translate(lang);
  const [question, setQuestion] = useState("");
  const r = readerCopy(lang);
  const [selection, select] = useState<Story[]>();
  const [period,choosePeriod]=useState(0);
  const days=historyDays && period<=historyDays?period:0;
  const explicit = !!selection;
  const [pending, setPending] = useState(false);
  const [pinned, pin] = useState("");
  const [trigger, setTrigger] = useState("");
  const [previous, setAnswer] = useState<
    Response & {
      question: string;
      receipt: string;
      at: Date;
      selected?: Story[];
      history?:number;
    }
  >();
  const [expanded, setExpanded] = useState(false);
  const answer = previous?.history || previous?.events.every((match) =>
    events.some(
      (item) => item.id === match.id && item.version === match.version,
    ),
  )
    ? previous
    : undefined;
  const [source, show] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const stories = selection ?? [];
  const heading = useRef<HTMLHeadingElement>(null);
  const stale =
    explicit &&
    stories.some(
      (s) =>
        !feed.some((item) => item.id === s.id && item.version === s.version),
    );
  const size = [...question.trim()].length;
  const reports =
    answer?.events.flatMap((event) =>
      event.sources
        .filter((s) => !s.social)
        .map((source) => ({ source, event })),
    ) ?? [];
  const sources = reports.map((item) => item.source);
  const sourceIndex = indexReports(sources);
  const cited = new Set(
    answer?.claims.flatMap(
      (c) =>
        evidenceFor(c, sources, sourceIndex)?.map(
          (ref) => reports[ref.index].event.id,
        ) ?? [],
    ),
  );
  const active = sourceIndex.get(source) ?? -1;
  const second = sourceIndex.get(pinned) ?? -1;
  const copy=editionCopy(lang);
  const periods=[copy("current_news"),copy("day_one"),copy("day_seven"),copy("day_month")];
  const scopeText = days ? copy("my_readings")+" · "+periods[[0,1,7,30].indexOf(days)] : explicit
    ? scope +
      " · " +
      stories.length +
      "/" +
      feed.length +
      (query ? " · " + query : "")
    : r("automatic");
  const dates = stories.map((s) => s.date).sort();
  function jump(id: string, anchor?: string) {
    if (anchor) setTrigger(anchor);
    show(id);
    requestAnimationFrame(() => panel.current?.focus());
  }
  function report(index: number) {
    const { event, source } = reports[index];
    return (
      <div>
        <button className="citation-index" disabled={!events.some(item=>item.id===event.id&&item.version===event.version)} onClick={() => choose(event.id)}>
          <PreviewTitle story={event} lang={lang} soften={soften} />{" "}
          · {date(event.date, lang)}
        </button>
        <Evidence lang={lang} s={source} index={index} />
      </div>
    );
  }
  if (hidden) return null;
  return (
    <details
      className="edition-question"
      open={expanded}
      onToggle={(event) => setExpanded(event.currentTarget.open)}
    >
      <summary>
        <Sparkles size={16} /> {t("askEdition")}
      </summary>
      <div>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const text = question.trim();
            if (
              busy ||
              !text ||
              size > 1000 ||
              stale ||
              (explicit && !stories.length) ||
              !allowed()
            )
              return;
            const focus = document.activeElement;
            run(async () => {
              setPending(true);
              try {
                const response = await api<Response>("ask", {
                  lang,
                  question: text,
                  token: token || undefined,
                  history_days:days||undefined,
                  ids: explicit ? stories.map((s) => s.id) : undefined,
                });
                onBudget(response.budget);
                setAnswer({
                  ...response,
                  question: text,
                  at: new Date(),
                  receipt: scopeText,
                  selected: selection,
                  history:days,
                });
                show("");
                pin("");
                if (response.status !== "insufficient_query") setQuestion("");
                requestAnimationFrame(() => {
                  if (document.activeElement === document.body || document.activeElement === focus)
                    heading.current?.focus();
                });
              } finally {
                setPending(false);
              }
            });
          }}
        >
          {!!historyDays&&<label>{copy("my_readings")}
            <select disabled={busy} value={days} onChange={e=>{select(undefined);choosePeriod(Number(e.target.value))}}>
              {[0,1,7,30].filter(d=>d<=historyDays).map((d,i)=><option value={d} key={d}>{periods[i]}</option>)}
            </select>
          </label>}
          {!days&&<label>
            <input
              type="checkbox"
              checked={explicit}
              disabled={busy}
              onChange={(e) =>
                select(e.target.checked ? feed.slice(0, 8) : undefined)
              }
            />
            {t("limitScope")} · {scope}
            {explicit && " · " + stories.length + "/" + feed.length}
          </label>}
          {explicit && <small>
            {r("selection")} {r("exclude")} ·{" "}
            {Math.max(0, feed.length - stories.length)}{" "}
            {dates.length > 0 &&
              " · " + date(dates[0], lang) + " – " + date(dates.at(-1)!, lang)}
          </small>}
          {explicit && (
            <>
              {stale && <small role="alert">{t("stale")}</small>}
              <button
                type="button"
                disabled={busy}
                className="prep"
                onClick={() => select(feed.slice(0, 8))}
              >
                {r("reset")}
              </button>
              <button type="button" className="prep" disabled={busy || !stories.length}
                onClick={() => select([])}>
                {r("clearSelection")}
              </button>
              <ol className="edition-selection">
                {feed.map((s) => {
                  const included = stories.some((item) => item.id === s.id);
                  const linked = stories.some(
                    (item) =>
                      item.id !== s.id &&
                      (item.timeline.includes(s.id) ||
                        s.timeline.includes(item.id)),
                  );
                  return (
                    <li key={s.id}>
                      <button
                        type="button"
                        aria-pressed={included}
                        disabled={busy || (!included && stories.length >= 8)}
                        onClick={() =>
                          select(
                            included
                              ? stories.filter((item) => item.id !== s.id)
                              : [...stories, s],
                          )
                        }
                      >
                        <PreviewTitle story={s} lang={lang} soften={soften} />
                        <small>
                          {date(s.date, lang)} · {t(s.country)} ·{" "}
                          {leadSource(s)?.outlet}
                          {linked && " · " + t("history")}
                        </small>
                      </button>
                    </li>
                  );
                })}
              </ol>
            </>
          )}
          <small id="edition-context">
            {scopeText} · {!explicit && t("retrievalNote")} {t("external")}
          </small>
          <div className="edition-entry">
            <input
              required
              autoComplete="off"
              disabled={busy}
              aria-describedby="edition-context edition-length"
              aria-invalid={size > 1000}
              aria-label={t("askEdition")}
              placeholder={t("editionExample")}
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
            />
            <button
              className="primary"
              disabled={
                busy ||
                !question.trim() ||
                size > 1000 ||
                stale ||
                (explicit && !stories.length)
              }
            >
              <Send size={16} />
              {t(busy ? "loading" : "send")}
            </button>
          </div>
          <small id="edition-length" role="status">
            {size >= 800 && (
              <>
                {" "}
                {size}/1000{" "}
                {size > 1000 && " · " + (size - 1000) + " " + r("excess")}
              </>
            )}
          </small>
        </form>
        <div className="visually-hidden" role="status">
          {pending ? t("loading") : answer && (answer.claims.length ? t("answer") : t("unsupported"))}
        </div>
        {previous && !answer && <p role="status">{t("stale")}</p>}
        {answer && (
          <div className="edition-answer">
            <h2 ref={heading} tabIndex={-1}>{answer.question}</h2>
            {pending && <small>{r("hold")}</small>}
            <small>
              {answer.receipt} · {dateTime(answer.at, lang)}
            </small>
            {!!answer.selected?.length && (
              <details>
                <summary>
                  {t("limitScope")} · {answer.selected.length}
                </summary>
                <ol>
                  {answer.selected.map((s) => (
                    <li key={s.id}>
                      <PreviewTitle story={s} lang={lang} soften={soften} />
                    </li>
                  ))}
                </ol>
              </details>
            )}
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() => setQuestion(answer.question)}
            >
              {r("askAgain")}
            </button>
            <small role="status">
              {answer.status === "insufficient_query"
                ? t("addSearchTerms")
                : answer.claims.length
                  ? t("aiNote")
                  : answer.events.length
                    ? r("insufficient")
                    : t("noSearchResults")}
            </small>
            {answer.events.length > 0 && (
              <details className="matched-stories">
                <summary>
                  {t("matchesCount")} · {answer.events.length}
                </summary>
                <ol>
                  {answer.events.map((event) => (
                    <li key={event.id}>
                      {cited.has(event.id) && <b>{r("citedStory")}</b>}
                      <button
                        type="button"
                        disabled={!events.some(item=>item.id===event.id&&item.version===event.version)}
                        onClick={() => choose(event.id)}
                      >
                        <PreviewTitle story={event} lang={lang} soften={soften} />
                        {answer.history ? " · "+date(event.date,lang) : null}
                      </button>
                    </li>
                  ))}
                </ol>
              </details>
            )}
            <Claims
              lang={lang}
              claims={answer.claims}
              sources={sources}
              jump={jump}
              t={t}
            />
            {active >= 0 && (
              <div ref={panel} tabIndex={-1} className="edition-evidence">
                <div className="claim-outline">
                  <button
                    type="button"
                    onClick={() => {
                      show("");
                      pin("");
                      requestAnimationFrame(() =>
                        document.getElementById(trigger)?.focus(),
                      );
                    }}
                  >
                    {t("close")} · {t("returnClaim")}
                  </button>
                  <button
                    type="button"
                    disabled={active === 0}
                    onClick={() => jump(sources[active - 1].id)}
                  >
                    ← {r("previousReport")}
                  </button>
                  <button
                    type="button"
                    disabled={active + 1 === sources.length}
                    onClick={() => jump(sources[active + 1].id)}
                  >
                    {r("nextReport")} →
                  </button>
                  <button
                    type="button"
                    aria-pressed={second >= 0}
                    onClick={() => pin(second >= 0 ? "" : source)}
                  >
                    {r("pin")}
                  </button>
                </div>
                {second >= 0 && second !== active && report(second)}
                {report(active)}
              </div>
            )}
          </div>
        )}
      </div>
    </details>
  );
}

function WatchOptions({lang,rule,save}:{lang:Language;rule:WatchRule;save:(r:WatchRule)=>void}){
  const [value,set]=useState(rule);
  const [text,update]=useState((value.aliases??[]).join("; "));
  const stored=JSON.stringify(rule);
  // Take over a change from another device without losing the focus.
  useEffect(()=>{set(rule);update((rule.aliases??[]).join("; "));},[stored]);
  const help=useId();
  const t=translate(lang);
  const names=text.split(";").map(s=>s.trim()).filter(Boolean);
  const problem=names.length>5?"aliasLimit":names.some(name=>!watched([name]).length)?"aliasLength":
    watched(names).length!==names.length?"aliasRepeated":undefined;
  const l={
    en:["Match accents","Headlines only","Region","Resume on (UTC)","Aliases (up to 5, separated by ;)","Save options"],
    es:["Distinguir acentos","Solo titulares","Región","Reanudar (UTC)","Alias (hasta 5, separados por ;)","Guardar opciones"],
    it:["Distingui accenti","Solo titoli","Area","Riprendi il (UTC)","Alias (fino a 5, separati da ;)","Salva opzioni"],
    fr:["Respecter les accents","Titres uniquement","Région","Reprendre le (UTC)","Alias (5 maximum, séparés par ;)","Enregistrer les options"],
    de:["Akzente beachten","Nur Überschriften","Region","Fortsetzen am (UTC)","Aliase (bis zu 5, getrennt durch ;)","Optionen speichern"]
  }[lang];
  return <form className="watch-options" onSubmit={e=>{e.preventDefault();if(!problem)save({...value,aliases:names});}}>
    {(["accents","titles"] as const).map((field,i)=><label key={field}><input type="checkbox" checked={!!value[field]} onChange={e=>set({...value,[field]:e.target.checked})}/>{l[i]}</label>)}
    <label>{l[2]} <select value={value.country??""} onChange={e=>set({...value,country:e.target.value})}>
      {(["","ES","IT","EU","WORLD"] as const).map(k=><option key={k} value={k}>{t(k||"all")}</option>)}
    </select></label>
    <label>{l[3]} <input type="date" value={value.resume??""} onChange={e=>set({...value,resume:e.target.value})}/></label>
    <label>{l[4]} <input value={text} aria-invalid={!!problem} aria-describedby={help} onChange={e=>update(e.target.value)}/></label>
    <small id={help} role="status">{problem&&readerCopy(lang)(problem)}</small>
    <button className="prep" disabled={!!problem}>{l[5]}</button>
  </form>
}
