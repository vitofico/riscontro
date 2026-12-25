import {Studio,angles,library} from "./Studio";
import {studio} from "./studioCopy";
import { learnedChoice, rememberChoice, readingCopy, styles, durations, historyFor, type ReadingTurn } from "./reading";
import { reportCopy } from "./reportCopy";
import { reportTime } from "./ReportList";
import { readerCopy } from "./readerCopy";
import { indexReports, evidenceFor, paragraphs } from "./readerEvidence";
import "./reader.css";
import type { Requester } from "./session";
import { useId, useRef, useState } from "react";
import {
  ArrowUpRight,
  BookOpen,
  Newspaper,
  CircleHelp,
  Layers,
  PenLine,
  Scale,
  Sparkles,
  Send,
} from "lucide-react";
import {
  date,
  leadSource,
  sensitive,
  originLink,
  originCount,
  type Language,
  type Article,
  type Claim,
  type Budget,
  type Story,
} from "./data";
import { translate, type Label } from "./i18n";

const icons = {
  agreement: Newspaper,
  emphasis: Layers,
  disputed: Scale,
  uncertain: CircleHelp,
  correction: PenLine,
  overview: BookOpen,
  answer: Sparkles,
};
type T = (id: Label) => string;
export function PreviewTitle({ story, lang, soften }: {
  story: Story;
  lang: Language;
  soften?: boolean;
}) {
  if (soften && sensitive(story)) return <span lang={lang}>{translate(lang)("clipWatch")}</span>;
  return <span lang={story.display_lang || leadSource(story)?.lang}>{story.title}</span>;
}

export function Evidence({
  s,
  lang,
  index,
  compact,
  active,
  onVisit,
  opened,
  selected,
  cited,
  returnTo,
}: {
  s: Article;
  lang: Language;
  index: number;
  compact?: boolean;
  active?: boolean;
  onVisit?: () => void;
  opened?: boolean;
  selected?: Claim;
  cited?: { claim: Claim; index: number }[];
  returnTo?: (id: string) => void;
}) {
  const t = translate(lang),
    url = originLink(s.url);
  const titleId = useId();
  const r = readerCopy(lang),
    blocks = paragraphs(s.text);
  if (compact) {
    const time = reportTime(s);
    const credit = [
      s.outlet, s.lang.toUpperCase(),
      Number.isFinite(time) && date(new Date(time).toISOString(), lang),
      s.primary && t("institution"),
      s.local_only && reportCopy(lang)("excluded"),
    ].filter(Boolean).join(" · ");
    return (
      <div className="compact-report">
        <small className="report-credit"><b className="report-number">{index + 1}</b> {credit}</small>
        <strong lang={s.lang}>{s.title}</strong>
        {s.byline && <small>{s.byline}</small>}
        {url ? (
          <a className="outbound" href={url} target="_blank" rel="noopener noreferrer" onClick={onVisit}>
            {new URL(url).hostname} ↗<span className="visually-hidden"> {s.title} · {t("newWindow")}</span>
          </a>
        ) : <small>{r(s.url ? "unsafe" : "noLink")}</small>}
        {blocks.length ? (
          <details>
            <summary>{r("excerpt")}<span className="visually-hidden"> · {s.title}</span></summary>
            <blockquote lang={s.lang}>
              {blocks.map((text, i) => <p key={i}>{text}</p>)}
            </blockquote>
          </details>
        ) : <small>{t("titleOnly")}</small>}
      </div>
    );
  }
  const published = Date.parse(s.published_at ?? "");
  return (
    <section
      className={s.social ? "social-lead" : "report"}
      tabIndex={-1}
      aria-labelledby={titleId}
      id={active ? "evidence" : undefined}
    >
      {selected && (
        <div className="selected-claim">
          <small>
            {t(selected.kind)} · {r("cited")}
          </small>
          <p>{selected.text}</p>
        </div>
      )}
      <h2 className="source-heading" id={titleId}>
        <span>
          <b className="report-number">{index + 1}</b> {s.outlet}{" "}
          <b>{s.lang.toUpperCase()}</b> {opened && <b>{r("opened")}</b>}
        </span>
        <span lang={s.lang}>{s.title}</span>
      </h2>
      <small>
        {s.social ? t("social") : blocks.length ? r("excerpt") : t("titleOnly")}{" "}
        ·{" "}
        {Number.isFinite(published) ? (
          <time dateTime={s.published_at}>
            {r("published")} ·{" "}
            {new Date(published).toLocaleString(lang, {
              dateStyle: "medium",
              timeStyle: "long",
            })}
          </time>
        ) : (
          r("day") + " · " + date(s.date, lang)
        )}
      </small>
      {!s.social && (
        <small>
          {t(s.primary ? "institution" : "origin")} ·{" "}
          {s.origin || t("unknownOrigin")}
        </small>
      )}
      {s.updated_at &&
        Date.parse(s.updated_at) > Date.parse(s.published_at ?? "") && (
          <small>
            {t("updatedSource")} · {new Date(s.updated_at).toLocaleString(lang)}
          </small>
        )}
      {s.byline && <small>{s.byline}</small>}
      {s.local_only && <small>{reportCopy(lang)("excluded")}</small>}
      {!s.social && (
        <small>
          {blocks.length ? t("publishedBy") : url ? t("headlineOnly") : null}
          {s.format === "video" && " · " + t("clip")}
        </small>
      )}
      {blocks.length > 0 && (
        <blockquote lang={s.lang}>
          {blocks.map((text, i) => (
            <p key={i}>{text}</p>
          ))}
        </blockquote>
      )}
      {!url && <small>{r(s.url ? "unsafe" : "noLink")}</small>}
      {url && (
        <a
          href={url}
          className="outbound"
          target="_blank"
          rel="noopener noreferrer"
          onClick={onVisit}
        >
          {t("original")} · {new URL(url).hostname} <ArrowUpRight size={16} />
          <span className="visually-hidden">
            {" "}
            · {s.outlet} · <span lang={s.lang}>{s.title}</span> ·{" "}
            {t("newWindow")}
          </span>
        </a>
      )}
      {cited?.length && returnTo ? (
        <details>
          <summary>
            {r("cited")} · {cited.length}
          </summary>
          {cited.map(({ claim, index }) => (
            <button
              type="button"
              className="citation-index"
              key={index}
              onClick={() => returnTo("claim-ref-text-" + index)}
            >
              {t(claim.kind)} · {claim.text}
            </button>
          ))}
        </details>
      ) : null}
    </section>
  );
}

type References = {
  t: T;
  lang: Language;
  sources: Article[];
  jump: (id: string, anchor?: string, claim?: Claim) => void;
};

export function Claims({
  claims,
  sources,
  jump,
  t,
  lang,
  actions,
  group = "edition-ref",
  prefix = "",
}: References & { claims: Claim[]; group?: string; actions?:(c:Claim)=>React.ReactNode; prefix?: string }) {
  const r = readerCopy(lang);
  const [names, setNames] = useState(false);
  const [guide, setGuide] = useState(false);
  const [current, setCurrent] = useState(0);
  const [showTip, setTip] = useState(true);
  const byId = indexReports(sources);
  const counts = new Map<Claim["kind"], number[]>();
  const sections: { kind: Claim["kind"]; indices: number[] }[] = [];
  const items = claims.map((claim, i) => {
    const { kind } = claim;
    if (!counts.has(kind)) counts.set(kind, []);
    counts.get(kind)!.push(i);
    // Keep answer chronology and original citation indices. Comparisons can
    // group interleaved points from different outlets under one heading.
    const section = group === "claim-ref"
      ? sections.find((part) => part.kind === kind)
      : sections.at(-1);
    if (section?.kind === kind) section.indices.push(i);
    else sections.push({ kind, indices: [i] });
    const refs = evidenceFor(claim, sources, byId);
    if (!refs) return null;
    const reports = refs.map((ref) => ref.source);
    const origins = reports
      .filter(
        (s) =>
          !s.primary &&
          [s.origin, s.outlet].every(
            (v) => v.trim() && v.trim().toLowerCase() !== "unknown",
          ),
      )
      .map((s) => s.origin.trim().toLowerCase());
    return {
      refs,
      key: JSON.stringify(refs.map((ref) => ref.index).sort()),
      origins: originCount({ sources: reports }),
      repeated: origins.length - new Set(origins).size,
    };
  });
  if (!claims.length) return null;
  function focus(i: number) {
    setCurrent(i);
    document.getElementById(prefix + group + "-text-" + i)?.focus();
  }
  return (
    <>
      {group === "claim-ref" && (
        <div className="reader-tools">
          {showTip && (
            <small>
              {r("tips")}{" "}
              <button onClick={() => setTip(false)} aria-label={t("close")}>
                ×
              </button>
            </small>
          )}
          <details>
            <summary>{r("legend")}</summary>
            <small>{r("meanings")}</small>
            <div className="claim-outline">
              {Array.from(counts, ([kind, indices]) =>
                indices.map((index, ordinal) => (
                  <button
                    key={index}
                    aria-controls={prefix + group + "-text-" + index}
                    onClick={() => focus(index)}
                  >
                    {t(kind)}
                    {indices.length > 1 && ` · ${ordinal + 1}/${indices.length}`}
                  </button>
                )),
              )}
            </div>
            <label>
              <input
                type="checkbox"
                checked={names}
                onChange={(e) => setNames(e.target.checked)}
              />
              {r("names")}
            </label>
            <label>
              <input
                type="checkbox"
                checked={guide}
                onChange={(e) => setGuide(e.target.checked)}
              />
              {r("guide")}
            </label>
          </details>
        </div>
      )}
      {sections.map(({ kind, indices }) => {
        const Icon = icons[kind] ?? BookOpen;
        return (
          <section
            key={indices[0]}
            data-claim={kind}
            className={group === "claim-ref" ? "comparison-part" : undefined}
          >
            {group !== "answer-ref" || kind === "correction" || kind === "uncertain" || kind === "disputed" ? (
              <h3><Icon size={19} />{t(kind)}</h3>
            ) : null}
            {indices.map((i) => {
              const item = items[i],
                claim = claims[i];
              return (
                <div
                  key={i}
                  className={guide && i === current ? "guided" : undefined}
                >
                  <p
                    id={prefix + group + "-text-" + i}
                    tabIndex={guide ? 0 : -1}
                    onFocus={() => setCurrent(i)}
                    onClick={() => setCurrent(i)}
                  >
                    {!item ? (
                      r("missing")
                    ) : (
                      <>
                        {claim.text}{" "}
                        {item.refs.map(({ index, source }, position) => {
                          const anchor = prefix + group + "-" + i + "-" + position;
                          return (
                            <button
                              key={source.id}
                              id={anchor}
                              title={source.outlet + " · " + source.title}
                              className="ref"
                              onClick={() => jump(source.id, anchor, claim)}
                            >
                              {index + 1}{" "}
                              <span
                                className={
                                  names ? undefined : "visually-hidden"
                                }
                              >
                                · {source.outlet}
                              </span>
                              <span className="visually-hidden">
                                {" "}
                                · <span lang={source.lang}>{source.title}</span>
                              </span>
                            </button>
                          );
                        })}
                      </>
                    )}
                  </p>
                  {item && actions?.(claim)}
                  {item && (
                    <details className="claim-preview">
                      <summary>
                        {names
                          ? r("preview")
                          : [...new Set(item.refs.map(({ source }) => source.outlet))].join(" · ")}
                        {item.repeated > 0 &&
                          " · " + item.repeated + " " + r("repeated")}
                      </summary>
                      <small>
                        {t("sources")} {item.refs.length} · {item.origins} {t("origins")}
                        {item.key === items[i - 1]?.key && " · " + r("shared")}
                      </small>
                      {item.refs.map(({ index, source: s }) => (
                        <div key={index}>
                          <small>
                            <b className="report-number">{index + 1}</b>{" "}
                            {s.outlet} · {s.date && date(s.date, lang) + " · "}
                            {s.text.trim() ? r("excerpt") : t("titleOnly")}
                          </small>
                          <strong lang={s.lang}>{s.title}</strong>
                          {paragraphs(s.text).map((text, j) => (
                            <p key={j} lang={s.lang}>
                              {text}
                            </p>
                          ))}
                        </div>
                      ))}
                    </details>
                  )}
                </div>
              );
            })}
          </section>
        );
      })}
    </>
  );
}

type AskProps = References & {
  prefix?: string;
  api: Requester;
  event: Story;
  lang: Language;
  token: string;
  allowed: () => boolean;
  busy: boolean;
  run: (action: () => Promise<void>) => void;
  onBudget: (b: Budget) => void;
  last?: number;
  learnKey?: string;
  before: boolean;
  after: boolean;
};
export function Ask({
  api,
  event,
  lang,
  token,
  allowed,
  busy,
  run,
  onBudget,
  last,
  learnKey,
  before,
  after,
  prefix = "",
  ...refs
}: AskProps) {
  const { t } = refs;
  const input = useRef<HTMLTextAreaElement>(null);
  const r = readerCopy(lang);
  const [draft, setDraft] = useState("");
  function suggest(text: string) {
    setDraft((old) => old || question);
    edit(text);
    input.current?.focus();
  }
  const [question, edit] = useState("");
  const [answers, setAnswers] = useState<ReadingTurn[]>([]);
  const topic = event.topic_key || event.topic;
  const [learned, setLearned] = useState(() => learnKey ? learnedChoice(learnKey,topic) : undefined);
  const [web, setWeb] = useState(false);
  const [style, setStyle] = useState<typeof styles[number]>(learned?.style ?? "news");
  const [depth, setDepth] = useState<keyof typeof durations>(learned?.depth ?? "short");
  const copy = readingCopy[lang];
  const l=studio[lang];
  const [angle,aim]=useState<typeof angles[number]>("general");
  const [waiting,wait]=useState(false);
  const [parked,park]=useState("");
  const [skipped,skip]=useState<string[]>([]);
  const options=event.sources.filter(s=>!s.social&&!s.local_only&&(s.title||s.text));
  const eligible=options.filter(s=>!skipped.includes(s.id));
  const excerpts=eligible.filter(s=>s.text?.trim()).length;
  function preset(s:typeof style,d:typeof depth,a:typeof angle) {
    setStyle(s); setDepth(d); aim(a);
  }
  const outlet = event.sources.find(s => !s.local_only && !s.social)?.outlet;
  const [selected, select] = useState(0);
  const answer = answers[selected];
  const passage = answer?.claims.at(-1)?.text;
  const size = [...question.trim()].length;
  function submit(article: boolean) {
    if (busy || (article ? size > 0 || !eligible.length : !size || size > 1000)) return;
    if (article && answers.length && !window.confirm(r("replaceThread"))) return;
    if (!allowed()) return;
    const prompt = article ? [copy.read, copy[style], durations[depth], l[angle]].join(" · ") : question.trim();
    const previous = article ? [] : answers.slice(-9);
    const focus = document.activeElement;
    wait(true);
    run(async () => {
      try {
        const reply = await api<{ claims: Claim[]; budget: Budget; background?: Article[] }>(
          "events/" + encodeURIComponent(event.id) + "/ask",
          {
            lang, version: event.version, token: token || undefined, question: prompt,
            reading: article || previous.length || web ? {
              ...(web && {web:true}),
              ...(article ? {article:{style,depth,...(skipped.length>0 && {sources:eligible.map(s=>s.id)}),...(angle!=="general" && {angle})}} : {history:historyFor(previous)}),
            } : undefined,
          },
        );
        onBudget(reply.budget);
        if (article && learnKey && reply.claims.length) {
          rememberChoice(learnKey,topic,{style,depth});
          setLearned(learnedChoice(learnKey,topic));
        }
        setAnswers([...previous, { claims: reply.claims, question: prompt, background:web ? reply.background ?? [] : undefined }]);
        select(previous.length);
        setDraft("");
        edit("");
        requestAnimationFrame(() => {
          if (document.activeElement === document.body || document.activeElement === focus)
            document.getElementById(prefix + "story-answer")?.focus();
        });
      } finally { wait(false); }
    });
  }
  return (
    <div className="ask">
      <label className="research-switch">
        <input type="checkbox" checked={web} disabled={busy} onChange={e => setWeb(e.target.checked)} />
        {copy.search}
      </label>
      {web && <small>{copy.disclosure} Wikipedia · GOV.UK · Europe PMC</small>}
      <details className="explore">
        <summary><Sparkles size={16} /> {copy.explore}<small>{copy[style]} · {durations[depth]} · {l[angle]}</small></summary>
        <div className="studio-info">
          <strong>{l.ready} · {eligible.length}</strong>
          <small>{l.texts} · {excerpts}　{l.excluded} · {event.sources.length-eligible.length}</small>
          {!eligible.length ? <small role="alert">{l.one}</small> : !excerpts && <small>{l.headlines}</small>}
          {options.length>1 && <details className="source-picker">
            <summary>{l.select}</summary>
            <div className="studio-row">
              <button disabled={busy} onClick={()=>skip([])}>{l.all}</button>
              {options.some(s=>s.text?.trim()) && options.some(s=>!s.text?.trim()) &&
                <button disabled={busy} onClick={()=>skip(options.filter(s=>!s.text?.trim()).map(s=>s.id))}>{l.onlytext}</button>}
              {options.some(s=>s.primary) && options.some(s=>!s.primary) &&
                <button disabled={busy} onClick={()=>skip(options.filter(s=>s.primary).map(s=>s.id))}>{l.onlynews}</button>}
            </div>
            {options.map(s=><label key={s.id}>
              <input type="checkbox" checked={!skipped.includes(s.id)} disabled={busy}
                onChange={e=>skip(e.target.checked?skipped.filter(id=>id!==s.id):[...skipped,s.id])}/>
              <span>{s.outlet} · {s.title}</span>
            </label>)}
          </details>}
          {!!skipped.length && <small>{l.scope}</small>}
        </div>
        <strong>{l.quick}</strong>
        <div className="studio-row">
          <button disabled={busy} onClick={()=>preset("brief","flash","general")}>{copy.brief} · 30 s</button>
          <button disabled={busy} onClick={()=>preset("plain","short","glossary")}>{l.starter}</button>
          <button disabled={busy} onClick={()=>preset("analysis","medium","evidence")}>{l.verify}</button>
          <button disabled={busy} onClick={()=>preset("narrative","short","timeline")}>{l.timeline}</button>
        </div>
        <label className="studio-angle">{l.angle}
          <select value={angle} disabled={busy} onChange={e=>aim(e.target.value as typeof angle)}>
            {angles.map(id=><option key={id} value={id}>{l[id]}</option>)}
          </select>
        </label>
        {learned && learnKey && <small>{copy.learned} · <button type="button" className="prep" disabled={busy}
          onClick={() => {
            rememberChoice(learnKey,topic);
            setLearned(undefined); setStyle("news"); setDepth("short");
          }}>{copy.forgetStyle}</button></small>}
        <div className="reading-options">
          <label>{copy.style}
            <select value={style} disabled={busy} onChange={e => setStyle(e.target.value as typeof style)}>
              {styles.map(id => <option key={id} value={id}>{copy[id]}</option>)}
            </select>
          </label>
          <label>{copy.duration}
            <select value={depth} disabled={busy} onChange={e => setDepth(e.target.value as typeof depth)}>
              {Object.entries(durations).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
            </select>
          </label>
        </div>
        <div className="studio-note">
          <small>{l[("hint"+style) as `hint${typeof style}`]} · ≤ {({flash:90,short:350,medium:850,long:1600})[depth]} {l.words}</small>
          <small>{copy.length}</small>
          <button className="prep" disabled={busy} onClick={()=>{preset("news","short","general");setWeb(false);skip([])}}>{l.defaults}</button>
          {!!size && <button className="prep" disabled={busy} onClick={()=>{park(question);edit("")}}>{l.draft}</button>}
        </div>
        <button type="button" className="read-article" disabled={busy || size > 0 || !eligible.length} onClick={() => submit(true)}>
          <BookOpen size={17} /> {copy.read}
        </button>
      </details>
      <div role="status" className="visually-hidden">
        {answer && (answer.claims.length ? t("answer") : t("unsupported"))}
      </div>
      {waiting && <div role="status" className="studio-info"><progress/>{l.loading}</div>}
      {answer && (
        <>
          <h3 className="submitted-question" tabIndex={-1} id={prefix + "story-answer"}>
            {t("answer")} · {selected + 1}/{answers.length}
          </h3>
          <blockquote>{answer.question}</blockquote>
          <button
            type="button"
            className="prep"
            disabled={busy}
            onClick={() => suggest(answer.question)}
          >
            {r("askAgain")}
          </button>
          {answers.length > 1 && (
            <div className="claim-outline">
              {answers.map((a, i) => (
                <button
                  type="button"
                  key={i}
                  disabled={busy}
                  aria-current={i === selected ? "step" : undefined}
                  onClick={() => select(i)}
                >
                  {t("answer")} {i + 1}
                </button>
              ))}
            </div>
          )}
          <small>{r("answer")}</small>
          {answer.claims.length ? (
            <Studio key={selected+"-"+answers.length+"-"+answer.question} claims={answer.claims}
              sources={[...refs.sources,...(answer.background??[])]} lang={lang} busy={busy}
              explain={text=>suggest(copy.explain+" «"+text+"»")}>
              {(shown,actions)=><Claims actions={actions}
              key={selected}
              lang={lang}
              group="answer-ref"
              prefix={prefix}
              claims={shown}
              {...refs}
              sources={[...refs.sources,...(answer.background ?? [])]}
              jump={(id,anchor,claim) => {
                if (answer.background?.some(s => s.id === id)) {
                  document.getElementById(prefix+"context-"+id)?.focus();
                } else refs.jump(id,anchor,claim);
              }}
            />}
            </Studio>
          ) : (
            <p>{r("insufficient")}</p>
          )}
        </>
      )}
      {answer?.background && <div className="context-links">
        {answer.background.length ? <h3>{copy.background}</h3> : <small>{copy.noWeb}</small>}
        {answer.background.map((s,i) => (
          <div tabIndex={-1} key={s.id} id={prefix+"context-"+s.id}>
            <Evidence compact s={s} lang={lang} index={refs.sources.length + i} />
          </div>
        ))}
      </div>}
      {answer && <>
        <button className="prep clear-conversation" disabled={busy} onClick={() => {
          setAnswers([]); select(0); setDraft(""); input.current?.focus();
        }}>{copy.reset}</button>
        <small>{copy.memory}</small>
      </>}
      <h3><CircleHelp size={16} /> {t("ask")}</h3>
      <form onSubmit={e => { e.preventDefault(); submit(false); }}>
        <div className="question-shortcuts">
          {passage && <button className="prep" type="button" disabled={busy}
            onClick={() => suggest(copy.explain + " «" + passage + "»")}>
            {copy.explain} «{[...passage].slice(0, 68).join("")}{[...passage].length > 68 ? "…" : ""}»
          </button>}
          {[answer ? copy.gaps : outlet && copy.outlet.replace("%s", () => outlet),
            event.timeline.length ? copy.changes : copy.impact].map(prompt => prompt && (
            <button type="button" key={prompt} className="prep" disabled={busy}
              onClick={() => suggest(prompt)}>{prompt} →</button>
          ))}
          {event.sources[0] && event.sources[0].lang !== lang && (
            <>
              <button
                type="button"
                className="prep"
                disabled={busy}
                onClick={() => suggest(t("translatePrompt"))}
              >
                {t("translateTitle")} →
              </button>
              <small>{t("requestCost")}</small>
            </>
          )}
          {before && (
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() => suggest(t("contextQuestion"))}
            >
              {t("askBefore")} →
            </button>
          )}
          {after && (
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() => suggest(t("laterQuestion"))}
            >
              {t("askLater")} →
            </button>
          )}
          <button
            type="button"
            className="prep"
            disabled={busy}
            onClick={() => suggest(t("supportCheck"))}
          >
            {t("askGaps")} →
          </button>
          {last && (
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() =>
                suggest(
                  r("since") +
                    " " +
                    new Date(last).toLocaleDateString(lang, {
                      dateStyle: "long",
                    }),
                )
              }
            >
              {t("since")} →
            </button>
          )}
        </div>
        <details className="studio-prompts">
          <summary>{l.prompts}</summary>
          {library.map(id=><button type="button" className="prep" key={id} disabled={busy}
            onClick={()=>suggest(l[id])}>{l[id]}</button>)}
        </details>
        {parked && <button type="button" disabled={busy} className="prep" onClick={()=>{
          park(question);edit(parked);input.current?.focus();
        }}>{l.restore}</button>}
        {draft && (
          <button
            className="prep"
            type="button"
            disabled={busy}
            onClick={() => {
              edit(draft);
              setDraft("");
              input.current?.focus();
            }}
          >
            {t("restoreDraft")}
          </button>
        )}
        <label htmlFor={prefix + "story-question"}>{t("question")}</label>
        <div>
          <textarea
            rows={Math.min(7, Math.max(1, Math.ceil(question.length / 38)))}
            onKeyDown={(e) => {
              if (
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                e.currentTarget.form?.requestSubmit();
              }
            }}
            ref={input}
            id={prefix + "story-question"}
            aria-describedby={prefix + "question-notice"}
            value={question}
            onChange={(e) => edit(e.target.value)}
            aria-label={t("question")}
            aria-invalid={size > 1000}
            disabled={busy}
            required
          />
          <button
            className="primary"
            aria-label={t("send")}
            disabled={!size || size > 1000 || busy}
          >
            <Send size={17} />
          </button>
        </div>
        <small id={prefix + "question-notice"}>
          {size >= 800 && (
            <>
              {" "}
              {Math.abs(1000 - size)} {r(size > 1000 ? "excess" : "left")}{" "}
              ·{" "}
            </>
          )}
          {t("external")}
        </small>
      </form>
    </div>
  );
}

import { discovery } from "./discovery";

export function Discovery({post, available, ...props}: Omit<AskProps, "event"|"sources"|"jump"|"before"|"after"> & {
  post?: Article;
  available: boolean;
}) {
  const {lang, api, busy} = props;
  const prefix = useId() + "-";
  const copy = discovery[lang];
  const [terms, edit] = useState(post?.keywords ?? "");
  const [result, setResult] = useState<Story>();
  const [message, show] = useState("");
  const [loading, pending] = useState(false);
  const l=studio[lang];
  const languages={it:"Italiano",en:"English",es:"Español",de:"Deutsch",fr:"Français"};
  const initial=post && Object.hasOwn(languages,post.lang)?post.lang:lang;
  const [locale,choose]=useState<string>(initial);
  const words=terms.match(/[\p{L}\p{N}]+/gu)??[];
  function change(value:string, language=locale){
    edit(value);choose(language);setResult(undefined);show("");
  }
  async function search() {
    pending(true);
    show("");
    setResult(undefined);
    try {
      const match = await api<Story|null>("research", {
        terms:terms.trim(), lang, language:locale,
      });
      if (match) setResult(match);
      else show(copy.empty);
    } catch {
      show(copy.failed);
    } finally {
      pending(false);
    }
  }
  return <details className="discovery">
    <summary>{copy.open}</summary>
    <p>{copy.notice}</p>
    <form onSubmit={e=>{ e.preventDefault(); void search(); }}>
      <input type="search" aria-label={copy.terms} placeholder={copy.terms} value={terms}
        maxLength={100} disabled={loading || busy}
        onChange={e=>change(e.target.value)}/>
      <select aria-label={l.lang} disabled={loading||busy} value={locale} onChange={e=>change(terms,e.target.value)}>
        {Object.entries(languages).map(([v,name])=><option key={v} value={v}>{name}</option>)}
      </select>
      <button disabled={loading || busy || !words.length || words.length>6}>{copy.find}</button>
    </form>
    {words.length>6 && <small>{l.limit}</small>}
    {words.length>1 && <button className="prep" disabled={loading||busy} onClick={()=>change(words.slice(0,-1).join(" "))}>{l.broaden}</button>}
    {post?.keywords && terms!==post.keywords && <button className="prep" disabled={loading||busy} onClick={()=>change(post.keywords!,initial)}>{l.resetterms}</button>}
    <div role="status">{loading ? props.t("loading") :
      result ? props.t("sources") + " · " + result.sources.length : message}</div>
    {result && <>
      {available && <Ask {...props} prefix={prefix} event={result} before={false} after={false}
        sources={result.sources} jump={id=>document.getElementById(prefix+"discovery-"+id)?.focus()}/>}
      <div className="context-links">
        {result.sources.map((s, index) => (
          <div key={s.id} tabIndex={-1} id={prefix+"discovery-"+s.id}>
            <Evidence compact s={s} index={index} lang={lang} />
          </div>
        ))}
      </div>
    </>}
  </details>;
}
