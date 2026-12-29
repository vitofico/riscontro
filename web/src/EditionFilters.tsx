import { unfinished } from "./progress";
import { X } from "lucide-react";
import { dateLabel, type Language, type Story } from "./data";
import { type Profile, lastRead, followsThread, followEnd, bookmarked } from "./profile";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import {
  choiceCounts, isSector, initialRefinements, refinementCount, type Refinements,
} from "./editionFilter";
import "./editionFilters.css";

export function EditionFilters({ open, close, lang, stories, topics, count, value, change, multiple, clearMultiple, children, failures }: {
  open: boolean;
  close: () => void;
  children?: React.ReactNode;
  multiple: string;
  clearMultiple: () => void;
  failures: number;
  lang: Language;
  stories: Story[];
  topics: Map<string, string>;
  count: number;
  value: Refinements;
  change: (next: Refinements) => void;
}) {
  const t = editionCopy(lang);
  const active = refinementCount(value) + Number(!!multiple);
  const flags = ["unread", "saved", "followed", "updated", "short", "corrections","primary","multilingual"] as const;
  function display(field: "topic" | "language", key: string) {
    return field === "topic" ? topics.get(key) || key : key.toUpperCase();
  }
  const flagLabel=(field:typeof flags[number])=>field==="short"?t(field).replace("1",String(value.minutes)):t(field);
  const applied = [
    ...value.extraTopics.map(topic=>({label:display("topic",topic),remove:()=>change({...value,extraTopics:value.extraTopics.filter(t=>t!==topic)})})),
    ...flags.filter(field => value[field]).map(field => ({label: flagLabel(field), remove: () => change({...value, [field]: false})})),
    ...(["topic", "language"] as const).filter(field => value[field]).map(field => ({
      label: display(field, value[field]),
      remove: () => change({...value, [field]: ""}),
    })),
    ...(multiple ? [{label: multiple, remove: clearMultiple}] : []),
    ...(value.sort === "default" ? [] : [{label: t(value.sort), remove: () => change({...value, sort: "default"})}]),
  ];
  function options(field: "topic" | "language", sector = false) {
    const counts = choiceCounts(stories, field);
    const selected = field === "topic" && isSector(value.topic) && !sector ? "Markets" : value[field];
    if (selected && !counts.has(selected)) counts.set(selected, 0);
    const all = [...counts.keys()].filter(k => field !== "topic" || isSector(k) === sector).sort((a,b) => display(field, a).localeCompare(display(field, b), lang));
    return (
      <label>{t(sector ? "marketSector" : field)}
        <select value={selected} onChange={e => change({ ...value, [field]: e.target.value, extraTopics:field==="topic"?value.extraTopics.filter(t=>t!==e.target.value):value.extraTopics })}>
          <option value={sector ? "Markets" : ""}>{t("all")}</option>
          {all.map(v => <option key={v} value={v}>{display(field, v)} · {counts.get(v)}</option>)}
        </select>
      </label>
    );
  }
  if (!open && !active && !failures) return null;
  return (
    <div className="edition-filters">
      <div>
        <small aria-live="polite">{t("results")} · {count}</small>
        {!!failures && <small>{translate(lang)("partialFeeds")} · {failures}</small>}
        {!!active && <small>{t("active")} · {active}</small>}
      </div>
      {open && <>
        <div>
          {flags.map(field =>
            <button type="button" key={field} aria-pressed={value[field]}
              onClick={() => change({ ...value, [field]: !value[field] })}>
              {value[field] && <span aria-hidden>✓ </span>}{flagLabel(field)}
            </button>
          )}
        </div>
        <div className="edition-pickers">
          {options("topic")}
          {value.short && <label>{t("short").replace("1",String(value.minutes))}
            <select value={value.minutes} onChange={e=>change({...value,minutes:Number(e.target.value)})}>
              {[1,2,3,5,10].map(n=><option key={n} value={n}>{n} min</option>)}
            </select></label>}
          {(value.topic === "Markets" || isSector(value.topic)) && options("topic", true)}
          {options("language")}
          <label>{t("sort")}
            <select value={value.sort} onChange={e => change({ ...value, sort: e.target.value as Refinements["sort"] })}>
              {(["default", "newest", "shortest"] as const).map(v =>
                <option key={v} value={v}>{t(v)}</option>)}
            </select>
          </label>
        </div>
        {topics.size>1 && <details><summary>{t("otherTopics")}</summary>
          {[...topics].filter(([key])=>key!==value.topic).map(([key,title])=>
            <label key={key}><input type="checkbox" checked={value.extraTopics.includes(key)}
              onChange={e=>change({...value,extraTopics:e.target.checked?[...value.extraTopics,key]:value.extraTopics.filter(t=>t!==key)})}/>{title} </label>)}
        </details>}
        {children}
        <button className="apply-filters" onClick={() => { close(); }}>
          {t("show")} · {count}
        </button>
      </>}
      {!!active && <div>
        {!open && applied.map(({label, remove}, i) =>
          <button className="filter-chip" key={i} onClick={() => { remove(); close(); }}>
            {label} <X size={14} aria-hidden />
            <span className="visually-hidden">{t("reset")}</span>
          </button>)}
        {!count && <span>{t("empty")}</span>}
        <button type="button" onClick={() => {
          clearMultiple();
          change(initialRefinements);
          close();
        }}>{t("reset")}</button>
      </div>}
    </div>
  );
}

export function readingState(profile: Profile, story: Story) {
  if (unfinished(profile, story)) return "resume";
  const cursor = lastRead(profile, story);
  if (!cursor) return;
  return cursor.version === (story.read_version ?? story.version) ? "read" : "updated";
}

export function ReadCheck({ lang }: { lang: Language }) {
  return (
    <span className="read-check">
      <span aria-hidden="true">✓</span> {editionCopy(lang)("read")}
    </span>
  );
}

export function CardStatus({ lang, story, profile, state, reader }: {
  lang: Language; story: Story; profile: Profile;
  state: ReturnType<typeof readingState>; reader?: boolean;
}) {
  const t = editionCopy(lang);
  const ended = followEnd(profile, story);
  const flags = [
    bookmarked(profile, story) && t("saved"),
    ended ? !reader && t("followEnded") + " " + dateLabel(ended, lang)
      : followsThread(profile, story) && t("followed"),
    state && state !== "read" && t(state),
  ].filter(Boolean);
  const showCheck = reader && state === "read";
  if (!showCheck && !flags.length) return null;
  return (
    <span className="card-status">
      {showCheck && <ReadCheck lang={lang} />}
      {showCheck && flags.length > 0 && " · "}
      {flags.join(" · ")}
    </span>
  );
}
