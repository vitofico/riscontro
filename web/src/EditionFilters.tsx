import { useRef, useState } from "react";
import { ChevronDown, Clock3 } from "lucide-react";
import { type Language, type Story } from "./data";
import { type Profile, lastRead, followsThread, bookmarked } from "./profile";
import { editionCopy } from "./editionCopy";
import {
  estimatedSeconds, initialRefinements, refinementCount, type Refinements,
} from "./editionFilter";
import "./editionFilters.css";

export function EditionFilters({ lang, stories, count, value, change }: {
  lang: Language;
  stories: Story[];
  count: number;
  value: Refinements;
  change: (next: Refinements) => void;
}) {
  const t = editionCopy(lang);
  const [open, expand] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const active = refinementCount(value);
  function options(field: "topic" | "language") {
    const values = field === "topic" ? stories.map(s => s.topic) :
      stories.flatMap(s => s.sources.filter(r => !r.social).map(r => r.lang));
    // Keep an active selection removable when another filter narrows the options.
    const all = [...new Set([...values, value[field]])].filter(Boolean).sort((a,b) => a.localeCompare(b, lang));
    return (
      <label>{t(field)}
        <select value={value[field]} onChange={e => change({ ...value, [field]: e.target.value })}>
          <option value="">{t("all")}</option>
          {all.map(v => <option key={v} value={v}>{field === "language" ? v.toUpperCase() : v}</option>)}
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
        <small>{t("results")} · {count}</small>
        {!!active && <small>{t("active")} · {active}</small>}
      </div>
      {open && <>
        <div>
          {(["unread", "saved", "followed"] as const).map(field =>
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
      </>}
      {!!active && <div>
        {!count && !!stories.length && <span>{t("empty")}</span>}
        <button type="button" onClick={() => {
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
