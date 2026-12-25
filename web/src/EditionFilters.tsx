import { useRef, useState } from "react";
import { ChevronDown, Clock3, X } from "lucide-react";
import { type Language, type Story } from "./data";
import { type Profile, lastRead, followsThread, bookmarked } from "./profile";
import { translate } from "./i18n";
import { editionCopy } from "./editionCopy";
import {
  choiceCounts, estimatedSeconds, initialRefinements, refinementCount, type Refinements,
} from "./editionFilter";
import "./editionFilters.css";

export function EditionFilters({ lang, stories, topics, count, value, change, multiple, clearMultiple, children, failures }: {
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
  const [open, expand] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const active = refinementCount(value) + Number(!!multiple);
  const flags = ["unread", "saved", "followed", "updated", "short", "corrections"] as const;
  function display(field: "topic" | "language", key: string) {
    return field === "topic" ? topics.get(key) || key : key.toUpperCase();
  }
  const applied = [
    ...flags.filter(field => value[field]).map(field => ({label: t(field), remove: () => change({...value, [field]: false})})),
    ...(["topic", "language"] as const).filter(field => value[field]).map(field => ({
      label: display(field, value[field]),
      remove: () => change({...value, [field]: ""}),
    })),
    ...(multiple ? [{label: multiple, remove: clearMultiple}] : []),
    ...(value.sort === "default" ? [] : [{label: t(value.sort), remove: () => change({...value, sort: "default"})}]),
  ];
  function options(field: "topic" | "language") {
    const counts = choiceCounts(stories, field);
    if (value[field] && !counts.has(value[field])) counts.set(value[field], 0);
    const all = [...counts.keys()].sort((a,b) => display(field, a).localeCompare(display(field, b), lang));
    return (
      <label>{t(field)}
        <select value={value[field]} onChange={e => change({ ...value, [field]: e.target.value })}>
          <option value="">{t("all")}</option>
          {all.map(v => <option key={v} value={v}>{display(field, v)} · {counts.get(v)}</option>)}
        </select>
      </label>
    );
  }
  return (
    <div className="edition-filters">
      <div>
        <button ref={toggle} type="button" aria-expanded={open} onClick={() => expand(!open)}>
          {t("refine")} <ChevronDown size={16} aria-hidden />
        </button>
        <small aria-live="polite">{t("results")} · {count}</small>
        {!!failures && <small>{translate(lang)("partialFeeds")} · {failures}</small>}
        {!!active && <small>{t("active")} · {active}</small>}
      </div>
      {open && <>
        <div>
          {flags.map(field =>
            <button type="button" key={field} aria-pressed={value[field]}
              onClick={() => change({ ...value, [field]: !value[field] })}>
              {value[field] && <span aria-hidden>✓ </span>}{t(field)}
            </button>
          )}
        </div>
        <div className="edition-pickers">
          {options("topic")}
          {options("language")}
          <label>{t("sort")}
            <select value={value.sort} onChange={e => change({ ...value, sort: e.target.value as Refinements["sort"] })}>
              {(["default", "newest", "shortest"] as const).map(v =>
                <option key={v} value={v}>{t(v)}</option>)}
            </select>
          </label>
        </div>
        {children}
        <button className="apply-filters" onClick={() => { expand(false); toggle.current?.focus(); }}>
          {t("show")} · {count}
        </button>
      </>}
      {!!active && <div>
        {!open && applied.map(({label, remove}, i) =>
          <button className="filter-chip" key={i} onClick={() => { remove(); toggle.current?.focus(); }}>
            {label} <X size={14} aria-hidden />
            <span className="visually-hidden">{t("reset")}</span>
          </button>)}
        {!count && <span>{t("empty")}</span>}
        <button type="button" onClick={() => {
          clearMultiple();
          change(initialRefinements);
          toggle.current?.focus();
        }}>{t("reset")}</button>
      </div>}
    </div>
  );
}

export function CardStatus({ lang, story, profile }: {
  lang: Language; story: Story; profile: Profile;
}) {
  const t = editionCopy(lang);
  const read = lastRead(profile, story);
  const flags = [
    bookmarked(profile, story) && t("saved"),
    followsThread(profile, story) && t("followed"),
    read && t(read.version === story.version ? "read" : "updated"),
  ].filter(Boolean);
  return (
    <span className="card-status">
      <Clock3 size={13} aria-hidden /> ≈ {Math.ceil(estimatedSeconds(story) / 60)} min
      {!!flags.length && <span>{flags.join(" · ")}</span>}
    </span>
  );
}
