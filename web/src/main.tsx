import { focusRegion, moveFocus } from "./navigation";
import { EditionFilters, CardStatus } from "./EditionFilters";
import { editionCopy } from "./editionCopy";
import { initialRefinements, refineEdition, refinementCount } from "./editionFilter";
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
  failedFeeds,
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
import { needsExport, recordExport } from "./exportSelection";
import { ExportSaved } from "./ExportSaved";
import { indexReports, evidenceFor } from "./readerEvidence";
import { readerCopy } from "./readerCopy";
import {
  useProfile,
  rank,
  search,
  toggle,
  updated,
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
import "./navigation.css";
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
  const [lang, updateLang] = useState<Language>(isLanguage(saved) ? saved : "it");
  const a = authText(lang);
  const t = translate(lang);
  const [edition, setEdition] = useState<Edition>();
  const [prior, setPrior] = useState<Map<string, Story>>(new Map());
  const [country, setCountry] = useState<(typeof countries)[number]>("all");
  const [selected, select] = useState(linkId);
  const [manage, setManage] = useState(false);
  const detail = !!selected;
  const returnAnchor = useRef<string>("");
  const [tab, setTab] = useState<keyof typeof tabs>("compare");
  const [citation, cite] = useState("");
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [selectedClaim, setSelectedClaim] = useState<{
    story: Story;
    claim: Claim;
    anchor: string;
  }>();
  const [prepared, setPrepared] = useState<string>();
  const [error, setError] = useState<Label>();
  const [busy, setBusy] = useState(false);
  const [token, setToken] = useState("");
  const [settings, showSettings] = useState(false);
  const appearance = useRef<(() => void) | null>(null);
  const accountPanel = useRef<(() => void) | null>(null);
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
  const topics = useMemo(() => new Map(events.map(e => [e.topic_key || e.topic, e.topic])), [events]);
  const [scope, setScope] = useState<Scope>("all");
  const [query, setQuery] = useState("");
  const queryInput = useRef<HTMLInputElement>(null);
  const [refinements, refine] = useState(initialRefinements);
  const ux = editionCopy(lang);
  const [checked, refreshed] = useState<Date>();
  const [refreshing, setRefreshing] = useState(false);
  const [limit, setLimit] = useState(40);
  const [tips, showTips] = useState(false);
  function setLang(next: Language) {
    if (next === lang) return;
    markUnsupported("");
    setEdition(undefined);
    // A translated label is not portable across editions without its canonical key.
    refine(f => f.topic && !events.some(e => e.topic_key === f.topic) ? {...f, topic: ""} : f);
    updateLang(next);
  }
  useEffect(() => {
    function keyboard(e: KeyboardEvent) {
      if (!e.altKey || e.ctrlKey || e.metaKey || e.code !== "Slash" ||
          e.defaultPrevented || document.querySelector("dialog[open], [aria-modal=true]") ||
          (e.target instanceof Element && e.target.closest("input, textarea, select, [contenteditable=true]"))) return;
      e.preventDefault();
      queryInput.current?.focus();
    }
    document.addEventListener("keydown", keyboard);
    return () => document.removeEventListener("keydown", keyboard);
  }, []);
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
  const toPrepare = live ? feed
    .filter(
      (e) =>
        originCount({ sources: modelSources(e) }) >= 2 &&
        (scope !== "all" || storyDay(e) === day),
    )
    .slice(0, 5) : events.slice(0, 3);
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
  useEffect(() => setLimit(40), [lang, country, scope, query, multiOnly, refinements]);
  const cards = feed.slice(0, limit);
  const position = story ? feed.findIndex(item => item.id === story.id) : -1;
  useImpressions(daily ? feed : cards, pass, daily && !detail ? "front" : "list");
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
    setSelectedClaim(undefined);
    if (linkId()) history.replaceState(null, "", "/");
    rerank();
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
      setSelectedClaim(undefined);
      select(linkId());
      const state = history.state;
      const view = state?.view;
      setTab(view === "history" || view === "sources" ? view : "compare");
      cite(state?.citation ?? "");
      setAnchor(state?.anchor ?? "");
      markCopied("");
      const restored = events.find(e => storyIds(e).includes(linkId()));
      setPrevious(restored ? lastRead(profile, restored) : undefined);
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
  }, [profile.read, events]);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError(undefined);
    setPrepared(undefined);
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
    setRefreshing(true);
    run(async () => {
      const result = await api<Edition>("edition?lang=" + lang);
      refreshed(new Date());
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
    }).finally(() => setRefreshing(false));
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
    setSelectedClaim(undefined);
    if (!detail) returnAnchor.current = id;
    setPrevious(lastRead(profile, item));
    open(item);
    markCopied("");
    if (linkId() !== id) {
      const depth = detail ? history.state?.listDepth : 0;
      history.replaceState(
        { ...history.state, view: tab, citation, anchor: anchor.startsWith("claim-ref-") ? anchor : "" },
        "",
      );
      history.pushState(
        { listDepth: depth == null ? undefined : depth + 1 },
        "",
        "/?story=" + encodeURIComponent(id),
      );
    }
    select(id);
    setTab("compare");
    cite("");
    if (!busy) setError(undefined);
    setPrepared(undefined);
    focusArticle();
  }
  async function saveSources(muted: string[]) {
    setPrior(new Map());
    await api("me/sources", { muted });
    clear();
    setPrepared(undefined);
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
      const result = await api<Edition>("prepare", {
          lang,
          ids: live ? toPrepare.map(e => e.id) : undefined,
          versions: live
            ? Object.fromEntries(
                toPrepare.map(({ id, version }) => [id, version]),
              )
            : undefined,
          token: needsToken ? token : undefined,
        });
      setEdition(result);
      const ready = new Set(result.events.filter(e => e.claims.length).map(e => e.id));
      setPrepared(toPrepare.filter(e => ready.has(e.id)).length + " / " + toPrepare.length);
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
  const areas = scopes.filter(s => live || (s !== "discover" && s !== "briefing"));
  const updates = useMemo(() =>
    search(filterStories(events, country), "updates", query, profile, discoveries).length,
    [events, country, query, profile, discoveries]);
  function switchScope(next: Scope) {
    clear();
    setScope(next);
  }
  const constrained = !!(country !== "all" || query || (scope === "all" && (multiOnly || refinementCount(refinements))));
  function resetResults() {
    clear();
    setCountry("all");
    setQuery("");
    if (scope === "all") {
      onlyMultiple(false);
      refine(initialRefinements);
    }
    focusRegion("collection-title");
  }
  const emptyResults = !feed.length && !detail && (
    <div className="empty recovery">
      <p>{!events.length ? t("noFeeds") : constrained ? t("emptyFeed") :
        scope === "saved" ? ux("noSaves") : scope === "recent" ? (profile.paused ? t("pausedNote") : ux("noHistory")) :
        scope === "updates" ? t(profile.following.length || profile.watch.length ? "caughtUp" : "followPrompt") :
        t("emptyFeed")}</p>
      {constrained ? <button onClick={resetResults}>{ux("clearAll")}</button> :
        daily && mode !== "today" ? <button onClick={() => setWindowMode("today")}>{t("today")}</button> :
        scope !== "all" ? <button onClick={() => {
          switchScope(scope === "updates" ? "following" : "all");
          focusRegion("collection-title");
        }}>{t(scope === "updates" ? "following" : "edition")}</button> :
        <button disabled={busy} onClick={load}>{t("refresh")}</button>}
    </div>
  );
  const CollectionHeading = detail ? "h2" : "h1";
  const alert = prepared ? (
    <p className="notice" role="status">
      {t("done")} {prepared}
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
  const discover = (post?: import("./data").Article, fallback?:string) =>
    <Discovery key={JSON.stringify([account?.id,lang,post?.id ?? story?.id])}
      post={post} fallback={fallback} privateOnly={!!localOnly && !!fallback} lang={lang} api={api} t={t} available={!!edition?.route} exhausted={!!budget && budget.spent>=budget.limit}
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
            <AppearanceControl openRef={appearance} lang={lang} />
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
                openRef={accountPanel}
                lang={lang}
                access={access}
                syncing={sync.syncing}
                failed={sync.failed}
                importData={guest ? importPrevious : undefined}
              />
            )}
          </div>
        </div>
        <nav className="wrap" onKeyDown={moveFocus} aria-label={t("areas")}>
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
          <small className="edition-state" role="status" id="refresh-time">
            {edition && t(live ? "live" : "demo")}
            {live && (refreshing ? " · " + t("loading") : checked && <>
              <span className="visually-hidden"> · {ux("checked")}</span>
              {" · "}{checked.toLocaleTimeString(lang, {hour:"2-digit", minute:"2-digit"})}
            </>)}
          </small>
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
            <div className="scopes" role="group" aria-label={t("collections")} onKeyDown={moveFocus}>
              {areas.map(s => (
                <button key={s} data-scope={s} aria-pressed={scope === s} onClick={() => switchScope(s)}>
                  {t(s === "all" ? "edition" : s)}
                  {s === "updates" && updates > 0 && <b>{updates}</b>}
                </button>
              ))}
            </div>
            <label className="scope-picker">
              <span aria-hidden="true">{detail ? t("collections") : listLabel}{!detail && scope === "updates" && updates > 0 ? " · " + updates : ""}</span>
              <select aria-label={t("collections")} value={detail ? "" : scope} onChange={e => switchScope(e.target.value as Scope)}>
                {detail && <option value="" disabled>{t("collections")}</option>}
                {areas.map(s => <option value={s} key={s}>
                  {t(s === "all" ? "edition" : s)}{s === "updates" && updates > 0 ? " · " + updates : ""}
                </option>)}
              </select>
            </label>
              {live && (
                <div className="feed-tools">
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
                    title={scope === "all" && refinements.sort !== "default" ? ux("default") : t("order")}
                    aria-label={scope === "all" && refinements.sort !== "default" ? ux("default") : t("order")}
                    aria-pressed={scope === "all" && refinements.sort !== "default" ? refinements.sort === "newest" : profile.chronological}
                    onClick={() => {
                      if (scope === "all" && refinements.sort !== "default")
                        refine({...refinements, sort: "default"});
                      else patch({ chronological: !profile.chronological });
                    }}
                  >
                    <Clock3 size={17} />
                  </button>
                  <button
                    title={checked ? ux("checked") + " · " + checked.toLocaleString(lang) : t("refresh")}
                    aria-label={t("refresh")}
                    aria-describedby="refresh-time"
                    disabled={busy}
                    onClick={load}
                  >
                    <RotateCw className={refreshing ? "spin" : ""} size={17} />
                  </button>
                </div>
              )}
            <div className={"find" + (query ? " has-query" : "")} role="search" aria-label={t("search")}>
              <label>
                <Search size={16} aria-hidden />
                <input
                  type="search"
                  ref={queryInput}
                  aria-keyshortcuts="Alt+/"
                  onKeyDown={e => {
                    if (e.nativeEvent.isComposing) return;
                    if (e.key === "Escape" && query) {
                      e.preventDefault();
                      clear();
                      setQuery("");
                    }
                    if (e.key === "Enter" && feed.length) {
                      e.preventDefault();
                      if (detail) clear();
                      requestAnimationFrame(() => document.querySelector<HTMLElement>(".reader-list .card, .front-grid button")?.focus());
                    }
                  }}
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
              <button type="button" className="search-tips" aria-label={ux("help")} title={ux("help")}
                aria-expanded={tips} aria-controls="query-tips" onClick={() => showTips(!tips)}>?</button>
            </div>
            <div className="search-help" hidden={!tips} id="query-tips">
              <p>{readerCopy(lang)("tipsSearch")}</p>
              <div>{['"Roma centro"', 'Roma OR Milano', '-calcio', 'host:example.org', 'origin:ANSA'].map(value =>
                <button key={value} onClick={() => {
                  clear();
                  setQuery([query.trim(), value].filter(Boolean).join(" "));
                  showTips(false);
                  queryInput.current?.focus();
                }}><code>{value}</code></button>)}</div>
              <small>{ux("keyboard")}</small>
            </div>
          </div>
        )}
        {edition && !detail && scope === "following" && (
          <WatchSettings
            soften={live && !!profile.soften}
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
            soften={live && !!profile.soften}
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
            {emptyResults}
          </>
        ) : (
          <div className={"layout " + (detail ? "opened" : "")}>
            <aside aria-labelledby="collection-title">
              <div className="line list-heading">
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
                <EditionFilters lang={lang} topics={topics} stories={filtered} count={feed.length}
                  value={refinements} change={refine} multiple={multiOnly ? settingsText(lang)("multiple") : ""}
                  clearMultiple={() => onlyMultiple(false)}
                  failures={failedFeeds(edition).length}>
                  {live && <>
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
                  </>}
                </EditionFilters>
              )}
              {live && !multiOnly && scope === "all" && country === "all" && !query &&
                !!edition.social?.length && <SocialDesk soften={live && !!profile.soften} explore={discover} posts={edition.social} events={events} lang={lang} choose={choose}/>}
              {scope === "updates" && feed.length > 0 && (
                <div className="brief-note">
                  <small>
                    {t(profile.paused ? "pausedNote" : "inboxNote")}
                  </small>
                </div>
              )}
              {scope === "saved" && (
                <div hidden={!feed.length} className="brief-note">
                  <ExportSaved
                    key={lang + "-" + live}
                    stories={feed}
                    events={events}
                    lang={lang}
                    live={live}
                    history={profile.exports}
                    soften={live && !!profile.soften}
                    onDownload={(downloaded) => {
                      setProfile((p) => ({
                        ...p,
                        exports: recordExport(p, downloaded),
                      }));
                    }}
                  />
                </div>
              )}
              {!detail && alert}
              {emptyResults}
              <ol className="reader-list" role="list">
                {cards.map((e, index) => (
                  <li key={e.id}>
                    <button
                      key={e.id}
                      className="card"
                      id={"card-" + index}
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
                        {scope === "saved" && needsExport(e, profile.exports) &&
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
                          e.summary && e.summary.trim() !== e.title.trim() &&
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
              {feed.length > 40 && <div className="batch">
                <small>{cards.length} / {feed.length}</small>
                {limit < feed.length && <button onClick={() => {
                  setLimit(limit + 40);
                  focusRegion("card-" + limit);
                }}>{ux("more")}</button>}
                <button onClick={() => focusRegion("collection-title")}>{ux("top")}</button>
              </div>}
            </aside>
            {subduedPreview && story && (
              <article>
                <button onClick={() => choose(story.id)}>{t("reveal")}</button>
              </article>
            )}
            {story && !subduedPreview && (
              <article ref={pane} aria-labelledby="story-title">
                <button
                  className={detail ? "back back-brief" : "back"}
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
                  {live && (localOnly || !edition.route) && discover(undefined,story.id)}
                  {edition.route && !localOnly && (
                    <div>
                      <Ask
                        api={api}
                        key={JSON.stringify([story.id,lang,story.version,profile.paused,account?.id])}
                        learnKey={profile.paused ? undefined : styleKey(account?.id)}
                        last={earlier?.at}
                        event={story}
                        exhausted={live && !!budget && budget.spent>=budget.limit}
                        fallbackView={live ? discover(undefined,story.id) : undefined}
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
                <div className="tabs" onKeyDown={moveFocus} role="group" aria-label={t("readerView")}>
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
                    !localOnly && (!live || story.claims.length>0 || originCount({sources:modelSources(story)})>=2) &&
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
                {detail && <div className="story-footer">
                  <button onClick={() => focusRegion("story-title")}>{ux("top")}</button>
                  {position >= 0 && feed.length > 1 && <>
                    <button disabled={!position} onClick={() => choose(feed[position - 1].id)}>← {t("previousStory")}</button>
                    <small>{position + 1} / {feed.length}</small>
                    <button disabled={position + 1 >= feed.length} onClick={() => choose(feed[position + 1].id)}>{t("nextStory")} →</button>
                  </>}
                </div>}
              </article>
            )}
          </div>
        )}
      </main>
      {manage && edition?.sources && (
        <SourcePanel
          lang={lang}
          settings={edition.sources}
          save={saveSources}
          close={() => setManage(false)}
          t={t}
        />
      )}
      {edition && settings && (
        <Settings
          appearance={() => appearance.current?.()}
          openAccount={() => accountPanel.current?.()}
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
