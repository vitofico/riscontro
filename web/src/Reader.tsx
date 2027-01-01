import { createPortal } from "react-dom";
import { editionCopy } from "./editionCopy";
import { useEffect } from "react";
import { quoteContext } from "./quoteContext";
import {Verification} from "./Verification";
import { readingLabels } from "./readingLabels";
import { PassageActions } from "./PassageActions";
import {one} from "./oneCopy";
import {Studio} from "./Studio";
import {studio} from "./studioCopy";
import { pollPreview, speedCopy, learnedChoice, rememberChoice, readingCopy, durations, historyFor, type ReadingTurn } from "./reading";
import { reportCopy } from "./reportCopy";
import { reportTime } from "./ReportList";
import { readerCopy } from "./readerCopy";
import { indexReports, evidenceFor, paragraphs } from "./readerEvidence";
import "./reader.css";
import type { Requester } from "./session";
import { useId, useLayoutEffect, useRef, useState } from "react";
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
import { SourceLink } from "./SourceLink";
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
  numbered = true,
  compact,
  quoted,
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
  numbered?: boolean;
  compact?: boolean;
  quoted?: {passages: React.ReactNode; includesText: boolean};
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
  const passage = !s.social && !s.local_only ? "original" : undefined;
  const lookup=<>
    {s.change_window?.length===2&&<small>{{en:"Headline change observed between checks",it:"Titolo cambiato tra i controlli",es:"Cambio de titular entre consultas",fr:"Titre modifié entre les relevés",de:"Titeländerung zwischen Prüfungen"}[lang]} · {s.change_window.map(value=>new Date(value).toLocaleString(lang)).join(" – ")}</small>}
    {!!s.lookup_terms?.length&&<small>⌕ {s.lookup_terms.join(" · ")}</small>}
    {s.reference_kind==="same_pause"&&<small>{{en:"Same ceasefire",it:"Stessa tregua",es:"Misma tregua",de:"Gleiche Waffenruhe",fr:"Même trêve"}[lang]}</small>}
    {s.reference_kind==="earlier_step"&&<small>{{en:"Earlier stage of the same event",it:"Fase precedente dello stesso evento",es:"Etapa anterior del mismo suceso",fr:"Étape antérieure du même événement",de:"Frühere Phase desselben Ereignisses"}[lang]}</small>}
  </>;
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
        <small className="report-credit">{numbered && <b className="report-number">{index + 1}</b>} {credit}</small>
        {quoted?.passages}
        <strong data-passage={passage} lang={s.lang}>{s.title}</strong>
        {lookup}
      {s.byline && <small>{s.byline}</small>}
        {url ? (
          <a className="outbound" href={url} target="_blank" rel="noopener noreferrer" onClick={onVisit}>
            {new URL(url).hostname} ↗<span className="visually-hidden"> {s.title} · {t("newWindow")}</span>
          </a>
        ) : <small>{r(s.url ? "unsafe" : "noLink")}</small>}
        {!quoted?.includesText && (blocks.length ? (
          <details>
            <summary>{r("excerpt")}<span className="visually-hidden"> · {s.title}</span></summary>
            <blockquote lang={s.lang}>
              {blocks.map((text, i) => <p key={i} data-passage={passage}>{text}</p>)}
            </blockquote>
          </details>
        ) : <small>{t("titleOnly")}</small>)}
      </div>
    );
  }
  const credit={
    en:["Author credit","Inferred from headline","Inferred from excerpt","Publisher by default","Joint investigation or partnership","Staff adaptation"],
    it:["Firma","Dal titolo","Dall’estratto","Editore predefinito","Inchiesta congiunta o collaborazione","Adattamento della redazione"],
    fr:["Signature","D’après le titre","D’après l’extrait","Éditeur par défaut","Enquête conjointe ou partenariat","Adaptation de la rédaction"],
    es:["Firma","Según el titular","Según el extracto","Editor por defecto","Investigación conjunta o colaboración","Adaptación de la redacción"],
    de:["Autorenangabe","Aus dem Titel","Aus dem Auszug","Standardmäßig Verlag","Gemeinsame Recherche oder Partnerschaft","Redaktionelle Bearbeitung"]
  }[lang];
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
          {numbered && <b className="report-number">{index + 1}</b>} {s.outlet}{" "}
          <b>{s.lang.toUpperCase()}</b> {opened && <b>{r("opened")}</b>}
        </span>
        <span data-passage={passage} lang={s.lang}>{s.title}</span>
      </h2>
      <small>
        {s.social ? t("social") : blocks.length ? r("excerpt") : t("titleOnly")}{" "}
        ·{" "}
        {Number.isFinite(published) ? (
          <time dateTime={s.published_at}>
            {s.update_only ? t("updatedSource") : r("published")} ·{" "}
            {new Date(published).toLocaleString(lang, {
              dateStyle: "medium",
              timeStyle: "long",
            })}
            {s.source_time && <> · {s.outlet} <bdi>{s.source_time.replace("T"," ")}</bdi></>}
          </time>
        ) : (
          r("day") + " · " + date(s.date, lang)
        )}
      </small>
      {!s.social && (
        <small>
          {t(s.primary ? "institution" : "origin")} ·{" "}
          {s.joint_agencies?.join(" · ") || s.origin || t("unknownOrigin")}
          {s.origin_basis && <> · {credit[{author:0,title:1,excerpt:2,publisher:3}[s.origin_basis]]}</>}
          {s.credit_kind && <> · {credit[s.credit_kind==="partner"?4:5]}</>}
        </small>
      )}
      {s.updated_at &&
        Date.parse(s.updated_at) > Date.parse(s.published_at ?? "") && (
          <small>
            {t("updatedSource")} · {new Date(s.updated_at).toLocaleString(lang)}
          </small>
        )}
      {lookup}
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
            <p key={i} data-passage={passage}>{text}</p>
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
          <details>
            <summary>{r("legend")}</summary>
            <small>{r("tips")}</small>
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
                        <span data-passage={item.refs.every(({ source }) => !source.local_only) ? "cited" : undefined}>{claim.text}</span>{" "}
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
                  {item && claim.verification && <Verification check={claim.verification} sources={sources} lang={lang}/>}
                  {item && actions?.(claim)}
                  {item && (group !== "answer-ref" || actions) && (
                    <details className="claim-preview">
                      <summary>
                        {names
                          ? r("preview")
                          : [...new Set(item.refs.map(({ source }) => source.outlet))].join(" · ")}
                        {item.repeated > 0 &&
                          " · " + r("repeated") + " · " + item.repeated}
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

const translationWarning={
      en:"Translation failed validation. Showing the original.",
      es:"No se pudo validar la traducción. Se muestra el original.",
      fr:"Traduction non validée. Affichage du texte original.",
      it:"Traduzione non convalidata. Viene mostrato il testo originale.",
      de:"Übersetzung konnte nicht geprüft werden. Der Originaltext wird angezeigt."
    };
export function SourceReading({items, sources, lang}: {
  items: Story["source_reading"]; sources: Article[]; lang: Language;
}) {
  const copy = readingCopy[lang];
  return <div className="source-reading">
    {items?.map(item => {
      const report = sources.find(s => s.id === item.id && !s.local_only && !s.social);
      if (!report || (lang === "it" && report.lang !== lang && !item.translated && !item.translation_withheld)) return null;
      const link = originLink(report.url);
      const credit = [date(report.date,lang), item.headline && copy.headline,
        item.translated ? copy.translatedItem : report.lang.toUpperCase()].filter(Boolean).join(" · ");
      return <div key={item.id}>
        {item.translation_withheld && <strong>{translationWarning[lang]}</strong>}
        <p lang={item.translated ? lang : report.lang}>{item.text}</p>
        <small>{link ? <SourceLink href={link} lang={lang} source={report}/>
          : report.outlet} · {credit}</small>
      </div>;
    })}
  </div>;
}

type Citation = {id:string;anchor:string;claim:Claim};

// Let a mounted reader handle a same-article history step before the
// application restores the article and scrolls to its heading.
const citationStep = "riscontro-citation-step";
export function restoreCitation() {
  return !window.dispatchEvent(new Event(citationStep, {cancelable:true}));
}

// History stores only a view marker. Keep the report and its passage in
// memory with this answer, never in the URL or browser history.
function useCitation() {
  const marker = useId();
  const [last, remember] = useState<Citation>();
  const [open, setOpen] = useState(false);
  useLayoutEffect(() => {
    if (!last) return;
    const url = location.href;
    function navigate(event: Event) {
      if (location.href !== url) return;
      const visible = history.state?.readingCitation === marker;
      if (open === visible) return;
      event.preventDefault();
      setOpen(visible);
    }
    window.addEventListener(citationStep, navigate);
    return () => window.removeEventListener(citationStep, navigate);
  }, [marker, last, open]);
  function show(citation?: Citation) {
    if (citation) history.pushState({...history.state, readingCitation: marker}, "");
    remember(citation);
    setOpen(!!citation);
  }
  return [open ? last : undefined, show] as const;
}

function CitationSheet({title, anchor, children}: {title:string;anchor:string;children:React.ReactNode}) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const node = ref.current!;
    const trigger = document.getElementById(anchor);
    node.showModal();
    node.querySelector<HTMLElement>("[tabindex='-1']")?.focus({preventScroll:true});
    return () => {
      node.close();
      trigger?.focus({preventScroll:true});
    };
  }, [anchor]);
  return <dialog className="citation-sheet context-links" ref={ref} aria-label={title}
    onCancel={e=>{ e.preventDefault(); history.back(); }}
    onClick={e=>{ if(e.target===e.currentTarget) history.back(); }}>
    {children}
  </dialog>;
}

type SourceSlot = { host: HTMLDivElement; label: string };

function SourcesDrawer({lang, sources, claims, prefix, focus, fallback, children, included, tools, slot}: {
  slot?: SourceSlot;
  lang: Language;
  sources: Article[];
  claims: Claim[];
  prefix: string;
  included?: Set<string>;
  tools?: React.Ref<HTMLDivElement>;
  focus?: Citation;
  fallback?: boolean;
  children?: React.ReactNode;
}) {
  const labels = readingLabels[lang];
  const cited = new Set(claims.flatMap(claim => claim.sources));
  const indices = indexReports(sources);
  const rows = [...indices.values()].filter(i => {
    const source = sources[i];
    return !source.social && !source.local_only && (cited.has(source.id) || included?.has(source.id));
  });
  const report = (index: number) => {
    const source = sources[index];
    const current = focus?.id === source.id;
    const relevant = current ? [focus.claim] : claims;
    const withheld=translationWarning[lang];
    const excerpts = new Map(relevant.filter(c => c.sources.includes(source.id)).flatMap(c => c.passages ?? [])
      // A stale or misattributed passage must never be shown as a quote.
      .filter(p => p.source === source.id && p.text.trim() &&
        (source.title.includes(p.text) || source.text.includes(p.text)))
      .map(p => [p.text, {translated:p.translation_withheld ? undefined : p.translation?.trim(),rejected:p.translation_withheld,parts:quoteContext(source.text,p.text)}]));
    const passages = [...excerpts].map(([text, {translated,rejected,parts}]) => {
      if (text === source.title && !translated && !rejected) return null;
      return <figure key={text} className="cited-passage">
        <figcaption>{labels.quote}
          {rejected && <strong> · {withheld}</strong>}
          {translated && " · " + readingCopy[lang].translatedItem}
          {translated && source.lang!=="en" && lang!=="en" && " · "+source.lang.toUpperCase()+" → EN → "+lang.toUpperCase()}
        </figcaption>
        {translated ? <blockquote lang={lang} data-passage="cited">{translated}</blockquote>
          : <blockquote lang={source.lang} data-passage="original">{text}</blockquote>}
        {(translated || parts) && <details>
          <summary>{translate(lang)("original")} · {source.lang.toUpperCase()}</summary>
          {translated && <Alignment from={source.lang} to={lang} text={text} translated={translated}/>}
          {parts && <blockquote lang={source.lang} data-passage="original">
            {parts[0]}<mark>{parts[1]}</mark>{parts[2]}
          </blockquote>}
        </details>}
      </figure>;
    });
    const includesText = excerpts.has(source.text) || [...excerpts.values()].some(p => p.parts);
    return <div key={source.id} tabIndex={-1} id={prefix+"context-"+source.id}>
      {current && <button type="button" className="return-reading" onClick={()=>history.back()}>
        ← {translate(lang)("returnClaim")}
      </button>}
      <Evidence compact s={source} lang={lang} index={index} quoted={{passages, includesText}} />
    </div>;
  };
  const selected = rows.find(i => sources[i].id === focus?.id);
  const panel = <details className="sources-drawer" open={fallback || undefined} onToggle={e=>{
    if (!e.currentTarget.open) e.currentTarget.querySelector(".studio-tools")?.removeAttribute("open");
  }}>
    <summary>{slot?.label ?? labels.sources}</summary>
    {tools && <div ref={tools}/>}
    {!!rows.length && <div className="context-links">
      {[true,false].map(used => {
        const group = rows.filter(index => index !== selected && cited.has(sources[index].id) === used);
        return group.length ? <div key={String(used)} className="source-group">
          <h3>{used ? labels.cited : labels.other} · {group.length}</h3>
          {group.map(report)}
        </div> : null;
      })}
    </div>}
    {children}
  </details>;
  // One disclosure and one set of report IDs. For the short edition the
  // trigger sits next to the grade. Generated answers keep citations nearby.
  return <>
    {slot ? createPortal(panel, slot.host) : panel}
    {focus && selected !== undefined && <CitationSheet title={labels.cited} anchor={focus.anchor}>
      {report(selected)}
    </CitationSheet>}
  </>;
}

type AskProps = References & {
  exhausted?: boolean;
  managed?: boolean;
  children?: React.ReactNode;
  preview?: React.ReactNode;
  openSources?: boolean;
  eventSourcesListed?: boolean;
  sourceSlot?: SourceSlot;
  prefix?: string;
  api: Requester;
  event: Story;
  lang: Language;
  token: string;
  allowed: () => boolean;
  busy: boolean;
  run: (action: () => Promise<void>, at?: "article" | "question") => void;
  // The last request failed. Show the notice beside the control that sent it.
  failure?: { at: "article" | "question"; notice: React.ReactNode };
  // A request for this story runs, also when an earlier view of it sent it.
  pending?: boolean;
  onBudget: (b: Budget) => void;
  onClearAnswer?: () => void;
  restore?: import("./progress").Checkpoint | true;
  conversations?: Map<string, ReadingTurn[]>;
  // The unsent question of the open story. It outlives a new version of it.
  drafts?: Map<string, string>;
  learnKey?: string;
};
export function Ask({
  exhausted, managed, children, preview, openSources, eventSourcesListed, sourceSlot, api,
  event,
  lang,
  token,
  allowed,
  busy,
  run,
  failure, pending,
  onBudget,
  conversations, drafts, restore,
  onClearAnswer,
  learnKey,
  prefix = "",
  ...refs
}: AskProps) {
  const { t } = refs;
  const input = useRef<HTMLTextAreaElement>(null);
  const composer = useRef<HTMLDetailsElement>(null);
  const answerHeading = useRef<HTMLHeadingElement>(null);
  const ui=one[lang];
  const r = readerCopy(lang);
  const [draft, setDraft] = useState("");
  const [locator,locate]=useState<HTMLElement>();
  function suggest(text: string,origin?:HTMLElement) {
    locate(origin);
    setDraft((old) => old || question);
    edit(text);
    if(composer.current) composer.current.open=true;
    input.current?.focus();
    input.current?.scrollIntoView({block:"center"});
  }
  const [unsent] = useState(() => drafts?.get(event.id) ?? "");
  const [question, setQuestion] = useState(unsent);
  function edit(text: string) {
    setQuestion(text);
    if (text) drafts?.set(event.id, text);
    else drafts?.delete(event.id);
  }
  // Only public story answers survive a story switch. The parent owns this
  // bounded in-memory cache for the current account, locale and privacy mode.
  const key = JSON.stringify([event.id, event.version]);
  const [localAnswers, setAnswers] = useState<ReadingTurn[]>([]);
  const answers = conversations?.get(key) ?? localAnswers;
  function store(turns: ReadingTurn[]) {
    if (conversations) {
      conversations.delete(key);
      if (turns.length) conversations.set(key, turns);
      if (conversations.size > 5) conversations.delete(conversations.keys().next().value!);
    }
    setAnswers(turns);
  }
  const [saved,saveArticle]=useState<ReadingTurn>();
  const [loadingSaved,setLoadingSaved]=useState(false);
  const started=useRef(false);
  const resumeParagraph=useRef<number|undefined>(undefined);
  useEffect(()=>{
    if(!restore||answers.length||busy||started.current){
      setLoadingSaved(false);
      return;
    }
    let active=true;
    const point=restore===true?undefined:restore;
    if(point?.receipt)setLoadingSaved(true);
    api<import("./reading").ReadingReply|null>("events/"+encodeURIComponent(event.id)+"/saved?lang="+lang+"&version="+event.version)
      .then(reply=>{
        if(!active||!reply?.receipt||reply.version!==event.version||conversations?.has(key))return;
        const restored={...reply,article:true,question:readingCopy[lang].explore};
        if(reply.receipt!==point?.receipt){saveArticle(restored);return;}
        resumeParagraph.current=point.paragraph;
        store([restored]);
      }).catch(()=>{}).finally(()=>{if(active)setLoadingSaved(false)});
    return ()=>{active=false;};
  },[key,lang,!!restore,busy,answers.length]);
  const topic = event.topic_key || event.topic;
  const [learned, setLearned] = useState(() => learnKey ? learnedChoice(learnKey,topic) : undefined);
  const [early, setEarly] = useState<ReadingTurn>();
  const [quick, setQuick] = useState(false);
  const [singleProvider, setSingleProvider] = useState(false);
  const [webChoice, setWeb] = useState<boolean>();
  // A reply may finish after the reader has left and returned to this story.
  const web = webChoice ?? (event.id.startsWith("research-") || !answers.length || answers.at(-1)?.background !== undefined);
  const [depth,setDepth] = useState<"flash"|"short"|"medium">(
    learned?.depth==="flash" || learned?.depth==="medium"?learned.depth:"short");
  const style = depth==="flash"?"brief":"news";
  const copy = readingCopy[lang];
  const l=studio[lang];
  const [sending,wait]=useState(false);
  const waiting=sending||!!pending;
  const [retrying,setRetrying]=useState(false);
  const progress=useRef<string|undefined>(undefined);
  useLayoutEffect(()=>()=>{progress.current=undefined},[]);
  const [skipped,skip]=useState<string[]>([]);
  const options=event.sources.filter(s=>!s.social&&!s.local_only&&(s.title||s.text));
  const eligible=options.filter(s=>!skipped.includes(s.id));
  const [citation, showCitation] = useCitation();
  const drawer = useRef<HTMLDivElement>(null);
  const [toolSlot, setToolSlot] = useState<HTMLDivElement | null>(null);
  const [turn, select] = useState<number>();
  const selected = turn ?? Math.max(0, answers.length - 1);
  const answer = early ?? answers[selected];
  // A frame can run before React commits the response. Focus only after
  // this answer mounts, and respect readers who moved to another control.
  const pendingFocus = useRef<Element | null | undefined>(undefined);
  useLayoutEffect(() => {
    if(resumeParagraph.current!==undefined && answer?.receipt){
      const node=document.querySelectorAll<HTMLElement>('p[id^="answer-ref-text-"]')[resumeParagraph.current];
      resumeParagraph.current=undefined;
      node?.focus({preventScroll:true});
      node?.scrollIntoView({block:"center"});
      return;
    }
    const trigger = pendingFocus.current;
    pendingFocus.current = undefined;
    const heading = answerHeading.current;
    if (trigger === undefined || !heading ||
        (document.activeElement !== document.body && document.activeElement !== trigger)) return;
    heading.focus({preventScroll: true});
    const top = heading.getBoundingClientRect().top;
    const inset = document.querySelector(".reading-bar")?.clientHeight ?? 0;
    if (top < inset || top > window.innerHeight * .42)
      heading.scrollIntoView({block: "start"});
  }, [answer]);
  const found = event.id.startsWith("research-");
  const items = answer?.source_reading ?? (!answer || answer.reading_fallback ? event.source_reading : undefined);
  const digest = items?.length ? <SourceReading items={items} lang={lang}
    sources={[...event.sources,...(answer?.background ?? [])]} /> : null;
  const generated = !!(answer?.article && answer.claims.length && !answer.reading_fallback);
  const sections = answer?.sections?.filter(section => section.claims.length && section.title.trim()) ?? [];
  const allSources = [...refs.sources, ...(answer?.background ?? [])];
  const allClaims = [...(answer?.claims ?? []), ...sections.flatMap(section => section.claims)];
  const insufficient = answer?.insufficient || event.insufficient;
  const labels = readingLabels[lang];
  const coverage = answer?.coverage ?? event.coverage;
  function showReport(id:string, anchor = "", claim?:Claim) {
    if (!claim || (!generated && !found && !claim.passages?.length && !answer?.background?.some(s=>s.id===id))) {
      refs.jump(id, anchor, claim);
      return;
    }
    const source = allSources.find(s=>s.id===id);
    if (!source || source.social || source.local_only) return;
    showCitation({id, anchor, claim});
  }
  const slot = answer ? undefined : sourceSlot;
  function closeSources() {
    showCitation(undefined);
    const disclosure = (slot?.host ?? drawer.current)?.querySelector<HTMLDetailsElement>("details.sources-drawer");
    if (disclosure) disclosure.open = false;
  }
  const passage = answer?.claims.at(-1)?.text;
  const size = [...question.trim()].length;
  function submit(article: boolean) {
    if (busy || (article ? !eligible.length : !size || size > 1000)) return;
    if (!allowed()) return;
    const prompt = article ? [copy.explore,durations[depth]].join(" · ") : question.trim();
    const previous = article ? [] : answers.slice(-9);
    const focus = document.activeElement;
    wait(true);
    setRetrying(false);
    const fast = article && web && managed && !found && !skipped.length && depth==="flash" && quick;
    const id=article && web && managed && !skipped.length && !singleProvider && !fast
      ? globalThis.crypto?.randomUUID?.() : undefined;
    progress.current=id;
    let shown = false;
    if (id) void pollPreview(api,id,event.version,()=>progress.current===id, reply=>{
      setRetrying(true);
      if (reply) {
        shown = true;
        closeSources();
        pendingFocus.current = focus;
        setEarly({question:prompt, article:true, claims:reply.claims, background:reply.background, coverage:"single"});
      }
    });
    run(async () => {
      try {
        const reply = await api<Omit<ReadingTurn, "question"> & { budget: Budget }>(
          "events/" + encodeURIComponent(event.id) + "/ask",
          {
            lang, version: event.version, token: token || undefined, question: prompt,progress:id,
            reading: article || previous.length || web ? {
              ...(web && {web:true}),
              ...(fast && {quick:true}),
              ...(!fast && web && article && !found && !skipped.length && singleProvider && {single_provider:true}),
              ...(article ? {article:{style,depth,...(skipped.length>0 && {sources:eligible.map(s=>s.id)})}} : {history:historyFor(previous)}),
            } : undefined,
          },
        );
        if (article && learnKey && reply.claims.length) {
          rememberChoice(learnKey,topic,{style,depth});
          setLearned(learnedChoice(learnKey,topic));
        }
        if (!shown || reply.coverage==="single") {
          setEarly(undefined);
          pendingFocus.current = focus;
          closeSources();
        }
        store([...previous, {
          article, receipt:reply.receipt, claims: reply.claims, reading_fallback: reply.reading_fallback, question: prompt,
          insufficient: reply.insufficient, coverage: reply.coverage, sections: reply.sections,
          source_reading: reply.source_reading,
          background: web && !(article && found && !reply.background?.length) ? reply.background ?? [] : undefined,
        }]);
        select(undefined);
        onBudget(reply.budget);
        if (!article) { setDraft(""); locate(undefined); edit(""); }
      } catch (error) {
        setEarly(undefined);
        showCitation(undefined);
        throw error;
      } finally { progress.current=undefined;wait(false); }
    }, article ? "article" : "question");
  }
  const reset = (
    <button type="button" className="prep clear-conversation" disabled={busy} onClick={() => {
      if (!window.confirm(r("replaceThread"))) return;
      started.current=true; saveArticle(undefined);onClearAnswer?.();
      store([]); showCitation(undefined); select(undefined); setDraft(""); locate(undefined); edit("");
      if (!composer.current) document.getElementById("story-title")?.focus();
      if (composer.current) {
        composer.current.open=false;
        composer.current.querySelector("summary")?.focus();
      }
    }}>{copy.reset}</button>
  );
  const consent = (
    <div className="one-line">
      <label className="research-switch">
        <input type="checkbox" checked={web} disabled={busy} onChange={e=>setWeb(e.target.checked)}/>
        {ui.online}
      </label>
      <small>{ui.cost}</small>
    </div>
  );
  const canAsk = !insufficient && !exhausted;
  const besideArticle = failure?.at === "article" && !answer && canAsk;
  // Preserve citation numbers from the whole thread without presenting
  // unrelated timeline items as reporting for this article.
  const includeReports = generated || found || answer?.background?.length || allClaims.some(c => c.passages?.length);
  // The edition already lists every original below the cited passages.
  // Search results still need their own list, even when opened from an event.
  const originals = eventSourcesListed ? [] : event.sources;
  const included = new Set([...originals, ...(answer?.background ?? [])].map(s => s.id));
  return (
    <div className={answer ? "ask" : "ask start-reading"}>
      {!early && conversations && canAsk && !busy &&
        <PassageActions key={selected} lang={lang} suggest={suggest}/>}
      {found && !answer && <small>{ui.found} · {event.sources.length}</small>}
      {!answer && (digest || preview)}
      {!answer&&loadingSaved&&<div role="status" className="studio-info">
        <progress aria-labelledby={prefix+"saved-progress"}/><span id={prefix+"saved-progress"}>{t("loading")}</span>
      </div>}
      {!answer&&restore&&saved&&<button className="prep" disabled={busy} onClick={()=>{store([saved]);saveArticle(undefined);}}>{editionCopy(lang)("reopen_saved")}</button>}
      {!answer && canAsk && <div className="one-reading">
        {found ? <small>{ui.cost}</small> : consent}
        <button type="button" className="read-article" disabled={busy || !eligible.length}
          onClick={()=>submit(true)}>
          <BookOpen size={19}/>{waiting ? l.loading : event.id.startsWith("research-") ? ui.details : copy.explore}
        </button>
        {besideArticle && failure.notice}
        <details className="explore">
          <summary>{ui.options}</summary>
          <small>{ui.why}</small>
          {web && !found && !skipped.length && <small>{{
            en:"Managed web search has 45 seconds across providers. Verification may take longer.",
            it:"La ricerca web gestita ha 45 secondi totali per tutti i fornitori. La verifica può richiedere più tempo.",
            es:"La búsqueda web gestionada tiene 45 segundos entre proveedores. La verificación puede tardar más.",
            fr:"La recherche web gérée dispose de 45 secondes au total. La vérification peut durer plus longtemps.",
            de:"Die verwaltete Websuche hat insgesamt 45 Sekunden. Die Prüfung kann länger dauern."
          }[lang]}</small>}
          {web && managed && !found && !skipped.length && depth==="flash" && <label>
            <input type="checkbox" checked={quick} disabled={busy} onChange={e=>setQuick(e.target.checked)}/>
            {speedCopy[lang].quick}
          </label>}
          {web && !found && !skipped.length && !(managed && depth==="flash" && quick) && <label>
            <input type="checkbox" checked={singleProvider} disabled={busy}
              onChange={e=>setSingleProvider(e.target.checked)}/>
            {{it:"Ricerca gestita senza secondo fornitore",en:"Use only the first provider for managed search",
              es:"Usar solo el primer proveedor en la búsqueda gestionada",
              fr:"Recherche gérée avec le premier fournisseur uniquement",
              de:"Verwaltete Suche nur mit dem ersten Anbieter"}[lang]}
          </label>}
          <div className="studio-row">
            {(["flash","short","medium"] as const).map(d=><button key={d} disabled={busy}
              aria-pressed={depth===d} onClick={()=>setDepth(d)}>{ui[d]}</button>)}
          </div>
          {learned && learnKey && <button className="prep" disabled={busy} onClick={()=>{
            rememberChoice(learnKey,topic);setLearned(undefined);setDepth("short")
          }}>{copy.forgetStyle}</button>}
          {web && !found && <small>{ui.terms} Google News · Wikipedia · GOV.UK · Europe PMC</small>}
          {options.length>1 && <div className="source-picker">
            {options.map(s=><label key={s.id}>
              <input type="checkbox" checked={!skipped.includes(s.id)} disabled={busy}
                onChange={e=>skip(e.target.checked?skipped.filter(id=>id!==s.id):[...skipped,s.id])}/>
              <span>{s.outlet} · {s.title}</span>
            </label>)}
          </div>}
          {!!skipped.length && <small>{l.scope}</small>}
        </details>
        {!eligible.length && <small role="alert">{l.one}</small>}
      </div>}
      <div role="status" className="visually-hidden">
        {answer && !insufficient && !answer.reading_fallback && (answer.claims.length ? t("answer") : t("unsupported"))}
      </div>
      {insufficient && <p className="notice" role="status">{labels.insufficient}</p>}
      {(!answer || insufficient) && !(found && insufficient && digest) && eligible.length>0 && eligible.every(s=>!s.text.trim() || s.text.trim()===s.title.trim()) && <small>{{
        en:"Only headlines are available. A supported article needs a quotable passage.",
        it:"Sono disponibili solo i titoli. Serve un passaggio citabile per documentare l’articolo.",
        es:"Solo hay titulares. Para documentar el artículo hace falta un pasaje citable.",
        fr:"Seuls les titres sont disponibles. Il faut un extrait à citer pour étayer l’article.",
        de:"Nur Überschriften verfügbar. Für einen belegten Artikel fehlt eine zitierfähige Passage."
      }[lang]}</small>}
      {waiting && <div role="status" className="studio-info"><progress aria-labelledby={prefix+"answer-progress"}/><span id={prefix+"answer-progress"}>{retrying?{en:"Checking a second provider…",fr:"Consultation d’un second fournisseur…",es:"Consultando un segundo proveedor…",it:"Consulto un secondo fornitore…",de:"Zweiter Anbieter wird abgefragt…"}[lang]:l.loading}</span></div>}
      {early && !waiting && <div role="status">
        <button className="prep" type="button" onClick={()=>{
          pendingFocus.current=document.activeElement;
          closeSources();
          setEarly(undefined);
        }}>{speedCopy[lang].update}</button>
      </div>}
      {answer && (
        <>
          <h3 ref={answerHeading} className="submitted-question" data-article={generated} data-latest={!early && selected === answers.length - 1} tabIndex={-1} id={prefix + "story-answer"}>
            {insufficient ? labels[coverage ?? "limited"] : generated ? [ui.articleTitle, coverage && (coverage==="single" || coverage==="limited" || !answer.claims[0]?.verification) && labels[coverage]].filter(Boolean).join(" · ") :
              answer.reading_fallback || digest ? copy.sourceReading : answers.length===1 ? answer.question : t("answer")+" · "+(selected+1)+"/"+answers.length}
          </h3>
          {!generated && answers.length>1 && <blockquote>{answer.question}</blockquote>}
          {answers.length > 1 && (
            <div className="claim-outline">
              {answers.map((a, i) => (
                <button
                  type="button"
                  key={i}
                  disabled={busy}
                  aria-current={i === selected ? "step" : undefined}
                  onClick={() => { showCitation(undefined); select(i); }}
                >
                  {a.article ? ui.articleTitle : t("answer")+" "+(i + 1)}
                </button>
              ))}
            </div>
          )}
          {!generated && digest}
          {insufficient && reset}
          {!insufficient && !generated && !answer.reading_fallback && !digest && <small>{r("answer")}</small>}
          {answer.claims.length ? (
            <Studio version={event.version} key={early?"preview":selected+"-"+answers.length+"-"+answer.question} claims={answer.claims}
              sources={allSources} lang={lang} busy={busy} toolSlot={toolSlot}
              explain={early || !canAsk ? undefined : text=>suggest(copy.explain+" «"+text+"»")}>
              {(shown,actions)=><>
                <Claims actions={actions} lang={lang} t={t} group="answer-ref" prefix={prefix}
                  claims={shown} sources={allSources} jump={showReport}/>
                {!!sections.length && <div>
                  {sections.map((section,i) => (
                    <details className="reading-section" key={i} data-kind={section.kind}>
                      <summary>{section.title}</summary>
                      <Claims claims={section.claims} lang={lang} t={t} group="answer-ref"
                        prefix={prefix+"section-"+i+"-"} sources={allSources} jump={showReport}/>
                    </details>
                  ))}
                </div>}
              </>}
            </Studio>
          ) : (
            !insufficient && <p role="status">{answer.reading_fallback ? <small>{copy.unverified}</small> : r("insufficient")}</p>
          )}
        </>
      )}
      {!early && answer && !canAsk && !insufficient && <>{!failure && <small>{t("exhausted")}</small>}{reset}</>}
      {!early && canAsk && <details className="ask-question" ref={composer} open={!!unsent}>
        <summary>{ui.ask}</summary>
        {found && !answer && consent}
        {answer && <>
          {consent}
          {!answer.reading_fallback && <small>{copy.memory}</small>}
          {reset}
        </>}
        <form onSubmit={e=>{e.preventDefault();submit(false)}}>
          <div className="question-shortcuts">
            {passage && <button type="button" className="prep" disabled={busy}
              onClick={()=>suggest(copy.explain+" «"+passage+"»")}>{copy.explain}</button>}
            <button type="button" className="prep" disabled={busy} onClick={()=>suggest(answer?copy.gaps:copy.impact)}>
              {answer?copy.gaps:copy.impact}
            </button>
          </div>
        {locator?.isConnected && <button className="passage-locator" type="button" onClick={()=>{
          locator.tabIndex=-1;
          locator.focus({preventScroll:true});
          locator.scrollIntoView({block:"center"});
        }}>← {t("original")}</button>}
        {draft && (
          <button
            className="prep"
            type="button"
            disabled={busy}
            onClick={() => {
              edit(draft);
              locate(undefined);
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
      </details>}
      {!besideArticle && failure?.notice}
      <div ref={drawer} className="reader-sources">
        <SourcesDrawer slot={slot} lang={lang} sources={includeReports ? allSources : []} claims={allClaims} prefix={prefix}
          included={included} tools={setToolSlot}
          fallback={openSources || (answer?.reading_fallback && !digest)} focus={citation}>
          {answer?.background?.length === 0 && !found && <small>{copy.noWeb}</small>}
          {children}
        </SourcesDrawer>
      </div>
    </div>
  );
}

import { discovery } from "./discovery";

type PrimaryStory = Pick<AskProps, "event" | "sourceSlot" | "eventSourcesListed" | "sources" | "jump" | "restore" | "learnKey" | "conversations" | "drafts" | "onClearAnswer">;

export function Discovery({post, available, fallback, privateOnly, primary, children, ...props}: Omit<AskProps, keyof PrimaryStory> & {
  post?: Article;
  primary?: PrimaryStory;
  available: boolean; fallback?:string; privateOnly?:boolean;
}) {
  const {lang, api, busy} = props;
  const prefix = useId() + "-";
  const copy = discovery[lang];
  const [terms, edit] = useState(post?.keywords ?? "");
  const [result, setResult] = useState<Story>();
  const [message, show] = useState("");
  const [manual, setManual] = useState(false);
  const [loading, pending] = useState(false);
  const l=studio[lang];
  const languages={it:"Italiano",en:"English",es:"Español",de:"Deutsch",fr:"Français"};
  const initial=post && Object.hasOwn(languages,post.lang)?post.lang:lang;
  const [locale,choose]=useState<string>(initial);
  const words=terms.match(/[\p{L}\p{N}]+/gu)??[];
  function change(value:string, language=locale){
    edit(value);choose(language);show("");
  }
  const returnButton = useRef<HTMLButtonElement>(null);
  const searchTrigger = useRef<Element | null>(null);
  useLayoutEffect(() => {
    const trigger=searchTrigger.current;
    if (!result || !trigger) return;
    searchTrigger.current=null;
    // The response replaces the disclosure. Keep the keyboard in this
    // story unless the reader has already moved on to another control.
    if (document.activeElement===document.body || document.activeElement===trigger) {
      returnButton.current?.focus({preventScroll:true});
      returnButton.current?.scrollIntoView({block:"start"});
    }
  },[result]);
  async function search(event?:string) {
    searchTrigger.current = document.activeElement?.closest(".story-lookup") ? document.activeElement : null;
    pending(true);
    setManual(!event);
    show("");
    setResult(undefined);
    try {
      const match = await api<Story|null>("research", event ? {event,lang} : {
        terms:terms.trim(), lang, language:locale,
      });
      if (match) {
        setResult(match);
        setManual(false);
      } else show(event ? copy.coverageEmpty : copy.empty);
    } catch(error) {
      show(error instanceof Error && ["unavailable","busy"].includes(error.message)?{
        it:"Ricerca incompleta. Riprova.",es:"Búsqueda incompleta. Inténtalo de nuevo.",en:"Search incomplete. Try again.",fr:"Recherche incomplète. Réessayez.",de:"Suche unvollständig. Bitte erneut versuchen."
      }[lang]:copy.failed);
    } finally {
      pending(false);
    }
  }
  const ui = one[lang];
  const labels = readingLabels[lang];
  const manualSearch = (post || fallback) && (
    <details open={!result && (!!post || manual)} hidden={loading} className="refine-reading">
    <summary>{copy.manual}</summary>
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
    </details>
  );
  const notice = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!fallback || !message || manual || !primary?.sourceSlot) return;
    const details = notice.current?.closest("details");
    if (details?.contains(document.activeElement)) notice.current?.scrollIntoView({block:"nearest"});
  }, [message, manual, fallback, primary?.sourceSlot?.host]);
  const status = <div ref={notice} role="status">{loading ? props.t("loading") : message}</div>;
  const sourceTools = <>{children}{manualSearch}</>;
  const cached = primary?.conversations?.has(JSON.stringify([primary.event.id, primary.event.version]));
  const direct = primary && available && !privateOnly && (!props.exhausted || cached);
  if (!result && direct) return <Ask {...props} {...primary} busy={busy || loading} openSources={manual}>
    {status}{sourceTools}
  </Ask>;
  if (!fallback && !post) return <>{props.failure?.notice}{children}</>;

  const alternate = primary?.event.sources.slice(1).find(r=>!r.social && (lang !== "it" || r.lang === lang)
    && r.text?.trim() && r.text !== r.title);
  const preview = result && (lang !== "it" || (result.display_lang || result.sources[0]?.lang) === lang)
    ? <div className="coverage-preview">
        <small>{result.sources[0]?.outlet}</small>
        <h3 lang={result.display_lang || result.sources[0]?.lang}>{result.title}</h3>
        {result.summary && result.summary_kind !== "metadata" && <p>{result.summary}</p>}
      </div> : null;
  const content = <>
    {status}
    {fallback && message && !loading && <>
      {message===copy.coverageEmpty && alternate && <blockquote lang={alternate.lang}>
        <small>{alternate.outlet} · {alternate.lang.toUpperCase()}</small>
        <p>{alternate.text}</p>
      </blockquote>}
      <button className="prep" disabled={busy} onClick={()=>void search(fallback)}>{props.t("retry")}</button>
    </>}
    {result ? <>
      {primary && <button ref={returnButton} className="prep back-research" disabled={busy} onClick={()=>{
        setResult(undefined);
        requestAnimationFrame(()=>document.getElementById("story-title")?.focus());
      }}>← {labels.back}</button>}
      <Ask {...props} prefix={prefix} event={result} key={result.id}
        conversations={primary?.conversations} preview={preview}
        exhausted={!available || props.exhausted} sources={result.sources} jump={()=>{}}>
        {sourceTools}
      </Ask>
    </> : post ? manualSearch : null}
  </>;
  if (result && !post) return <div className="story-lookup">{content}</div>;
  return <div className={fallback ? "story-lookup" : undefined}>
    {!result && props.failure?.notice}
    {fallback && <details className="search-info">
      <summary aria-label={copy.info} title={copy.info}>ⓘ</summary>
      <small>{privateOnly ? ui.private : ui.free} {ui.terms} Google News · Wikipedia · GOV.UK · Europe PMC</small>
    </details>}
    <details className={"discovery"+(fallback?" one-fallback":"")} open={!!message || undefined} onToggle={e=>{
      if (fallback && e.currentTarget.open && !loading && !result && !message) void search(fallback);
    }}>
      <summary>{fallback ? readingCopy[lang].explore + " · " + ui.online : copy.open}</summary>
      {content}
    </details>
    {fallback && <SourcesDrawer slot={primary?.sourceSlot} lang={lang} sources={[]} claims={[]} prefix={prefix} fallback={manual || (!!message && !primary?.sourceSlot)}>
      {sourceTools}
    </SourcesDrawer>}
  </div>;
}

function Alignment({from,to,text,translated}:{from:string;to:Language;text:string;translated:string}){
  const split=(s:string,locale:string)=>{
    try{return [...new Intl.Segmenter(locale,{granularity:"sentence"}).segment(s)].map(p=>p.segment)}
    catch{return [s]}
  };
  const a=split(text,from),b=split(translated,to);
  if(a.length!==b.length)return <blockquote lang={from} data-passage="original">{text}</blockquote>;
  return <div className="paired-sentences">{a.map((s,i)=><div key={i}>
    <blockquote lang={from} data-passage="original">{s}</blockquote>
    <blockquote lang={to}>{b[i]}</blockquote>
  </div>)}</div>;
}
