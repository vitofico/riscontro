import {
  type Article,
  headlineOnly,
  international,
  leadSource,
  originCount,
  storyDay,
  type Edition,
  type Language,
  type Story,
} from "./data";
import { translate, type Label } from "./i18n";

export function CardFacts({ story, lang }: { story: Story; lang: Language }) {
  const t = translate(lang);
  const count = originCount(story);
  return (
    <>
      {count === 0
        ? t(
            story.sources.every((s) => s.primary)
              ? "institutionsOnly"
              : "unknownOrigin",
          )
        : count === 1
          ? t("oneOrigin")
          : count + " " + t("origins")}
      {" · "}
      {[...new Set(story.sources.map((s) => s.lang.toUpperCase()))].join(" / ")}
      {headlineOnly(story) && " · " + t("titleOnly")}
      {leadSource(story)?.format === "video" && " · " + t("clip")}
    </>
  );
}

export function countryName(story: Story, lang: Language) {
  return translate(lang)(
    story.country === "WORLD" && !international(story)
      ? "missingArea"
      : story.country,
  );
}

export function linkLabel(story: Story, id: string, lang: Language) {
  const link = story.links?.find((l) => l.id === id);
  if (!link) return "";
  const kinds = new Map<string, Label>([
    ["background", "backstory"],
    ["follow-up", "laterLink"],
    ["reaction", "reactionLink"],
  ]);
  const reasons = new Map<string, Label>([
    ["budget", "budgetLink"],
    ["decree", "decreeLink"],
    ["membership", "membershipLink"],
    ["truce", "truceLink"],
    ["visit", "visitLink"],
    ["walkout", "walkoutLink"],
    ["policy", "policyLink"],
  ]);
  const reason = reasons.get(link.reason);
  const t = translate(lang);
  return (
    t(kinds.get(link.kind) ?? "relatedLink") + (reason ? " · " + t(reason) : "")
  );
}

export function CoverageNote({
  edition,
  lang,
  day,
}: {
  edition: Edition;
  lang: Language;
  day: string;
}) {
  const t = translate(lang);
  const today = edition.events.filter((e) => storyDay(e) === day);
  const count = (test: (s: Story) => boolean) => today.filter(test).length;
  const feeds = edition.usage?.feeds ?? [];
  const failed = feeds.filter(
    (f) => !["ok", "empty", "unchanged", "stale"].includes(f.status),
  );
  const times = feeds
    .map((f) => Date.parse(f.snapshotAt ?? f.lastSuccess ?? ""))
    .filter(Number.isFinite);
  return (
    <details className="daily-coverage">
      <summary>
        {t("coverageNote")} · {today.length} {t("pieces")} ·{" "}
        {count((e) => originCount(e) > 1)} {t("coverageRate")}
        {failed.length > 0 && " · " + t("partialFeeds") + " " + failed.length}
      </summary>
      <p>
        {t("oneOrigin")} · {count((e) => originCount(e) === 1)} ·
        {t("titleOnly")} · {count(headlineOnly)} · {t("institution")} ·{" "}
        {count((e) => e.sources.some((s) => s.primary))}
      </p>
      <small>
        {t("editionNote")}{" "}
        {times.length > 0 &&
          t("snapshotTime") +
            " · " +
            new Date(Math.max(...times)).toLocaleString(lang)}
      </small>
      {feeds.length > 0 && (
        <ul>
          {feeds.map((f, i) => (
            <li key={i}>
              {f.outlet} · {f.lang.toUpperCase()} · {f.accepted} {t("accepted")}{" "}
              · {f.today} {t("today")} (UTC)
              {["stale", "empty"].includes(f.status) && " · " + t("emptyPoll")}
              {failed.includes(f) &&
                " · " + t("feedFailure") + " (" + f.status + ")"}
              {f.capped && " · " + t("capped")}
            </li>
          ))}
        </ul>
      )}
    </details>
  );
}

export function EvidenceMap({
  story,
  lang,
  jump,
  sources,
}: {
  story: Story;
  lang: Language;
  jump: (id: string) => void;
  sources: Article[];
}) {
  const t = translate(lang);
  return (
    <details className="lens">
      <summary>{t("sourceMap")}</summary>
      <p>{t("silence")}</p>
      {story.claims.map((claim, i) => (
        <div key={i}>
          <strong>{claim.text}</strong>
          {sources
            .filter((s) => claim.sources.includes(s.id))
            .map((s) => (
              <button key={s.id} onClick={() => jump(s.id)}>
                <b>
                  {s.outlet} · {s.lang.toUpperCase()}
                  {s.primary && " · " + t("institution")}
                </b>
                <span lang={s.lang}>{s.text || s.title}</span>
              </button>
            ))}
        </div>
      ))}
    </details>
  );
}

export function EvidenceChange({
  story,
  old,
  lang,
}: {
  story: Story;
  old: Story;
  lang: Language;
}) {
  const t = translate(lang);
  const changes = story.sources.flatMap((s) => {
    const previous = old.sources.find(
      (r) => r.id === s.id && r.lang === s.lang,
    );
    return previous && previous.title !== s.title ? [{ previous, s }] : [];
  });
  if (!changes.length) return null;
  return (
    <details className="lens">
      <summary>{t("updatedSource")}</summary>
      {changes.map(({ previous, s }) => (
        <div key={s.id}>
          <b>{s.outlet}</b>
          <p>
            {t("beforeUpdate")} · <span lang={s.lang}>{previous.title}</span>
          </p>
          <p>
            {t("actualUpdate")} · <span lang={s.lang}>{s.title}</span>
          </p>
        </div>
      ))}
    </details>
  );
}
