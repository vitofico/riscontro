import { useEffect, useRef, useState } from "react";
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
  useImpressions,
  useReading,
  type Scope,
} from "./profile";
import { Artwork, Print } from "./Artwork";
import {
  date,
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
import { watched, matchWatch } from "./watch";
import { authText } from "./authCopy";
import { importedProfile, isLanguage, local, useSync } from "./sync";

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
  const [country, setCountry] = useState<(typeof countries)[number]>("all");
  const [selected, select] = useState(linkId);
  const [manage, setManage] = useState(false);
  const [detail, showDetail] = useState(!!linkId());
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
    pass,
  } = useProfile(account);
  const sync = useSync(account, profile, lang, (next) => {
    patch({
      ...next,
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
      watch: watched(combine(profile.watch, guest.watch)),
      pins: combine(profile.pins, guest.pins),
      read: { ...guest.read, ...profile.read },
    });
    setGuest(null);
  }
  const [scope, setScope] = useState<Scope>("all");
  const [query, setQuery] = useState("");
  const [unsupported, markUnsupported] = useState("");
  const [copied, markCopied] = useState(false);
  const [previous, setPrevious] = useState<
    (typeof profile.read)[string] | undefined
  >(profile.read[linkId()]);
  const { ordered, reasons } = rank(edition?.live ? events : [], snapshot);
  const discovered = profile.chronological
    ? rank(events, { ...snapshot, chronological: false }).reasons
    : reasons;
  const discoveries = new Set(
    [...discovered].filter(([, r]) => r === "discover").map(([id]) => id),
  );
  const [windowMode, setWindowMode] = useState<DeskWindow>("today");
  const [minutes, setMinutes] = useState<Minutes>(5);
  const mode =
    profile.paused && (windowMode === "blind" || windowMode === "catchUp")
      ? "today"
      : windowMode;
  const daily =
    scope === "briefing"
      ? briefing(selectWindow(events, snapshot, mode), snapshot, minutes)
      : null;
  const picks = daily && fit(daily.stories, minutes);
  const feed = search(
    filterStories(picks ?? (edition?.live ? ordered : events), country),
    scope,
    query,
    profile,
    discoveries,
  );
  const story = detail ? events.find((e) => e.id === selected) : feed[0];
  const match = story && matchWatch(profile.watch, story);
  const missing = detail && edition && !events.some((e) => e.id === selected);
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
  const earlier = detail ? previous : story && profile.read[story.id];
  const newer =
    earlier &&
    story &&
    story.sources.filter((s) => !earlier.ids.includes(s.id));
  const prepIds = (daily ? feed : ordered).slice(0, 5).map((e) => e.id);
  const thread = story ? timeline(events, story) : [];
  const before = story && thread.filter((e) => e.date < story.date).at(-1);
  const after = story && thread.find((e) => e.date > story.date);
  const toPrepare = live
    ? events.filter((e) => prepIds.includes(e.id))
    : events.slice(0, 3);
  useImpressions(feed, pass, daily && !detail ? "front" : "list");
  useReading(detail && !missing && !profile.paused ? story : undefined, engage);
  function allowed() {
    if (needsToken && !token) {
      modal.current?.showModal();
      return false;
    }
    return true;
  }
  function clear() {
    if (linkId()) history.pushState(null, "", "/");
    rerank();
    showDetail(false);
    select("");
    setTab("compare");
    cite("");
    markCopied(false);
  }
  function jump(id: string) {
    cite(id);
    setTab("sources");
    if (story) engage(story, 0.25);
    requestAnimationFrame(() => document.getElementById("evidence")?.focus());
  }
  useEffect(() => {
    function back() {
      select(linkId());
      showDetail(!!linkId());
      setTab("compare");
      cite("");
      markCopied(false);
      setPrevious(profile.read[linkId()]);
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
      if (result.live && !profile.initialized)
        patch({
          initialized: true,
          pins: profile.pins.length
            ? profile.pins
            : (result.defaultCountries ?? []),
        });
      else rerank();
      setEdition(result);
      const linked = result.events.find((e) => e.id === linkId());
      if (linked && profile.read[linked.id]?.version !== linked.version)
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
    setPrevious(profile.read[id]);
    open(item);
    markCopied(false);
    if (linkId() !== id)
      history.pushState(null, "", "/?story=" + encodeURIComponent(id));
    select(id);
    showDetail(true);
    setTab("compare");
    cite("");
    if (!busy) setError(undefined);
    setPrepared(false);
    requestAnimationFrame(() => {
      pane.current?.focus({ preventScroll: true });
      window.scrollTo(0, 0);
    });
  }
  async function saveSources(muted: string[]) {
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
    if (needsToken && !token) {
      modal.current?.showModal();
      return;
    }
    run(async () => {
      setEdition(
        await api<Edition>("prepare", {
          lang,
          ids: live ? prepIds : undefined,
          token: needsToken ? token : undefined,
        }),
      );
      setPrepared(true);
    });
  }
  function generate(event: Story) {
    if (needsToken && !token) {
      modal.current?.showModal();
      return;
    }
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
    <button
      className="prep"
      disabled={busy}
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
  );
  return (
    <>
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
              disabled={busy || !budget}
              onClick={() => modal.current?.showModal()}
            >
              <SlidersHorizontal size={17} />
              <span>{t("ai")}</span>
              {budget && (
                <b>
                  {budget.spent}/{budget.limit}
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
        <nav className="wrap">
          {countries.map((c) => (
            <button
              key={c}
              aria-pressed={country === c}
              onClick={() => {
                clear();
                setScope("all");
                setQuery("");
                setCountry(c);
                select("");
                setTab("compare");
                cite("");
                showDetail(false);
              }}
            >
              {t(c)}
            </button>
          ))}
          <small>{edition && t(live ? "live" : "demo")}</small>
        </nav>
      </header>
      <main className="wrap">
        {sync.failed && (
          <div className="sync-warning" role="alert">
            {a("syncError")} <button onClick={sync.retry}>{t("retry")}</button>
          </div>
        )}
        {edition && (
          <div className="filter">
            <div className="scopes">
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
                      setCountry("all");
                      setQuery("");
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
            <div className="find">
              <label>
                <Search size={16} />
                <input
                  type="search"
                  value={query}
                  aria-label={t("search")}
                  placeholder={t("search")}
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
        {edition && !detail && scope === "following" && (
          <WatchSettings
            watch={profile.watch}
            lang={lang}
            change={(watch) => patch({ watch })}
          />
        )}
        {edition?.route && !detail && (
          <AskEdition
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
            {t("unknown")} <button onClick={clear}>{t("back")}</button>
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
              <h2>
                <Newspaper size={20} />
                {t("briefing")}
              </h2>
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
              paused={!!profile.paused}
            />
            {!feed.length && <p className="empty">{t("emptyFeed")}</p>}
          </>
        ) : (
          <div className={"layout " + (detail ? "opened" : "")}>
            <aside>
              <div className="line">
                <h2>
                  <Newspaper size={20} />
                  {t(
                    scope === "all"
                      ? profile.chronological && live
                        ? "latest"
                        : "edition"
                      : scope,
                  )}
                </h2>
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
                    onClick={() => downloadSaved(feed, events, lang, live)}
                  >
                    <Download size={16} /> {t("offline")} · {feed.length}
                  </button>
                  <small>{t("fileNote")}</small>
                </div>
              )}
              {!detail && alert}
              {!feed.length && (
                <p className="empty">
                  {t(
                    !events.length
                      ? "noFeeds"
                      : scope === "updates" && !query
                        ? profile.following.length || profile.watch.length
                          ? "caughtUp"
                          : "followPrompt"
                        : "emptyFeed",
                  )}
                </p>
              )}
              {feed.map((e) => (
                <button
                  key={e.id}
                  className="card"
                  data-story={e.id}
                  aria-current={e.id === story?.id}
                  onClick={() => choose(e.id)}
                >
                  <div>
                    <div className="kicker">
                      {t(e.country)} <i /> {e.topic}
                    </div>
                    {daily && <b>{t(daily.reasons.get(e.id) ?? "edition")}</b>}
                    {scope === "updates" && (
                      <b>
                        {t(development(profile, e).label)}{" "}
                        {development(profile, e).count || ""}
                      </b>
                    )}
                    <strong lang={live ? e.sources[0]?.lang : lang}>
                      {e.title}
                    </strong>
                    {daily &&
                      (e.claims.find((claim) => claim.kind === "overview")
                        ?.text ||
                        e.summary) && (
                        <span className="brief-summary">
                          {e.claims.find((claim) => claim.kind === "overview")
                            ?.text ?? e.summary}
                        </span>
                      )}
                    <small>
                      {date(e.date, lang)} <i />{" "}
                      {originCount(e) === 0
                        ? t("institutionsOnly")
                        : e.sources.length === 1
                          ? t("oneSource")
                          : e.sources.length + " " + t("sources").toLowerCase()}
                    </small>
                  </div>
                  {live ? <Print id={e.id} /> : <Artwork id={e.id} small />}
                </button>
              ))}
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
            {story && (
              <article ref={pane} tabIndex={-1}>
                <button
                  className={daily && detail ? "back back-brief" : "back"}
                  onClick={() => {
                    clear();
                    window.scrollTo(0, 0);
                  }}
                >
                  <ArrowLeft size={17} />
                  {t("back")}
                </button>
                {detail && alert}
                <div className="kicker">
                  {t(story.country)} <i /> {story.topic}{" "}
                  <time>{date(story.date, lang)}</time>
                </div>
                {match && (
                  <span className="watch-match">
                    {t("watchReason")} · {match}
                  </span>
                )}
                <h1 lang={live ? story.sources[0]?.lang : lang}>
                  {story.title}
                </h1>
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
                    {story.summary}
                  </p>
                )}
                {!live && <Artwork id={story.id} />}
                <div className="actions">
                  <button
                    aria-pressed={profile.saved.includes(story.id)}
                    onClick={() =>
                      setProfile({
                        ...profile,
                        saved: toggle(profile.saved, story.id),
                      })
                    }
                  >
                    <Bookmark size={16} />
                    {t(
                      profile.saved.includes(story.id) ? "unsave" : "saveStory",
                    )}
                  </button>
                  <button
                    aria-pressed={followsThread(profile, story)}
                    onClick={() =>
                      setProfile({
                        ...profile,
                        following: followsThread(profile, story)
                          ? profile.following.filter(
                              (id) =>
                                ![story.id, ...story.timeline].includes(id),
                            )
                          : [...profile.following, story.id],
                      })
                    }
                  >
                    <Bell size={16} />
                    {t(followsThread(profile, story) ? "unfollow" : "follow")}
                  </button>
                  <button
                    onClick={async () => {
                      const url =
                        location.origin +
                        "/?story=" +
                        encodeURIComponent(story.id);
                      try {
                        await navigator.clipboard.writeText(url);
                        markCopied(true);
                      } catch {
                        window.prompt(t("copy"), url);
                      }
                    }}
                  >
                    <Link2 size={16} />
                    {t(copied ? "copied" : "copy")}
                  </button>
                </div>
                {live && (
                  <ReasonPanel
                    key={story.id}
                    t={t}
                    reason={
                      (daily?.reasons ?? reasons).get(story.id) ?? "edition"
                    }
                    paused={profile.paused}
                    adjust={(n) => engage(story, n)}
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
                        ← {t("previousStory")} · {date(before.date, lang)}
                      </button>
                    )}
                    {after && (
                      <button
                        title={after.title}
                        onClick={() => choose(after.id)}
                      >
                        {t("nextStory")} · {date(after.date, lang)} →
                      </button>
                    )}
                  </div>
                )}
                <div className="tabs">
                  {Object.entries(tabs).map(([id, Icon]) => (
                    <button
                      key={id}
                      aria-pressed={id === tab}
                      onClick={() => {
                        if (id !== tab) engage(story, 0.2);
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
                {tab === "compare" && (
                  <>
                    <Headlines key={story.id} story={story} jump={jump} t={t} />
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
                {tab === "sources" &&
                  refs.map((s, i) =>
                    i < story.sources.length || s.id === citation ? (
                      <Evidence
                        key={s.id}
                        s={s}
                        lang={lang}
                        index={i}
                        active={s.id === citation}
                        onVisit={() => engage(story, 0.5)}
                      />
                    ) : null,
                  )}
                {tab === "history" &&
                  (thread.length > 1 ? (
                    thread.map((e) => (
                      <button
                        className="event"
                        key={e.id}
                        disabled={e.id === story.id}
                        onClick={() => {
                          setCountry("all");
                          choose(e.id);
                        }}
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
                          {date(e.date, lang)}
                        </time>
                        <strong lang={live ? e.sources[0]?.lang : lang}>
                          {e.title}
                          <Evolution story={e} lang={lang} />
                        </strong>
                      </button>
                    ))
                  ) : (
                    <section>{t("empty")}</section>
                  ))}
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
          onClose={() => modal.current?.querySelector("form")?.reset()}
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
                modal.current?.close();
              });
            }}
          >
            <progress max={budget.limit || 1} value={budget.spent} />
            <p>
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
                    defaultValue={token}
                  />
                </label>
                <small>{t("hint")}</small>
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
            <h3>{account ? a("sync") : t("local")}</h3>
            <small>{account ? a("syncNote") : t("privacy")}</small>
            <small>{t("disclosure")}</small>
            {live && (
              <>
                <h4>{t("pin")}</h4>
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
              </>
            )}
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
                !Object.keys(profile.read).length &&
                !Object.keys(profile.signals).length
              }
              onClick={() => {
                forget();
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
