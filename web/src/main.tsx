import { EditionFilters, CardStatus } from "./EditionFilters";
import { editionCopy } from "./editionCopy";
import { initialRefinements, refineEdition } from "./editionFilter";
import { SocialDesk, Signal } from "./SocialDesk";
import {styleKey} from "./reading";
import { Newspapers } from "./Newspapers";
import { Settings, languages } from "./Settings";
import { settingsText } from "./settingsCopy";
import { useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  ArrowLeft,
  X,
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
import { ReportList } from "./ReportList";
import { Claims, Ask, Discovery, Evidence } from "./Reader";
import { AppearanceControl } from "./AppearanceControl";
import { EvidenceLens, Evolution, FrontPage } from "./FrontPage";
import {
  fit,
  selectWindow,
  type Minutes,
  type Window as DeskWindow,
} from "./desk";
import { briefing, development } from "./briefing";
import { Headlines, ReasonPanel, SourcePanel } from "./BriefingTools";
import { ExportSaved } from "./ExportSaved";
import { indexReports, evidenceFor } from "./readerEvidence";
import { readerCopy } from "./readerCopy";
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
  coverageSelection,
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
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [selectedClaim, setSelectedClaim] = useState<{
    story: Story;
    claim: Claim;
    anchor: string;
  }>();
  const [prepared, setPrepared] = useState(false);
  const [error, setError] = useState<Label>();
  const [busy, setBusy] = useState(false);
  const [token, setToken] = useState("");
  const [settings, showSettings] = useState(false);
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
  const queryInput = useRef<HTMLInputElement>(null);
  const [refinements, refine] = useState(initialRefinements);
  const [unsupported, markUnsupported] = useState("");
  const [copied, markCopied] = useState("");
  const [copySequence, countCopies] = useState(0);
  const [settingsNotice, showSettingsNotice] = useState<string>();
  const [announcement, announce] = useState("");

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
  const [minutes, setMinutes] = useState<Minutes>(() => {
    const saved = Number(local("riscontro.briefing.minutes"));
    return saved === 10 || saved === 20 ? saved : 5;
  });
  useEffect(() => {
    try {
      localStorage.setItem("riscontro.briefing.minutes", String(minutes));
    } catch {
      /* Device storage unavailable. */
    }
  }, [minutes]);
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
  const [multiOnly, onlyMultiple] = useState(false);
  const [preferMulti, prioritize] = useState(
    () => local("riscontro.multiple.first") === "on",
  );
  const matches = search(
    filterStories(candidates, country),
    scope,
    query,
    profile,
    discoveries,
  );
  const compareView = !!edition?.live && scope === "all";
  const coverage = coverageSelection(
    matches,
    !compareView
      ? "all"
      : multiOnly
        ? "only"
        : preferMulti && !profile.chronological
          ? "first"
          : "all",
  );
  const filtered = coverage.stories;
  const daily =
    scope === "briefing" ? briefing(filtered, snapshot, minutes) : null;
  const feed = daily ? fit(daily.stories, minutes)
    : scope === "all" ? refineEdition(filtered, profile, refinements) : filtered;
  const story = detail
    ? events.find((e) => storyIds(e).includes(selected))
    : feed[0];
  const [watchHidden, setWatchHidden] = useState(false);
  const match =
    !watchHidden && story && matchWatches(profile.watch, story).join(" · ");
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
    if (settingsNotice === undefined) return;
    const timeout = window.setTimeout(
      () => showSettingsNotice(undefined),
      5000,
    );
    return () => clearTimeout(timeout);
  }, [settingsNotice]);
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
  const citedBy = new Map<string, { claim: Claim; index: number }[]>();
  if (tab === "sources" && story) {
    const indexed = indexReports(refs);
    story.claims.forEach((claim, index) => {
      evidenceFor(claim, refs, indexed)?.forEach(({ source }) => {
        if (!citedBy.has(source.id)) citedBy.set(source.id, []);
        citedBy.get(source.id)!.push({ claim, index });
      });
    });
  }
  const earlier = detail ? previous : story && lastRead(profile, story);
  const newer =
    earlier &&
    story &&
    story.sources.filter((s) => !earlier.ids.includes(s.id));
  const modelSources = (e: Story) =>
    e.sources.filter((s) => !s.social && !s.local_only);
  const localOnly = story && !modelSources(story).length;
  const prepIds = feed
    .filter(
      (e) =>
        originCount({ sources: modelSources(e) }) >= 2 &&
        (scope !== "all" || storyDay(e) === day),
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
      showSettings(true);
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
  function returnToClaim(target: string) {
    setTab("compare");
    cite("");
    requestAnimationFrame(() =>
      (
        document.getElementById(target) ||
        document.querySelector<HTMLElement>(".tabs button")
      )?.focus(),
    );
  }
  function jump(id: string, from = "", claim?: Claim) {
    setSelectedClaim(
      claim && story ? { story, claim, anchor: from } : undefined,
    );
    setOpened((previous) => new Set([...previous, id]));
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
      if (edition && !settings) {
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
  const discover = (post?: import("./data").Article) =>
    <Discovery key={JSON.stringify([account?.id,lang,post?.id ?? story?.id])}
      post={post} lang={lang} api={api} t={t} available={!!edition?.route}
      allowed={allowed} busy={busy} run={run} token={needsToken ? token : ""}
      onBudget={budget=>setEdition(old=>old && {...old,budget})}/>;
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
                  showSettings(false);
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
              aria-haspopup="dialog"
              title={settingsText(lang)("title")}
              aria-label={settingsText(lang)("title")}
              aria-describedby={budget ? "budget-count" : undefined}
              disabled={busy || !budget}
              onClick={() => showSettings(true)}
            >
              <SlidersHorizontal size={17} />
              <span>{settingsText(lang)("title")}</span>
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
        {settingsNotice !== undefined && (
          <p className="notice" role="status">
            {settingsNotice}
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
                  ref={queryInput}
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
              {query && (
                <button type="button" aria-label={editionCopy(lang)("clear")} onClick={() => {
                  clear();
                  setQuery("");
                  queryInput.current?.focus();
                }}>
                  <X size={17} />
                </button>
              )}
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
            <details className="search-help">
              <summary>{t("search")} · ?</summary>
              {readerCopy(lang)("tipsSearch")}
              <code>
                "Roma centro" OR Milano -calcio host:example.org origin:ANSA
              </code>
            </details>
          </div>
        )}
        {edition?.live && !detail && scope === "all" && (
          <>
            <div className="origin-filter">
              <button
                aria-pressed={!multiOnly}
                onClick={() => onlyMultiple(false)}
              >
                {t("all")} · {matches.length}
              </button>
              <button
                aria-pressed={multiOnly}
                onClick={() => onlyMultiple(true)}
                aria-describedby="origin-help"
              >
                <Scale size={16} />
                {settingsText(lang)("multiple")} · {coverage.count}
              </button>
              <small id="origin-help">
                {settingsText(lang)("coverageHelp")}
              </small>
            </div>
            <CoverageNote edition={edition} lang={lang} day={day} />
          </>
        )}
        {edition && !detail && scope === "following" && (
          <WatchSettings
            hidden={watchHidden}
            hide={setWatchHidden}
            watch={profile.watch}
            events={events}
            choose={choose}
            unseen={(s) => updated(profile, s)}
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
            scope={listLabel}
            query={query}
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
              {scope === "all" && (
                <EditionFilters lang={lang} stories={filtered} count={feed.length}
                  value={refinements} change={refine} />
              )}
              {live && !multiOnly && scope === "all" && country === "all" && !query &&
                !!edition.social?.length && <SocialDesk explore={discover} posts={edition.social} events={events} lang={lang} choose={choose}/>}
              {scope === "updates" && feed.length > 0 && (
                <div className="brief-note">
                  <small>
                    {t(profile.paused ? "pausedNote" : "inboxNote")}
                  </small>
                </div>
              )}
              {scope === "saved" && feed.length > 0 && (
                <div className="brief-note">
                  <ExportSaved
                    key={JSON.stringify([
                      lang,
                      live,
                      feed.map((s) => [s.id, s.version]),
                    ])}
                    stories={feed}
                    events={events}
                    lang={lang}
                    live={live}
                    onDownload={() => {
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
                  />
                </div>
              )}
              {!detail && alert}
              {!feed.length && !(scope === "all" && filtered.length) && (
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
                              ? e.display_lang || e.sources[0]?.lang
                              : lang
                          }
                        >
                          {live && profile.soften && sensitive(e)
                            ? t("clipWatch")
                            : e.title}
                        </strong>
                        {live &&
                          e.summary &&
                          !(profile.soften && sensitive(e)) && (
                            <span
                              className="card-excerpt"
                              lang={e.display_lang || e.sources[0]?.lang}
                            >
                              {preview(e.summary)}
                            </span>
                          )}
                        <small id={"card-meta-" + index}>
                          {date(storyDay(e), lang)} <i />{" "}
                          {live ? (
                            <CardFacts story={e} lang={lang} />
                          ) : (
                            e.sources.length + " " + t("sources").toLowerCase()
                          )}
                          <CardStatus story={e} lang={lang} profile={profile} />
                        </small>
                      </div>
                      {live ? <Print id={e.id} /> : <Artwork id={e.id} small />}
                    </button>
                  </li>
                ))}
              </ol>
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
                  lang={
                    live ? story.display_lang || story.sources[0]?.lang : lang
                  }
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
                {live &&
                  story.display_lang &&
                  story.display_lang !== story.sources[0]?.lang && (
                    <small>
                      {settingsText(lang)("translated")} · {languages[lang]}
                    </small>
                  )}
                {live && !story.summary && (
                  <small>{settingsText(lang)("noExcerpt")}</small>
                )}
                {story.summary && (
                  <p
                    className="dek"
                    lang={
                      live ? story.display_lang || story.sources[0]?.lang : lang
                    }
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
                      {live && <Signal story={story} lang={lang} detail/>}
                      {story.sources.some((s) => s.local_only) && (
                        <p className="notice">
                          {readerCopy(lang)("privatePapers")}
                        </p>
                      )}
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
                    !localOnly &&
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
                          lang={lang}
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

                  {live && (localOnly || !edition.route) && discover()}
                  {edition.route && !localOnly && (
                    <div hidden={tab !== "compare"}>
                      <Ask
                        api={api}
                        key={JSON.stringify([story.id,lang,story.version,profile.paused,account?.id])}
                        learnKey={profile.paused ? undefined : styleKey(account?.id)}
                        last={earlier?.at}
                        event={story}
                        before={!!before}
                        after={!!after}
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
                      onClick={() => returnToClaim(anchor)}
                    >
                      ← {t("returnClaim")}
                    </button>
                  )}
                  {tab === "sources" && live && (
                    <ReferenceDirectory story={story} lang={lang} />
                  )}
                  {tab === "sources" && (
                    <ReportList key={story.id} refs={refs} count={story.sources.length} citation={citation} lang={lang}>
                      {(s, i) => (
                        <Evidence
                          key={s.id}
                          s={s}
                          lang={lang}
                          index={i}
                          compact={s.id !== citation && !s.social}
                          active={s.id === citation}
                          opened={opened.has(s.id)}
                          selected={
                            s.id === citation &&
                            selectedClaim?.story === story &&
                            selectedClaim.anchor === anchor
                              ? selectedClaim.claim
                              : undefined
                          }
                          cited={citedBy.get(s.id)}
                          returnTo={returnToClaim}
                          onVisit={() => original(story)}
                        />
                      )}
                    </ReportList>
                  )}
                  {tab === "sources" && live && (
                    <Newspapers
                      key={story.id + lang + story.title}
                      lang={lang}
                      title={story.title}
                    />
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
      {edition && settings && (
        <Settings
          edition={edition}
          lang={lang}
          api={api}
          profile={profile}
          account={!!account}
          patch={patch}
          token={token}
          setToken={setToken}
          preferMulti={preferMulti}
          prioritize={(value) => {
            prioritize(value);
            try {
              localStorage.setItem(
                "riscontro.multiple.first",
                value ? "on" : "off",
              );
            } catch {
              /* Session preference only. */
            }
          }}
          prompt={needsCredential}
          sync={sync}
          forget={() => {
            forget();
            try { localStorage.removeItem(styleKey(account?.id)); } catch { /* Storage unavailable */ }
            setPrevious(undefined);
            clear();
          }}
          close={(notice) => {
            showSettings(false);
            promptCredential(false);
            showSettingsNotice(notice);
          }}
          update={(change) => setEdition((old) => old && { ...old, ...change })}
          changeLanguage={(value) => {
            markUnsupported("");
            setEdition(undefined);
            setLang(value);
          }}
          sources={() => setManage(true)}
        />
      )}
    </>
  );
}
createRoot(document.getElementById("root")!).render(
  <AuthGate>{(access) => <App access={access} />}</AuthGate>,
);
