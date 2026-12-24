import { useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  ArrowLeft,
  Download,
  ListFilter,
  BookOpen,
  Bookmark,
  Bell,
  Link2,
  RotateCw,
  Search,
  Clock3,
  Globe2,
  History,
  LoaderCircle,
  Newspaper,
  Scale,
  SlidersHorizontal,
  Sparkles,
  X,
} from "lucide-react";
import "@fontsource-variable/newsreader";
import "@fontsource-variable/dm-sans";
import {
  CardFacts,
  CoverageNote,
  EvidenceMap,
  EvidenceChange,
  countryName,
  linkLabel,
} from "./evidence";
import { ReferenceDirectory } from "./ReferenceDirectory";
import { Claims, Ask, Evidence } from "./Reader";
import { AppearanceControl } from "./AppearanceControl";
import { EvidenceLens, Evolution, FrontPage } from "./FrontPage";
import {
  fit,
  selectWindow,
  type Minutes,
  type Window as DeskWindow,
} from "./desk";
import { briefing, development } from "./briefing";
import { Headlines, ReasonPanel, Usage, SourcePanel } from "./BriefingTools";
import { downloadSaved } from "./offline";
import {
  useProfile,
  rank,
  search,
  toggle,
  updated,
  follows,
  followsThread,
  threadIds,
  bookmarked,
  toggleSaved,
  storyIds,
  lastRead,
  useImpressions,
  useReading,
  type Scope,
} from "./profile";
import { Artwork, Print } from "./Artwork";
import {
  date,
  calendarDay,
  published,
  preview,
  storyDay,
  sensitive,
  filterStories,
  originCount,
  timeline,
  type Budget,
  type Claim,
  type Edition,
  type Language,
  type Story,
} from "./data";
import { translate, type Label } from "./i18n";
import "./style.css";
import "./briefing.css";
import { AccountButton, AuthGate, type Access } from "./Auth";
import { WatchSettings, AskEdition } from "./coverageTools";
import { watched, matchWatches } from "./watch";
import { authText } from "./authCopy";
import {
  followRules,
  importedProfile,
  isLanguage,
  local,
  useSync,
} from "./sync";

const tabs = { compare: Scale, sources: BookOpen, history: History };
const scopes: Scope[] = [
  "all",
  "discover",
  "saved",
  "briefing",
  "following",
  "updates",
  "recent",
];
const linkId = () => new URLSearchParams(location.search).get("story") || "";
if (import.meta.env.PROD && "serviceWorker" in navigator)
  navigator.serviceWorker.register("/sw.js").catch(() => {});
const countries = ["all", "IT", "ES", "EU", "WORLD"] as const;
const languages = { it: "Italiano", es: "Español", en: "English" };
function App({ access }: { access: Access }) {
  const { account, api } = access;
  const saved = account
    ? (account.initial.profile?.language ?? local("riscontro.login.language"))
    : local("language");
  const [lang, setLang] = useState<Language>(isLanguage(saved) ? saved : "it");
  const a = authText(lang);
  const t = translate(lang);
  const [edition, setEdition] = useState<Edition>();
  const [prior, setPrior] = useState<Map<string, Story>>(new Map());
  const [country, setCountry] = useState<(typeof countries)[number]>("all");
  const [selected, select] = useState(linkId);
  const [manage, setManage] = useState(false);
  const [detail, showDetail] = useState(!!linkId());
  const returnAnchor = useRef<string>("");
  const [tab, setTab] = useState<keyof typeof tabs>("compare");
  const [citation, cite] = useState("");
  const [prepared, setPrepared] = useState(false);
  const [error, setError] = useState<Label>();
  const [busy, setBusy] = useState(false);
  const [token, setToken] = useState("");
  const modal = useRef<HTMLDialogElement>(null);
  const pane = useRef<HTMLElement>(null);
  const budget = edition?.budget;
  const events = edition?.events ?? [];

  const {
    profile,
    snapshot,
    rerank,
    setProfile,
    patch,
    forget,
    open,
    engage,
    original,
    pass,
  } = useProfile(account);
  const sync = useSync(account, profile, lang, (next) => {
    patch({
      ...next,
      rules: next.rules,
      signals:
        !Object.keys(next.read).length && Object.keys(profile.read).length
          ? {}
          : profile.signals,
    });
    if (lang !== next.language) {
      setEdition(undefined);
      setLang(next.language);
    }
  });
  const [guest, setGuest] = useState(() =>
    access.session.user?.owner ? importedProfile() : null,
  );
  function importPrevious() {
    if (!guest || !access.session.user?.owner) return;
    const combine = (x: string[], y: string[]) => [...new Set([...x, ...y])];
    patch({
      saved: combine(profile.saved, guest.saved),
      following: combine(profile.following, guest.following),
      rules: { ...guest.rules, ...profile.rules },
      watch: watched(combine(profile.watch, guest.watch)),
      pins: combine(profile.pins, guest.pins),
      read: { ...guest.read, ...profile.read },
    });
    setGuest(null);
  }
  const [scope, setScope] = useState<Scope>("all");
  const [query, setQuery] = useState("");
  const [unsupported, markUnsupported] = useState("");
  const [copied, markCopied] = useState("");
  const [copySequence, countCopies] = useState(0);
  const [acceptedLimit, showLimit] = useState<number>();
  const [announcement, announce] = useState("");
  const [settingNotice, settingMessage] = useState("");
  const [anchor, setAnchor] = useState("");
  const [needsCredential, promptCredential] = useState(false);
  const [previous, setPrevious] = useState<
    (typeof profile.read)[string] | undefined
  >(profile.read[linkId()]);
  const [day, setDay] = useState(() => calendarDay(Date.now()));
  useEffect(() => {
    function refreshDay() {
      setDay(calendarDay(Date.now()));
    }
    const timer = window.setInterval(refreshDay, 30000);
    window.addEventListener("focus", refreshDay);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", refreshDay);
    };
  }, []);
  const { ordered, reasons } = useMemo(
    () => rank(edition?.live ? events : [], snapshot),
    [edition?.live, events, snapshot, day],
  );
  const discoveries = useMemo(() => {
    if (scope !== "discover") return new Set<string>();
    const discovered = profile.chronological
      ? rank(events, { ...snapshot, chronological: false }).reasons
      : reasons;
    return new Set(
      [...discovered].filter(([, r]) => r === "discover").map(([id]) => id),
    );
  }, [scope, profile.chronological, events, snapshot, reasons, day]);
  const [windowMode, setWindowMode] = useState<DeskWindow>("today");
  const [minutes, setMinutes] = useState<Minutes>(5);
  const mode =
    profile.paused && (windowMode === "blind" || windowMode === "catchUp")
      ? "today"
      : windowMode;
  // Apply the active filters before selecting the time-limited briefing.
  const candidates =
    scope === "briefing"
      ? selectWindow(events, snapshot, mode)
      : edition?.live
        ? ordered
        : events;
  const filtered = search(
    filterStories(candidates, country),
    scope,
    query,
    profile,
    discoveries,
  );
  const daily =
    scope === "briefing" ? briefing(filtered, snapshot, minutes) : null;
  const feed = daily ? fit(daily.stories, minutes) : filtered;
  const story = detail
    ? events.find((e) => storyIds(e).includes(selected))
    : feed[0];
  const match = story && matchWatches(profile.watch, story).join(" · ");
  const missing = detail && edition && !story;
  const listLabel = t(scope === "all" ? "edition" : scope);
  useEffect(() => {
    document.title =
      (detail && story ? story.title : listLabel) + " · Riscontro";
  }, [detail, story?.title, listLabel]);
  useEffect(() => {
    if (!edition) {
      announce(error ? "" : t("loading"));
      return;
    }
    const timer = window.setTimeout(() => {
      announce(
        [t(country), listLabel, query, t("matchesCount") + " " + feed.length]
          .filter(Boolean)
          .join(" · "),
      );
    }, 300);
    return () => clearTimeout(timer);
  }, [!!edition, lang, scope, country, query, feed.length, error]);
  useEffect(() => {
    if (!copied) return;
    const timeout = window.setTimeout(() => markCopied(""), 3000);
    return () => clearTimeout(timeout);
  }, [copied, copySequence]);
  useEffect(() => {
    if (acceptedLimit === undefined) return;
    const timeout = window.setTimeout(() => showLimit(undefined), 5000);
    return () => clearTimeout(timeout);
  }, [acceptedLimit]);
  const live = !!edition?.live;
  const needsToken = !!edition?.route && !edition.managed;
  const noAI = live && !edition?.route;
  const refs = story
    ? [
        ...story.sources,
        ...timeline(events, story)
          .filter((e) => e.id !== story.id)
          .flatMap((e) => e.sources),
      ]
    : [];
  const earlier = detail ? previous : story && lastRead(profile, story);
  const newer =
    earlier &&
    story &&
    story.sources.filter((s) => !earlier.ids.includes(s.id));
  const prepIds = feed
    .filter(
      (e) => originCount(e) >= 2 && (scope !== "all" || storyDay(e) === day),
    )
    .slice(0, 5)
    .map((e) => e.id);
  const followedId =
    story && threadIds(story).find((id) => profile.following.includes(id));
  const rule = followedId ? profile.rules?.[followedId] : undefined;
  const textSource = story?.sources.find(
    (s) => s.format === "article" && !s.social,
  );
  function changeRule(changes: { until?: string; confirm?: boolean }) {
    if (!followedId) return;
    patch({
      rules: followRules(profile.following, {
        ...profile.rules,
        [followedId]: { ...rule, ...changes },
      }),
    });
  }
  const subduedPreview =
    live && !detail && profile.soften && story && sensitive(story);
  const thread = story ? timeline(events, story) : [];
  const before =
    story &&
    thread
      .filter(
        (e) =>
          published(e) < published(story) ||
          story.links?.some(
            (l) =>
              l.id === e.id &&
              l.kind === "background" &&
              published(e) === published(story),
          ),
      )
      .at(-1);
  const after =
    story &&
    thread.find(
      (e) =>
        published(e) > published(story) ||
        story.links?.some(
          (l) =>
            l.id === e.id &&
            l.kind === "follow-up" &&
            published(e) === published(story),
        ),
    );
  const toPrepare = live
    ? events.filter((e) => prepIds.includes(e.id))
    : events.slice(0, 3);
  useImpressions(feed, pass, daily && !detail ? "front" : "list");
  useReading(detail && !missing && !profile.paused ? story : undefined, engage);
  function allowed() {
    if (needsToken && !token) {
      promptCredential(true);
      modal.current?.showModal();
      requestAnimationFrame(() =>
        modal.current?.querySelector<HTMLInputElement>("[name=token]")?.focus(),
      );
      return false;
    }
    return true;
  }
  function clear() {
    if (linkId()) history.replaceState(null, "", "/");
    rerank();
    showDetail(false);
    select("");
    setTab("compare");
    cite("");
    markCopied("");
  }
  function focusArticle() {
    requestAnimationFrame(() => {
      const heading = document.getElementById("story-title");
      if (!heading) return;
      heading.focus({ preventScroll: true });
      pane.current?.scrollIntoView({ block: "start" });
      if (heading.getBoundingClientRect().top >= window.innerHeight)
        heading.scrollIntoView({ block: "start" });
    });
  }
  function focusCard() {
    requestAnimationFrame(() => {
      const card = document.querySelector<HTMLElement>(
        '[data-story="' + CSS.escape(returnAnchor.current) + '"]',
      );
      const target = card || document.getElementById("collection-title");
      target?.focus({ preventScroll: true });
      target?.scrollIntoView({ block: "center" });
    });
  }
  function jump(id: string, from = "") {
    setAnchor(from);
    cite(id);
    setTab("sources");
    if (story) engage(story, 0.25);
    requestAnimationFrame(() => document.getElementById("evidence")?.focus());
  }
  useEffect(() => {
    function back() {
      select(linkId());
      showDetail(!!linkId());
      const state = history.state;
      const view = state?.view;
      setTab(view === "history" || view === "sources" ? view : "compare");
      cite(state?.citation ?? "");
      setAnchor(state?.anchor ?? "");
      markCopied("");
      setPrevious(profile.read[linkId()]);
      if (linkId()) {
        focusArticle();
        if (state?.citation)
          requestAnimationFrame(() =>
            document.getElementById("evidence")?.focus(),
          );
      } else {
        rerank();
        focusCard();
      }
    }
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  }, [profile.read]);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError(undefined);
    setPrepared(false);
    try {
      await action();
    } catch (e) {
      if (edition && !modal.current?.open) {
        try {
          setEdition(await api<Edition>("edition?lang=" + lang));
        } catch {
          /* Keep the last edition offline. */
        }
      }
      const code = e instanceof Error ? e.message : "error";
      setError(
        code === "token" && edition?.managed
          ? "managedError"
          : code === "token" ||
              code === "exhausted" ||
              code === "stale" ||
              code === "busy"
            ? code
            : "error",
      );
    } finally {
      setBusy(false);
    }
  }
  function load() {
    document.documentElement.lang = lang;
    try {
      if (!account) localStorage.setItem("language", lang);
    } catch {
      /* session only */
    }
    run(async () => {
      const result = await api<Edition>("edition?lang=" + lang);
      if (edition?.live) {
        const previous = new Map(edition.events.map((e) => [e.id, e]));
        const changes = new Map<string, Story>();
        for (const e of result.events) {
          const old = previous.get(e.id);
          // Keep the previous headline only in the open reader. Never show
          // evidence removed by a source preference change.
          if (
            old &&
            old.version !== e.version &&
            old.sources.every((s) => e.sources.some((c) => c.id === s.id))
          )
            changes.set(e.id, old);
        }
        setPrior(changes);
      } else setPrior(new Map());
      if (result.live && !profile.initialized)
        patch({
          initialized: true,
          pins: profile.pins.length
            ? profile.pins
            : (result.defaultCountries ?? []),
        });
      else rerank();
      setEdition(result);
      const linked = result.events.find((e) => storyIds(e).includes(linkId()));
      if (linked && lastRead(profile, linked)?.version !== linked.version)
        open(linked);
      if (
        !result.live &&
        !result.route &&
        result.budget.automatic &&
        result.budget.limit &&
        !result.events.some((e) => e.claims.length)
      ) {
        setEdition(await api<Edition>("prepare", { lang }));
      }
    });
  }
  useEffect(load, [lang]);
  useEffect(() => {
    if (!busy && edition?.live && !edition.events.length) {
      const timer = window.setTimeout(load, 15000);
      return () => clearTimeout(timer);
    }
  }, [edition, busy]);
  function choose(id: string) {
    const item = events.find((e) => e.id === id);
    if (!item) return;
    if (detail && item.id === story?.id) {
      focusArticle();
      return;
    }
    if (!detail) returnAnchor.current = id;
    setPrevious(lastRead(profile, item));
    open(item);
    markCopied("");
    if (linkId() !== id) {
      const depth = detail ? history.state?.listDepth : 0;
      history.replaceState(
        { ...history.state, view: tab, citation, anchor },
        "",
      );
      history.pushState(
        { listDepth: depth == null ? undefined : depth + 1 },
        "",
        "/?story=" + encodeURIComponent(id),
      );
    }
    select(id);
    showDetail(true);
    setTab("compare");
    cite("");
    if (!busy) setError(undefined);
    setPrepared(false);
    focusArticle();
  }
  async function saveSources(muted: string[]) {
    setPrior(new Map());
    await api("me/sources", { muted });
    clear();
    setPrepared(false);
    setError(undefined);
    markUnsupported("");
    // Never leave stale excluded headlines on screen after a successful write.
    setManage(false);
    setBusy(true);
    setEdition(undefined);
    try {
      setEdition(await api<Edition>("edition?lang=" + lang));
    } catch {
      setError("error");
    } finally {
      setBusy(false);
    }
  }
  function prepare() {
    if (!allowed()) return;
    run(async () => {
      setEdition(
        await api<Edition>("prepare", {
          lang,
          ids: live ? prepIds : undefined,
          versions: live
            ? Object.fromEntries(
                toPrepare.map(({ id, version }) => [id, version]),
              )
            : undefined,
          token: needsToken ? token : undefined,
        }),
      );
      setPrepared(true);
    });
  }
  function generate(event: Story) {
    if (!allowed()) return;
    run(async () => {
      const result = await api<{ claims: Claim[]; budget: Budget }>(
        "events/" + encodeURIComponent(event.id) + "/syntheses",
        { lang, version: event.version, token: needsToken ? token : undefined },
      );
      markUnsupported(result.claims.length ? "" : event.id);
      setEdition(
        (old) =>
          old && {
            ...old,
            budget: result.budget,
            events: old.events.map((e) =>
              e.id === event.id ? { ...e, claims: result.claims } : e,
            ),
          },
      );
    });
  }
  const CollectionHeading = detail ? "h2" : "h1";
  const alert = prepared ? (
    <p className="notice" role="status">
      {t("done")} {toPrepare.filter((e) => e.claims.length).length} /{" "}
      {toPrepare.length}
    </p>
  ) : (
    error && (
      <p className="alert" role="alert">
        {t(error)}
      </p>
    )
  );
  const prepareAction = !noAI && toPrepare.length > 0 && (
    <div className="prep-tools">
      <button
        className="prep"
        disabled={busy}
        aria-describedby="prep-guidance"
        title={t("prepNote")}
        onClick={prepare}
      >
        {busy ? (
          <LoaderCircle className="spin" size={15} />
        ) : (
          <Sparkles size={15} />
        )}
        {t("ready")}
      </button>
      <details>
        <summary>{t("howPrep")}</summary>
        <small id="prep-guidance">{t("prepNote")}</small>
      </details>
    </div>
  );
  return (
    <>
      <a
        className="skip-reader"
        href="#reading"
        onClick={(event) => {
          event.preventDefault();
          const target =
            document.getElementById(
              detail && story ? "story-title" : "collection-title",
            ) || document.getElementById("reading");
          target?.focus();
          target?.scrollIntoView({ block: "start" });
        }}
      >
        {t("skipReader")}
      </a>
      <div className="visually-hidden" role="status" aria-atomic="true">
        {announcement}
      </div>
      <div className="visually-hidden" role="status">
        {copied && story?.id === copied && (
          <span key={copySequence}>{t("copied")}</span>
        )}
      </div>
      <header>
        <div className="bar wrap">
          <a className="brand" href="/">
            <img src="/mark.svg" alt="" />
            Riscontro
          </a>
          <div className="tools">
            <label>
              <Globe2 size={16} />
              <select
                aria-label={t("language")}
                value={lang}
                disabled={busy}
                onChange={(e) => {
                  if (e.target.value === lang) return;
                  modal.current?.close();
                  markUnsupported("");
                  setEdition(undefined);
                  setLang(e.target.value as Language);
                }}
              >
                {Object.entries(languages).map(([id, name]) => (
                  <option key={id} value={id}>
                    {name}
                  </option>
                ))}
              </select>
            </label>
            <AppearanceControl lang={lang} />
            <button
              className="budget-open"
              title={t("ai")}
              aria-label={t("ai")}
              aria-describedby={budget ? "budget-count" : undefined}
              disabled={busy || !budget}
              onClick={() => modal.current?.showModal()}
            >
              <SlidersHorizontal size={17} />
              <span>{t("ai")}</span>
              {budget && (
                <b id="budget-count">
                  {budget.spent}/{budget.limit}
                  <span className="visually-hidden">
                    {budget.limit ? t("limit") : t("noAllowance")}
                  </span>
                </b>
              )}
            </button>
            {account && (
              <AccountButton
                lang={lang}
                access={access}
                syncing={sync.syncing}
                failed={sync.failed}
                importData={guest ? importPrevious : undefined}
              />
            )}
          </div>
        </div>
        <nav className="wrap" aria-label={t("areas")}>
          {countries.map((c) => (
            <button
              key={c}
              aria-pressed={country === c}
              onClick={() => {
                clear();
                setCountry(c);
              }}
            >
              {t(c)}
            </button>
          ))}
          <small>{edition && t(live ? "live" : "demo")}</small>
        </nav>
      </header>
      <main id="reading" className="wrap" tabIndex={-1}>
        {acceptedLimit !== undefined && (
          <p className="notice" role="status">
            {t("budgetSaved")} · {t("limit")} {acceptedLimit}
          </p>
        )}
        {sync.failed && (
          <div className="sync-warning" role="alert">
            {a("syncError")} <button onClick={sync.retry}>{t("retry")}</button>
          </div>
        )}
        {edition && (
          <div className="filter">
            <div className="scopes" role="group" aria-label={t("collections")}>
              {scopes
                .filter((s) => live || (s !== "discover" && s !== "briefing"))
                .map((s) => (
                  <button
                    key={s}
                    data-scope={s}
                    aria-pressed={scope === s}
                    onClick={() => {
                      clear();
                      setScope(s);
                    }}
                  >
                    {t(s === "all" ? "edition" : s)}
                    {s === "updates" && (
                      <b>
                        {
                          events.filter(
                            (e) => follows(profile, e) && updated(profile, e),
                          ).length
                        }
                      </b>
                    )}
                  </button>
                ))}
            </div>
            <div className="find" role="search" aria-label={t("search")}>
              <label>
                <Search size={16} />
                <input
                  type="search"
                  value={query}
                  aria-label={t("search")}
                  placeholder={t("search")}
                  title={t("searchTips")}
                  onChange={(e) => {
                    clear();
                    setQuery(e.target.value);
                  }}
                />
              </label>
              {live && (
                <>
                  {edition.sources && (
                    <button
                      className="source-settings"
                      title={t("manageOutlets")}
                      aria-label={t("manageOutlets")}
                      disabled={busy}
                      onClick={() => setManage(true)}
                    >
                      <ListFilter size={17} />
                    </button>
                  )}
                  <button
                    title={t("order")}
                    aria-label={t("order")}
                    aria-pressed={profile.chronological}
                    onClick={() =>
                      patch({ chronological: !profile.chronological })
                    }
                  >
                    <Clock3 size={17} />
                  </button>
                  <button
                    title={t("refresh")}
                    aria-label={t("refresh")}
                    disabled={busy}
                    onClick={load}
                  >
                    <RotateCw size={17} />
                  </button>
                </>
              )}
            </div>
          </div>
        )}
        {edition?.live && !detail && scope === "all" && (
          <CoverageNote edition={edition} lang={lang} day={day} />
        )}
        {edition && !detail && scope === "following" && (
          <WatchSettings
            watch={profile.watch}
            lang={lang}
            change={(watch) => patch({ watch })}
          />
        )}
        {edition?.route && (
          <AskEdition
            hidden={detail}
            events={events}
            choose={choose}
            key={lang + "-" + scope + "-" + country}
            lang={lang}
            api={api}
            feed={feed}
            token={needsToken ? token : ""}
            allowed={allowed}
            busy={busy}
            run={run}
            onBudget={(b) => setEdition((old) => old && { ...old, budget: b })}
          />
        )}
        {missing && (
          <p role="alert">
            {t("unknown")}{" "}
            <button disabled={busy} onClick={load}>
              {t("refresh")}
            </button>{" "}
            {edition?.sources && (
              <button disabled={busy} onClick={() => setManage(true)}>
                {t("manageOutlets")}
              </button>
            )}{" "}
            <button onClick={clear}>{t("back")}</button>
          </p>
        )}

        {!edition ? (
          <div className="loading">
            {alert || t("loading")}
            {error && (
              <button className="primary" onClick={load}>
                {t("retry")}
              </button>
            )}
          </div>
        ) : daily && !detail ? (
          <>
            <div className="line">
              <h1
                className="collection-heading"
                id="collection-title"
                tabIndex={-1}
              >
                <Newspaper size={20} />
                {t("briefing")}
              </h1>
              {prepareAction}
            </div>
            {alert}
            <FrontPage
              stories={feed}
              lang={lang}
              choose={choose}
              mode={mode}
              setMode={setWindowMode}
              minutes={minutes}
              setMinutes={setMinutes}
              soften={profile.soften}
              paused={!!profile.paused}
            />
            {!feed.length && <p className="empty">{t("emptyFeed")}</p>}
          </>
        ) : (
          <div className={"layout " + (detail ? "opened" : "")}>
            <aside aria-labelledby="collection-title">
              <div className="line">
                <CollectionHeading
                  id="collection-title"
                  className="collection-heading"
                  tabIndex={-1}
                >
                  <Newspaper size={20} />
                  {t(
                    scope === "all"
                      ? profile.chronological && live
                        ? "latest"
                        : "edition"
                      : scope,
                  )}
                </CollectionHeading>
                {prepareAction}
              </div>
              {scope === "updates" && feed.length > 0 && (
                <div className="brief-note">
                  <small>
                    {t(profile.paused ? "pausedNote" : "inboxNote")}
                  </small>
                </div>
              )}
              {scope === "saved" && feed.length > 0 && (
                <div className="brief-note">
                  <button
                    className="download-saved"
                    aria-describedby="offline-note"
                    onClick={() => {
                      downloadSaved(feed, events, lang, live);
                      setProfile((p) => ({
                        ...p,
                        exports: Object.fromEntries(
                          [
                            ...Object.entries(p.exports ?? {}).filter(([id]) =>
                              p.saved.includes(id),
                            ),
                            ...feed.map((e) => [e.id, e.version]),
                          ].slice(-500),
                        ),
                      }));
                    }}
                  >
                    <Download size={16} /> {t("offline")} · {feed.length}
                  </button>
                  <small id="offline-note">{t("fileNote")}</small>
                </div>
              )}
              {!detail && alert}
              {!feed.length && (
                <p className="empty">
                  {t(
                    !events.length
                      ? "noFeeds"
                      : scope === "updates" && country === "all" && !query
                        ? profile.following.length || profile.watch.length
                          ? "caughtUp"
                          : "followPrompt"
                        : "emptyFeed",
                  )}
                </p>
              )}
              <ol className="reader-list" role="list">
                {feed.map((e, index) => (
                  <li key={e.id}>
                    <button
                      key={e.id}
                      className="card"
                      data-story={e.id}
                      aria-labelledby={"card-title-" + index}
                      aria-describedby={"card-meta-" + index}
                      aria-current={e.id === story?.id}
                      onClick={() => choose(e.id)}
                    >
                      <div>
                        <div className="kicker">
                          {live &&
                            scope === "all" &&
                            storyDay(e) !== day &&
                            (!index || storyDay(feed[index - 1]) === day) && (
                              <span className="archive-day">
                                {t("archiveDay")}
                              </span>
                            )}
                          {countryName(e, lang)} <i /> {e.topic}
                        </div>
                        {scope === "saved" &&
                          storyIds(e).some(
                            (id) =>
                              profile.exports?.[id] !== undefined &&
                              profile.exports[id] !== e.version,
                          ) && <b>{t("freshVersion")}</b>}
                        {scope === "updates" && (
                          <b>
                            {t(development(profile, e).label)}{" "}
                            {development(profile, e).count || ""}
                          </b>
                        )}
                        <strong
                          id={"card-title-" + index}
                          lang={
                            live && !(profile.soften && sensitive(e))
                              ? e.sources[0]?.lang
                              : lang
                          }
                        >
                          {live && profile.soften && sensitive(e)
                            ? t("clipWatch")
                            : e.title}
                        </strong>
                        <small id={"card-meta-" + index}>
                          {date(storyDay(e), lang)} <i />{" "}
                          {live ? (
                            <CardFacts story={e} lang={lang} />
                          ) : (
                            e.sources.length + " " + t("sources").toLowerCase()
                          )}
                        </small>
                      </div>
                      {live ? <Print id={e.id} /> : <Artwork id={e.id} small />}
                    </button>
                  </li>
                ))}
              </ol>
              {edition.social?.length > 0 &&
                scope === "all" &&
                country === "all" &&
                !query && (
                  <details>
                    <summary>Bluesky · {t("social")}</summary>
                    {edition.social.map((s, i) => (
                      <Evidence s={s} key={s.id} index={i} lang={lang} />
                    ))}
                  </details>
                )}
            </aside>
            {subduedPreview && story && (
              <article>
                <button onClick={() => choose(story.id)}>{t("reveal")}</button>
              </article>
            )}
            {story && !subduedPreview && (
              <article ref={pane} aria-labelledby="story-title">
                <button
                  className={daily && detail ? "back back-brief" : "back"}
                  onClick={() => {
                    const depth = history.state?.listDepth;
                    if (depth && returnAnchor.current) {
                      history.go(-depth);
                    } else {
                      clear();
                      focusCard();
                    }
                  }}
                >
                  <ArrowLeft size={17} />
                  {t("back")}
                </button>
                {detail && alert}
                <div className="kicker">
                  {countryName(story, lang)} <i /> {story.topic}{" "}
                  <time>{date(storyDay(story), lang)}</time>
                </div>
                {match && (
                  <span className="watch-match">
                    {t("watchReason")} · {match}
                  </span>
                )}
                <h1
                  id="story-title"
                  tabIndex={-1}
                  lang={live ? story.sources[0]?.lang : lang}
                >
                  {story.title}
                </h1>
                {live &&
                (story.genre || story.tags?.length || story.places?.length) ? (
                  <small>
                    {[
                      ...new Set([
                        story.genre,
                        ...(story.tags ?? []),
                        ...(story.places ?? []),
                        ...(story.regions ?? []),
                      ]),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                ) : null}
                {live && (
                  <small>
                    {story.sources[0]?.outlet} ·{" "}
                    {story.sources[0]?.lang.toUpperCase()}{" "}
                    {story.sources[0]?.primary && " · " + t("institution")}
                    {originCount(story) === 1 ? " · " + t("oneOrigin") : ""}
                  </small>
                )}
                {story.summary && (
                  <p
                    className="dek"
                    lang={live ? story.sources[0]?.lang : lang}
                  >
                    {preview(story.summary)}
                  </p>
                )}
                {!live && <Artwork id={story.id} />}
                <div className="actions">
                  <button
                    aria-pressed={bookmarked(profile, story)}
                    onClick={() => {
                      const saved = toggleSaved(profile, story);
                      const exports = Object.fromEntries(
                        Object.entries(profile.exports ?? {}).filter(([id]) =>
                          saved.includes(id),
                        ),
                      );
                      setProfile({ ...profile, saved, exports });
                    }}
                  >
                    <Bookmark size={16} />
                    {t(bookmarked(profile, story) ? "unsave" : "saveStory")}
                  </button>
                  <button
                    aria-pressed={followsThread(profile, story)}
                    onClick={() => {
                      const following = followsThread(profile, story)
                        ? profile.following.filter(
                            (id) => !threadIds(story).includes(id),
                          )
                        : [...profile.following, story.id];
                      setProfile({
                        ...profile,
                        following,
                        rules: followRules(following, profile.rules),
                      });
                    }}
                  >
                    <Bell size={16} />
                    {t("follow")}
                  </button>
                  <button
                    onClick={async () => {
                      const url =
                        location.origin +
                        "/?story=" +
                        encodeURIComponent(story.id);
                      try {
                        await navigator.clipboard.writeText(url);
                        markCopied(story.id);
                        countCopies((count) => count + 1);
                      } catch {
                        window.prompt(t("copy"), url);
                      }
                    }}
                  >
                    <Link2 size={16} />
                    {t(copied === story.id ? "copied" : "copy")}
                  </button>
                </div>
                {live && followedId && (
                  <details className="lens">
                    <summary>{t("followOptions")}</summary>
                    <div className="follow-controls">
                      <label>
                        {t("followUntil")}
                        <input
                          type="date"
                          min={day}
                          value={rule?.until ?? ""}
                          onChange={(e) =>
                            changeRule({ until: e.target.value })
                          }
                        />
                      </label>
                      <label>
                        <input
                          type="checkbox"
                          checked={!!rule?.confirm}
                          onChange={(e) =>
                            changeRule({ confirm: e.target.checked })
                          }
                        />
                        {t("checkOrigin")}
                      </label>
                    </div>
                  </details>
                )}
                {live && (
                  <ReasonPanel
                    key={story.id}
                    t={t}
                    reason={
                      (daily?.reasons ?? reasons).get(story.id) ?? "edition"
                    }
                    paused={profile.paused}
                    adjust={(n) => engage(story, n)}
                    correction={profile.corrections?.[story.id]}
                    correct={(choice) => {
                      const corrections = { ...profile.corrections };
                      if (choice) corrections[story.id] = choice;
                      else delete corrections[story.id];
                      patch({
                        corrections: Object.fromEntries(
                          Object.entries(corrections).slice(-500),
                        ),
                      });
                    }}
                    video={story.sources[0]?.format === "video"}
                  />
                )}
                {prior.has(story.id) && (
                  <EvidenceChange
                    story={story}
                    old={prior.get(story.id)!}
                    lang={lang}
                  />
                )}
                {earlier && earlier.version !== story.version && (
                  <button
                    className="notice"
                    onClick={() => {
                      if (newer?.length) jump(newer[0].id);
                      else setTab("history");
                    }}
                  >
                    {t("since")} ·{" "}
                    {newer?.length
                      ? t("newSource") + " " + newer.length
                      : t("changed")}
                  </button>
                )}

                {(before || after) && (
                  <div className="thread-links">
                    {before && (
                      <button
                        title={before.title}
                        onClick={() => choose(before.id)}
                      >
                        ← {t("previousStory")} · {date(storyDay(before), lang)}{" "}
                        · {before.sources[0]?.outlet}
                        <span lang={live ? before.sources[0]?.lang : lang}>
                          {before.title}
                        </span>
                      </button>
                    )}
                    {after && (
                      <button
                        title={after.title}
                        onClick={() => choose(after.id)}
                      >
                        {t("nextStory")} · {date(storyDay(after), lang)} ·{" "}
                        {after.sources[0]?.outlet} →
                        <span lang={live ? after.sources[0]?.lang : lang}>
                          {after.title}
                        </span>
                      </button>
                    )}
                  </div>
                )}
                <div className="tabs" role="group" aria-label={t("readerView")}>
                  {Object.entries(tabs).map(([id, Icon]) => (
                    <button
                      key={id}
                      aria-pressed={id === tab}
                      aria-controls="story-panel"
                      onClick={() => {
                        if (id === tab) return;
                        engage(story, 0.2);
                        setTab(id as typeof tab);
                        cite("");
                      }}
                    >
                      <Icon size={17} />
                      {t(id as typeof tab)}
                      {id === "sources" && <b>{story.sources.length}</b>}
                    </button>
                  ))}
                </div>
                <div
                  id="story-panel"
                  role="region"
                  aria-labelledby="panel-title"
                >
                  <h2 className="visually-hidden" id="panel-title">
                    {t(tab)}
                  </h2>
                  {tab === "compare" && (
                    <>
                      {live && originCount(story) === 1 && (
                        <p className="notice">{t("coverageGap")}</p>
                      )}
                      {live &&
                        textSource &&
                        story.sources[0].format === "video" && (
                          <button
                            className="prep"
                            onClick={() => jump(textSource.id)}
                          >
                            {t("textFirst")} →
                          </button>
                        )}
                      {story.claims.length > 0 && originCount(story) > 1 && (
                        <EvidenceMap
                          story={story}
                          lang={lang}
                          sources={refs}
                          jump={jump}
                        />
                      )}
                      <Headlines
                        key={story.id}
                        story={story}
                        jump={jump}
                        t={t}
                      />
                      <EvidenceLens
                        key={"figures-" + story.id}
                        story={story}
                        lang={lang}
                        jump={jump}
                      />
                    </>
                  )}
                  {tab === "compare" &&
                    (story.claims.length ? (
                      <>
                        <div className="meta">
                          <span>{edition.route ?? t("trial")}</span>
                          <span>
                            {originCount(story) === 0
                              ? t("institutionsOnly")
                              : originCount(story) === 1
                                ? t("oneOrigin")
                                : originCount(story) + " " + t("origins")}{" "}
                            <i />{" "}
                            {[...new Set(story.sources.map((s) => s.lang))]
                              .join(" · ")
                              .toUpperCase()}
                          </span>
                        </div>
                        {live && <small>{t("aiNote")}</small>}
                        <Claims
                          group="claim-ref"
                          claims={story.claims}
                          sources={refs}
                          t={t}
                          jump={jump}
                        />
                      </>
                    ) : (
                      <section>
                        <p>
                          {t(
                            unsupported === story.id
                              ? "unsupported"
                              : noAI
                                ? "noAi"
                                : live && !story.sources.some((s) => s.text)
                                  ? "headlineOnly"
                                  : "unavailable",
                          )}
                        </p>
                        {!noAI && (
                          <button
                            className="primary"
                            disabled={busy}
                            onClick={() => generate(story)}
                          >
                            <Sparkles size={16} />
                            {busy ? t("loading") : t("generate")}
                          </button>
                        )}
                      </section>
                    ))}

                  {edition.route && (
                    <div hidden={tab !== "compare"}>
                      <Ask
                        api={api}
                        key={story.id + lang + story.version}
                        last={earlier?.at}
                        event={story}
                        lang={lang}
                        token={needsToken ? token : ""}
                        allowed={allowed}
                        busy={busy}
                        run={run}
                        onBudget={(b) =>
                          setEdition((old) => old && { ...old, budget: b })
                        }
                        sources={refs}
                        t={t}
                        jump={jump}
                      />
                    </div>
                  )}
                  {tab === "sources" && citation && anchor && (
                    <button
                      className="prep citation-return"
                      onClick={() => {
                        setTab("compare");
                        cite("");
                        requestAnimationFrame(() =>
                          (
                            document.getElementById(anchor) ||
                            document.querySelector<HTMLElement>(".tabs button")
                          )?.focus(),
                        );
                      }}
                    >
                      ← {t("returnClaim")}
                    </button>
                  )}
                  {tab === "sources" && live && (
                    <ReferenceDirectory story={story} lang={lang} />
                  )}
                  {tab === "sources" &&
                    refs.map((s, i) =>
                      i < story.sources.length || s.id === citation ? (
                        <Evidence
                          key={s.id}
                          s={s}
                          lang={lang}
                          index={i}
                          active={s.id === citation}
                          onVisit={() => original(story)}
                        />
                      ) : null,
                    )}
                  {tab === "history" &&
                    (thread.length > 1 ? (
                      <ol className="reader-list" role="list">
                        {thread.map((e) => (
                          <li key={e.id}>
                            <button
                              className="event"
                              key={e.id}
                              aria-current={
                                e.id === story.id ? "step" : undefined
                              }
                              disabled={e.id === story.id}
                              onClick={() => choose(e.id)}
                            >
                              <time>
                                <b>
                                  {t(
                                    e.id === story.id
                                      ? "here"
                                      : e.date === story.date
                                        ? "sameDay"
                                        : e.date < story.date
                                          ? "previousStory"
                                          : "nextStory",
                                  )}
                                </b>
                                {date(storyDay(e), lang)}
                              </time>
                              <strong>
                                {linkLabel(story, e.id, lang) && (
                                  <small>
                                    {linkLabel(story, e.id, lang)} ·{" "}
                                  </small>
                                )}
                                <span lang={live ? e.sources[0]?.lang : lang}>
                                  {e.title}
                                </span>
                                <Evolution story={e} lang={lang} />
                              </strong>
                            </button>
                          </li>
                        ))}
                      </ol>
                    ) : (
                      <section>{t("empty")}</section>
                    ))}
                </div>
              </article>
            )}
          </div>
        )}
      </main>
      {manage && edition?.sources && (
        <SourcePanel
          settings={edition.sources}
          save={saveSources}
          close={() => setManage(false)}
          t={t}
        />
      )}
      {budget && (
        <dialog
          onClose={() => {
            modal.current?.querySelector("form")?.reset();
            promptCredential(false);
            settingMessage("");
          }}
          ref={modal}
          aria-label={t("ai")}
        >
          <div className="line">
            <h2>{t("ai")}</h2>
            <button
              aria-label={t("close")}
              onClick={() => modal.current?.close()}
            >
              <X />
            </button>
          </div>
          <form
            key={JSON.stringify([
              lang,
              budget.limit,
              budget.automatic,
              edition?.schedule,
            ])}
            onSubmit={(event) => {
              event.preventDefault();
              const fields = new FormData(event.currentTarget);
              run(async () => {
                const changed = await api<Budget>("me/budget", {
                  limit: Number(fields.get("limit")),
                  automatic: Number(fields.get("automatic")),
                });
                setEdition((old) => old && { ...old, budget: changed });
                if (live && edition?.managed) {
                  const hour =
                    fields.get("hour") === ""
                      ? null
                      : Number(fields.get("hour"));
                  const language = fields.get("scheduledLanguage");
                  if (
                    hour !== (edition.schedule?.hour ?? null) ||
                    (hour !== null && language !== edition.schedule?.lang)
                  ) {
                    const { schedule } = await api<Pick<Edition, "schedule">>(
                      "me/schedule",
                      { hour, lang: language },
                    );
                    setEdition((old) => old && { ...old, schedule });
                  }
                }
                setToken(String(fields.get("token") ?? "").trim());
                showLimit(changed.limit);
                modal.current?.close();
              });
            }}
          >
            <progress
              max={budget.limit || 1}
              value={budget.spent}
              aria-label={t("limit")}
              aria-describedby="budget-usage"
            />
            <p id="budget-usage">
              {!budget.limit && <>{t("noAllowance")} · </>}
              {budget.spent} / {budget.limit} · {t("prepared")}{" "}
              {budget.prepared}
            </p>
            <small>
              {t("reset")} · {new Date(budget.reset).toLocaleString(lang)}
            </small>
            <Usage budget={budget} hits={edition?.usage?.cacheHits} t={t} />
            <label>
              {t("limit")}
              <input
                required
                type="number"
                min="0"
                max="1000"
                name="limit"
                defaultValue={budget.limit}
              />
            </label>
            <label>
              {t("share")}
              <input
                required
                type="number"
                min="0"
                max="100"
                name="automatic"
                defaultValue={budget.automatic}
              />
            </label>
            {needsToken && (
              <>
                <label>
                  {t("session")} · {edition?.route}
                  <input
                    type="password"
                    autoComplete="off"
                    name="token"
                    aria-describedby="token-guidance"
                    defaultValue={token}
                  />
                </label>
                <small id="token-guidance">
                  {needsCredential && <>{t("token")} </>}
                  {t("hint")}
                </small>
                {token && (
                  <button
                    type="button"
                    className="prep"
                    onClick={() => {
                      setToken("");
                      const input =
                        modal.current?.querySelector<HTMLInputElement>(
                          "[name=token]",
                        );
                      if (input) {
                        input.value = "";
                        input.focus();
                      }
                      settingMessage(t("tokenCleared"));
                    }}
                  >
                    {t("clearToken")}
                  </button>
                )}
              </>
            )}
            {edition?.managed && (
              <small>
                {t("managed")} · {edition.route}
              </small>
            )}
            {live && edition?.managed && (
              <>
                <label>
                  {t("auto")}
                  <select
                    name="hour"
                    defaultValue={edition.schedule?.hour ?? ""}
                  >
                    <option value="">{t("off")}</option>
                    {Array.from({ length: 24 }, (_, i) => (
                      <option value={i} key={i}>
                        {String(i).padStart(2, "0")}:00 UTC
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  {t("language")}
                  <select
                    name="scheduledLanguage"
                    defaultValue={edition.schedule?.lang ?? lang}
                  >
                    {Object.entries(languages).map(([v, n]) => (
                      <option key={v} value={v}>
                        {n}
                      </option>
                    ))}
                  </select>
                </label>
              </>
            )}
            {alert}
            <button className="primary" disabled={busy}>
              {t("save")}
            </button>
          </form>
          <section className="preferences">
            <h3 id="preferences-title" tabIndex={-1}>
              {account ? a("sync") : t("local")}
            </h3>
            <div role="status">{settingNotice}</div>
            <small>{t("immediate")}</small>
            <small>{account ? a("syncNote") : t("privacy")}</small>
            <small>{t("disclosure")}</small>
            {live && (
              <>
                <fieldset>
                  <legend>{t("pin")}</legend>
                  <div className="scopes">
                    {(["IT", "ES"] as const).map((c) => (
                      <button
                        key={c}
                        aria-pressed={profile.pins.includes(c)}
                        onClick={() => patch({ pins: toggle(profile.pins, c) })}
                      >
                        {t(c)}
                      </button>
                    ))}
                  </div>
                </fieldset>
              </>
            )}
            <label>
              <input
                type="checkbox"
                checked={!!profile.soften}
                onChange={() => patch({ soften: !profile.soften })}
              />
              {t("hideGraphic")} · {t("localOnly")}
            </label>
            <label>
              <input
                type="checkbox"
                checked={profile.paused}
                onChange={() => patch({ paused: !profile.paused })}
              />
              {t("pause")}
            </label>
            <button
              disabled={
                !Object.keys(profile.corrections ?? {}).length &&
                !Object.keys(profile.read).length &&
                !Object.keys(profile.signals).length
              }
              onClick={() => {
                if (!window.confirm(t("confirmErase"))) return;
                forget();
                settingMessage(t("erased"));
                document.getElementById("preferences-title")?.focus();
                setPrevious(undefined);
                clear();
              }}
            >
              {t("forget")}
            </button>
            <a
              href="https://github.com/vitofico/riscontro"
              target="_blank"
              rel="noopener noreferrer"
            >
              Riscontro · GitHub ↗
            </a>
          </section>
        </dialog>
      )}
    </>
  );
}
createRoot(document.getElementById("root")!).render(
  <AuthGate>{(access) => <App access={access} />}</AuthGate>,
);
