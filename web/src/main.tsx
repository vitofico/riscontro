import { Verification } from "./Verification";
import { ContinueList, eventReports, FolioMenu, FolioDate, FolioNav, FolioStory, StoryList } from "./Folio";
import { QuietReader, QuietEntry, Questions } from "./QuietReader";
import { readingPlan, finishPart, type ReadingPlan } from "./quiet";
import { Explore } from "./Explore";
import { archiveDay, editionPaths, editionTopic, eventTopic, pairLeads, topicIndex, topicMap, type MapSelection } from "./topicMap";
import { EventGraph, PreviousDevelopment, singleBackground } from "./EventGraph";
import { editionHeadline } from "./data";
import { catchUp, briefSource, editorialStories, InsightLine, todayRows, TopicLinks } from "./Today";
import { deskCopy } from "./deskCopy";
import { unfinished, useProgress } from "./progress";
import { ReturnNews } from "./ReturnNews";
import { FollowUntil } from "./FollowUntil";
import { Recovery } from "./Recovery";
import { failureLabel, temporary } from "./failure";
import {coveredBy} from "./profile";
import {elapsedUpdates, dateTime} from "./data";
import { diagnostics, suggestions, suggestOrigins, withOrigin, searchHit } from "./query";
import { ReadingBar } from "./ReadingBar";
import { focusRegion, moveFocus } from "./navigation";
import { EditionFilters, CardStatus, ReadCheck, readingState } from "./EditionFilters";
import { editionCopy } from "./editionCopy";
import { constrain, initialRefinements, refineEdition, refinementCount, relaxations, topicLabels } from "./editionFilter";
import { SocialDesk, Signal } from "./SocialDesk";
import {styleKey, readingCopy, durations, speedCopy, type ReadingReply, type ReadingTurn} from "./reading";
import { Newspapers } from "./Newspapers";
import { Settings, languages } from "./Settings";
import { settingsText } from "./settingsCopy";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  X,
  Ellipsis,
  ArrowUp,
  ArrowRight,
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
  Settings as SettingsIcon,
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
  sectionLabel,
  linkLabel,
} from "./evidence";
import { ReferenceDirectory } from "./ReferenceDirectory";
import { ReportList } from "./ReportList";
import { AbsentStories } from "./AbsentStories";
import { studio } from "./studioCopy";
import { Claims, Discovery, Evidence, restoreCitation } from "./Reader";
import { AppearanceControl } from "./AppearanceControl";
import { EvidenceLens, Evolution, FrontPage } from "./FrontPage";
import {
  selectWindow,
  type Minutes,
  type Window as DeskWindow,
} from "./desk";
import { timedBriefing, development } from "./briefing";
import { Headlines, ReasonPanel, SourcePanel } from "./BriefingTools";
import { needsExport, recordExport } from "./exportSelection";
import { ExportSaved } from "./ExportSaved";
import { indexReports, evidenceFor } from "./readerEvidence";
import { readerCopy } from "./readerCopy";
import {
  useProfile,
  rank,
  search,
  updated,
  activeThread,
  followEnd,
  toggleFollow,
  threadIds,
  bookmarked,
  toggleSaved,
  withSaved,
  storyIds, successors, linkedStory,
  lastRead,
  useImpressions,
  useReading,
  type Scope,
} from "./profile";
import { Artwork } from "./Artwork";
import {
  calendarDay,
  cardDate,
  dateLabel,
  published,
  preview,
  reportingDate,
  storyDay,
  sensitive,
  filterStories,
  originLink,
  leadSource,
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
import { coverageIndex, groupStories, CoverageLabel } from "./EventCoverage";
import "./briefing.css";
import "./navigation.css";
import "./frontPage.css";
import { AccountButton, AuthGate, type Access } from "./Auth";
import { WatchSettings, AskEdition } from "./coverageTools";
import { WatchConflict } from "./WatchConflict";
import { watched, cleanWatches, matchWatches } from "./watch";
import { authText } from "./authCopy";
import {
  followRules,
  importedProfile,
  local,
  readingLanguage,
  useSync,
} from "./sync";

const tabs = { compare: Scale, sources: BookOpen, history: History };
const primaryScopes: Scope[] = ["all", "explore", "briefing", "saved"];
const scopes: Scope[] = [
  "all",
  "explore",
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
type AskedFrom = "article" | "question";
// An AI request for one story. The reader can open another one meanwhile.
type StoryRequest = { id: string; title: string; preview: boolean; at?: AskedFrom };
// "at" is set while the message belongs beside the control of that story.
type Failure = { label: Label; refresh?: boolean; title?: string; id?: string; at?: AskedFrom };
type RunOptions = { sequence?: number; story?: Story; at?: AskedFrom; quiet?: boolean; refresh?: boolean };
const staleAfter = 15 * 60_000;
const panels = { search: "story-search", filters: "filter-panel", more: "edition-tools" };

function FailureNotice({ children }: { children: React.ReactNode }) {
  const node = useRef<HTMLParagraphElement>(null);
  // The answer area can move when a failure changes the edition.
  useEffect(() => { node.current?.scrollIntoView({ block: "nearest" }); }, []);
  return <p ref={node} className="alert" role="alert">{children}</p>;
}

function App({ access }: { access: Access }) {
  const { account, api } = access;
  const saved = account
    ? (account.initial.profile?.language ?? local("riscontro.login.language"))
    : local("language");
  const [lang, updateLang] = useState<Language>(() => readingLanguage(saved));
  const a = authText(lang);
  const t = translate(lang);
  const [edition, setEdition] = useState<Edition>();
  const [prior, setPrior] = useState<Map<string, Story>>(new Map());
  const [country, setCountry] = useState<(typeof countries)[number]>("all");
  const [selected, select] = useState(linkId);
  const [manage, setManage] = useState(false);
  const detail = !!selected;
  const returnAnchor = useRef<{ question?: string; id: string; episode?: string; order: string[] }>(undefined);
  const [selectedTab, setTab] = useState<keyof typeof tabs>();
  const [citation, cite] = useState("");
  const [opened, setOpened] = useState<Set<string>>(new Set());
  const [selectedClaim, setSelectedClaim] = useState<{
    story: Story;
    claim: Claim;
    anchor: string;
  }>();
  const [prepared, setPrepared] = useState<string>();
  const [error, setError] = useState<Failure>();
  const [running, setRunning] = useState<StoryRequest>();
  const [ready, setReady] = useState<StoryRequest>();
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
    progress,
    open,
    engage,
    original,
    pass,
    storageFailed,
  } = useProfile(account);
  const sync = useSync(account, profile, lang, (next) => {
    patch({
      ...next,
      rules: next.rules,
      positions: next.clearAt!==profile.clearAt || !Object.keys(next.read).length && Object.keys(profile.read).length ? {} : profile.positions,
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
      watchRules:cleanWatches(watched(combine(profile.watch,guest.watch)),{...guest.watchRules,...profile.watchRules}),
      pins: combine(profile.pins, guest.pins),
      read: {
        ...profile.read,
        ...Object.fromEntries(Object.entries(guest.read).filter(
          ([id, cursor]) => !profile.read[id] || cursor.at > profile.read[id].at,
        )),
      },
    });
    setGuest(null);
  }
  const topics = useMemo(() => topicLabels(events), [events]);
  const [scope, setScope] = useState<Scope>("all");
  const [mapSelection, setMapSelection] = useState<MapSelection>({topic:eventTopic});
  const coverLink = useRef<{id:string; edge:string; top:number; key:number} | undefined>(undefined);
  const [query, setQuery] = useState("");
  const issues=diagnostics(query);
  const [relevance,setRelevance]=useState(false);
  const titleFirst={en:"Title matches first",it:"Prima i titoli",es:"Primero los títulos",fr:"Titres en premier",de:"Titel zuerst"}[lang];
  const queryInput = useRef<HTMLInputElement>(null);
  const [refinements, refine] = useState(initialRefinements);
  const ux = editionCopy(lang);
  const [checked, refreshed] = useState<Date>();
  const [refreshing, setRefreshing] = useState(false);
  const [limit, setLimit] = useState(40);
  const [coverTools, setCoverTools] = useState(false);
  const [ending, setEnding] = useState<"auto" | "review" | "finish">("auto");
  const [allStories, showAllStories] = useState(false);
  const archivePosition = useRef<{limit:number;top:number;session:string} | null>(null);
  const [panel, setPanel] = useState<keyof typeof panels | null>(null);
  const filtersButton = useRef<HTMLButtonElement>(null);
  const [resetCount, resetConversations] = useState(0);
  const sessionKey = JSON.stringify([account?.id, lang, profile.paused, profile.clearAt, profile.retention, edition?.sources?.muted, resetCount]);
  const quietKey = sessionKey + String(!!profile.soften);
  const [sessionPlan,startQuiet] = useState<{key:string; plan:ReadingPlan; cover?:boolean}>();
  const session = sessionPlan?.key === quietKey ? sessionPlan : undefined;
  const readingFurther = !!session?.cover && detail;
  const quiet = readingFurther ? undefined : session?.plan;
  const conversations = useMemo(() => new Map<string, ReadingTurn[]>(), [sessionKey]);
  const drafts = useMemo(() => new Map<string, string>(), [sessionKey]);
  const [moreStory, setMoreStory] = useState("");
  const [sourceHost, setSourceHost] = useState<HTMLDivElement | null>(null);
  const [tips, showTips] = useState(false);
  function setLang(next: Language) {
    if (next === lang) return;
    markUnsupported("");
    setMoreStory("");
    setEdition(undefined);
    // A translated label is not portable across editions without its canonical key.
    refine(f => f.topic && !events.some(e => e.topic_key === f.topic || e.tag_keys?.includes(f.topic)) ? {...f, topic: ""} : f);
    updateLang(next);
  }
  useEffect(() => {
    function keyboard(e: KeyboardEvent) {
      if (e.ctrlKey || e.metaKey || e.repeat || e.isComposing || e.defaultPrevented ||
          document.querySelector("dialog[open], [aria-modal=true]")) return;
      const target = e.target instanceof Element ? e.target : undefined;
      if (e.key === "Escape" && panel) {
        // The first Escape clears a search, closes a native list or a selection.
        if (panel === "search" && query || target?.closest("select") ||
            target instanceof HTMLInputElement && target.type === "search" && target.value ||
            document.querySelector(".passage-actions:not([hidden])")) return;
        e.preventDefault();
        setPanel(null);
        const toggle = document.querySelector<HTMLElement>(`button[aria-controls="${panels[panel]}"]`);
        if (toggle?.getClientRects().length) toggle.focus();
        else document.querySelector<HTMLElement>(".folio-nav [aria-haspopup]")?.focus();
        return;
      }
      // The slash sits on another key, often with Shift, outside US keyboards.
      if (e.key !== "/" && !(e.altKey && e.code === "Slash") ||
          target?.closest("input, textarea, select, [contenteditable=true]")) return;
      e.preventDefault();
      setPanel("search");
      requestAnimationFrame(() => queryInput.current?.focus());
    }
    document.addEventListener("keydown", keyboard);
    return () => document.removeEventListener("keydown", keyboard);
  }, [panel, query]);
  const [unsupported, markUnsupported] = useState("");
  const [copied, markCopied] = useState("");
  const [copySequence, countCopies] = useState(0);
  const [settingsNotice, showSettingsNotice] = useState<string>();
  const [announcement, announce] = useState("");
  useEffect(()=>{
    // Only move keyboard focus when its current action becomes disabled.
    let last:HTMLButtonElement|undefined;
    function remember(event:FocusEvent){
      last=event.target instanceof HTMLButtonElement?event.target:undefined;
    }
    const observer=new MutationObserver(records=>{
      const button=last;
      if(!button?.isConnected||!button.disabled||!records.some(r=>r.target===button))return;
      last=undefined;
      if(document.activeElement!==button && document.activeElement!==document.body)return;
      const group=button.closest('[role="group"],.actions,.bulk,.passage-controls')??button.parentElement;
      const buttons=[...(group?.querySelectorAll<HTMLButtonElement>("button")??[])];
      const i=buttons.indexOf(button);
      if(i<0)return;
      [...buttons.slice(i+1),...buttons.slice(0,i).reverse()].find(b=>!b.disabled&&b.getClientRects().length)?.focus();
    });
    observer.observe(document.body,{attributes:true,attributeFilter:["disabled"],subtree:true});
    document.addEventListener("focusin",remember);
    return ()=>{observer.disconnect();document.removeEventListener("focusin",remember)};
  },[]);

  const [anchor, setAnchor] = useState("");
  const [needsCredential, promptCredential] = useState(false);
  const [previous, setPrevious] = useState<
    (typeof profile.read)[string] | undefined
  >(profile.read[linkId()]);
  useEffect(()=>{
    if(profile.clearAt)setPrevious(value=>value && value.at<=profile.clearAt! ? undefined : value);
  },[profile.clearAt]);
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
  const [windowMode, setWindowMode] = useState<DeskWindow>(()=>!profile.paused&&Object.keys(profile.read).length?"catchUp":"today");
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
    profile.paused && (windowMode==="changes"||windowMode === "blind" || windowMode === "catchUp")
      ? "today"
      : windowMode;
  // Apply the active filters before selecting the time-limited briefing.
  // The minute lets a story appear once its publication time has passed.
  const minute = Math.floor(Date.now() / 60_000);
  const candidates = useMemo(() =>
    scope === "briefing"
      ? selectWindow(events, snapshot, mode)
      : edition?.live
        ? ordered
        : events, [scope, events, snapshot, mode, edition?.live, ordered, minute]);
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
  const hints=tips?suggestions(events):null;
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
  const graphIndex = useMemo(() => {
    if (scope !== "explore") return;
    const visible = profile.soften ? filtered.filter(s => !sensitive(s)) : filtered;
    return topicIndex(visible, undefined, edition?.editorial);
  }, [scope, filtered, profile.soften, edition?.editorial]);
  const graph = useMemo(() => graphIndex && topicMap(graphIndex, mapSelection), [graphIndex, mapSelection]);
  const daily = useMemo(() =>
    scope === "briefing" ? timedBriefing(filtered, snapshot, minutes) : null,
    [scope, filtered, snapshot, minutes, day]);
  const sorted = scope === "all" && refinements.sort !== "default";
  const newestFirst = sorted ? refinements.sort === "newest" : profile.chronological;
  const grouping = scope === "all" && !query.trim();
  const eventList = grouping || scope === "updates" || scope === "following" || (scope === "all" && !!query.trim());
  const matchingReports = daily ? daily.stories : scope === "all" ? refineEdition(filtered, profile,
    grouping ? {...refinements,unread:false} : refinements) : filtered;
  // The format of the edition determines navigation, independently of
  // whether the current view is the short selection, a filter or an archive.
  const folio = !!edition?.editorial;
  const dailyIndex = edition?.editorial;
  const dailyView = !!edition?.live && grouping && !allStories && country === "all" &&
    !multiOnly && !refinementCount(refinements);
  const editionDay = dailyView ? dailyIndex?.day : undefined;
  const grouped = useMemo(() => coverageIndex(eventList ? matchingReports : [],profile,editionDay),
    [eventList,matchingReports,profile,editionDay]);
  const allGroups = useMemo(() => coverageIndex(detail ? events : [],profile),[detail,events,profile]);
  const baseFeed = eventList ? groupStories(matchingReports,grouped,profile,
    scope === "updates" || scope === "all" && refinements.unread, edition?.live === true,
    dailyView && dailyIndex ? new Set(dailyIndex.items.map(item=>item.lead)) : undefined) : matchingReports;
  const editionRows = grouping && !sorted && !profile.chronological && baseFeed.some(s=>s.insight)
    ? !edition?.live ? {rows:baseFeed, count:Math.min(3,baseFeed.length)} : todayRows(baseFeed,grouped,true) : undefined;
  const byDay=folio && grouping && !dailyView;
  const feed=useMemo(()=>{
    if (byDay) {
      const days=new Map<string,Story[]>();
      for (const row of editionRows?.rows ?? baseFeed) {
        const date=archiveDay(row);
        if (!days.has(date)) days.set(date,[]);
        days.get(date)!.push(row);
      }
      return [...days.keys()].sort().reverse().flatMap(date=>days.get(date)!);
    }
    if (graph) return graph.rows;
    if (editionRows) return editionRows.rows;
    if(!relevance||!query.trim())return baseFeed;
    const scores=new Map(baseFeed.map(s=>[s,Number(!!searchHit(s,query)?.title)]));
    return [...baseFeed].sort((a,b)=>scores.get(b)!-scores.get(a)!);
  },[relevance,query,baseFeed,editionRows,graph,byDay]);
  function whyMatched(event:Story, id:string){
    if(!query.trim()||profile.soften&&sensitive(event))return;
    const hit=searchHit(event,query);
    if(!hit||hit.title&&!hit.synonym&&!hit.label)return;
    return <small className="search-hit" id={id}>
      {hit.label&&hit.label+" · "}{hit.synonym&&hit.synonym+" → "}
      {hit.before}<mark>{hit.word}</mark>{hit.after}
    </small>;
  }
  // Saved feed ordering applies to All stories. A returning reader still
  // gets the server's edition on Today, even with newest-first enabled.
  const frontPage = dailyView && (!!dailyIndex || !!editionRows) && feed.length > 0;
  const followingPage = !!dailyIndex && scope==="following" && !detail;
  const story = detail
    ? linkedStory(events,selected)
    : folio || frontPage ? undefined : feed[0];
  const view = useRef({ detail, story: story?.id });
  view.current = { detail, story: story?.id };
  const here = (item: StoryRequest) =>
    view.current.story === item.id && (view.current.detail || item.preview);
  useEffect(() => {
    setError((old) => old?.at ? undefined : old);
    setReady((old) => old && here(old) ? undefined : old);
    // A draft stays with its story only until another one is opened.
    if (selected) for (const id of drafts.keys()) if (id !== story?.id) drafts.delete(id);
  }, [selected]);
  const elsewhere = running ? !here(running) && running : ready;
  const failure = error && <FailureNotice key={error.label}>
    {error.title && error.title + " · "}{t(error.label)}
    {error.refresh && <>{" "}<button disabled={busy} onClick={load}>{t("refresh")}</button></>}
  </FailureNotice>;
  const failedAt = error?.at && error.id === story?.id ? error.at : undefined;
  const [watchHidden, setWatchHidden] = useState(false);
  const match =
    !watchHidden && story && matchWatches(profile.watch, story,profile.watchRules).join(" · ");
  const missing = detail && edition && !story;
  const homeLabel = events.some(event => event.insight) ? "today" : "edition";
  const listLabel = t(scope === "all" ? edition?.live && !frontPage && profile.chronological ? "latest" : homeLabel : scope);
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
  const focused = folio && detail;
  const tab = selectedTab ?? (focused ? "sources" : "compare");
  const thread = story ? timeline(events, story) : [];
  const refs = story
    ? [
        ...story.sources,
        ...thread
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
  const modelSources = (e: Story) =>
    e.sources.filter((s) => !s.social && !s.local_only);
  const localOnly = story && !modelSources(story).length;
  const [cap,capPreparation]=useState(5);
  const preparationList = live ? feed
    .filter(
      (e) =>
        originCount({ sources: modelSources(e) }) >= 2 &&
        (scope !== "all" || storyDay(e) === day),
    )
    .slice(0, 5) : events.slice(0, 3);
  const toPrepare=preparationList.slice(0,cap);
  const followedId =
    story && threadIds(story).find((id) => profile.following.includes(id));
  const rule = followedId ? profile.rules?.[followedId] : undefined;
  const followEnded = story && followEnd(profile, story);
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
  const lead = story && leadSource(story);
  const activeGroup = story?.episode ? allGroups.get(story.episode.key) : undefined;
  const previewGroup = !detail && story?.episode ? grouped.get(story.episode.key) : undefined;
  const summary = story?.insight?.edition?.detail || (story && story.summary_kind !== "related" && story.summary_kind !== "metadata" && story.summary?.trim() !== story.title.trim() ? story.summary?.trim() : "");
  const extract = live && lead && (lang !== "it" || lead.lang === lang) && !lead.social && lead.text?.trim() !== lead.title.trim() ? lead.text?.trim() : "";
  const singleReport = live && story?.sources.length === 1 && !story.claims.length;
  function storyPassage(text: string) {
    if (!live || !story?.sources.length || story.sources.some(s => s.local_only || s.social))
      return undefined;
    return !story.display_lang || story.sources.some(s => s.title === text || s.text?.trim() === text)
      ? "original" : "translated";
  }
  const originalUrl = lead && !lead.social && originLink(lead.url);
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
  useLayoutEffect(() => {
    const saved=archivePosition.current;
    if (scope==="all" && allStories && saved?.session===sessionKey) {
      archivePosition.current=null;
      setLimit(saved.limit);
      requestAnimationFrame(()=>window.scrollTo({top:saved.top,behavior:"instant"}));
    } else setLimit(40);
  }, [lang, country, scope, query, multiOnly, refinements]);
  const selectedRows = useMemo(() => {
    if (!frontPage) return feed.slice(0,limit);
    const selected = editorialStories(feed,grouped,dailyIndex);
    if (!dailyIndex || profile.paused) return selected;
    // Partition the original five without filling completed slots.
    return selected.sort((a,b)=>Number(cardState(a)==="read")-Number(cardState(b)==="read"));
  },[feed,frontPage,grouped,dailyIndex,limit,profile]);
  function cardState(item:Story) {
    const group = item.episode && grouped.get(item.episode.key);
    if (!group || unfinished(profile,item)) return readingState(profile,item);
    return group.caughtUp ? "read" : group.updates.length ? "updated" : undefined;
  }
  const cover = frontPage && folio && !detail;
  const linkedRows = useMemo(()=>{
    if (!frontPage || !dailyIndex) return;
    const eligible = (s:Story) => !profile.soften || !(sensitive(s) ||
      s.episode && grouped.get(s.episode.key)?.members.some(sensitive));
    const links=dailyIndex.connections.filter(edge=>[edge.from,edge.to].every(id=>
      selectedRows.some(s=>s.id===id && eligible(s))));
    const paired = pairLeads(selectedRows,{...dailyIndex,connections:links},s=>!profile.paused && cardState(s)==="read");
    // Related reading may sit outside the five. Require both endpoints to be
    // visible in Explore and never add the extra story to edition progress.
    const extraIds = new Set(dailyIndex.items.flatMap(item=>item.related ? [item.related.to] : []));
    const related = new Map<string,{key:string;topic:string}>();
    if (extraIds.size) {
      const visible = filtered.filter(s=>extraIds.has(s.id) || selectedRows.includes(s)).filter(eligible);
      for (const path of editionPaths(visible,dailyIndex)) {
        if (extraIds.has(path.b.id) && !paired.pairs.has(path.a.id)) related.set(path.a.id,path);
      }
    }
    return {...paired,related};
  },[selectedRows,frontPage,dailyIndex,profile,grouped,filtered]);
  const cards = linkedRows?.ordered ?? selectedRows;
  const finishedCount = frontPage ? cards.filter(item => cardState(item) === "read").length : 0;
  const visibleEvents = useMemo(()=> profile.soften ? events.filter(s=>!sensitive(s)) : events, [profile.soften,events]);
  // A shared brief can cite a sibling outside Saved or the current filter.
  const previewMembers = useMemo(() => {
    if (detail || !story?.insight?.brief) return;
    const key = story.episode?.key;
    return key ? visibleEvents.filter(s => s.episode?.key === key) : [story];
  }, [detail, story, visibleEvents]);
  const previewSources = previewMembers?.flatMap(s => s.sources);
  const citations = story?.insight?.brief?.sources;
  const showBrief = citations && (detail || (citations.length > 0 &&
    citations.every(id => briefSource(previewSources ?? [], id))));
  const questionProps = {lang,events:visibleEvents,saved:profile.questions ?? [],
    update:(questions:NonNullable<typeof profile.questions>)=>patch({questions})};
  const plan = useMemo(()=> {
    if (!grouping || detail) return undefined;
    const selection = frontPage ? cards : feed;
    const rows = profile.soften ? selection.filter(s=>!sensitive(s) &&
      !(s.episode && grouped.get(s.episode.key)?.members.some(sensitive))) : selection;
    return readingPlan(rows,grouped,profile);
  },[grouping,detail,feed,grouped,profile,frontPage,cards]);
  // Marking an item read can reorder Recent or remove it from Unread.
  // Keep the entry sequence until the reader returns to the live list.
  const [sequence, setSequence] = useState<string[]>([]);
  const readingOrder = useMemo(() => {
    const ids = new Set(events.map(e => e.id));
    return sequence.filter(id => ids.has(id));
  }, [sequence, events]);
  const order = readingOrder.length ? readingOrder : feed.map(item => item.id);
  const position = story ? order.indexOf(story.id) : -1;
  const followingStory = detail && position >= 0 && position + 1 < order.length
    ? events.find(item => item.id === order[position + 1]) : undefined;
  useImpressions(graph ? [] : daily ? feed : cards, pass, graph ? "map" : daily && !detail ? "front" : "list");
  useReading(!quiet && detail && !missing && !profile.paused ? story : undefined, engage);
  const remembered = useRef(new WeakMap<ReadingTurn,number>());
  // Freeze membership for the visit. A refresh during reading must not clear a later step.
  const readingSnapshot = useRef<{key:string, rows:Story[], undone?:boolean}>({key:"",rows:[]});
  const visit = detail && story ? JSON.stringify([story.id, story.version, profile.paused]) : "";
  if (readingSnapshot.current.key !== visit)
    readingSnapshot.current = {key:visit, rows:activeGroup?.members ??
      (!live && story ? events.filter(s=>story.timeline.includes(s.id)) : [])};
  useProgress(detail && !missing && !profile.paused ? story : undefined,
    !!(quiet || readingSnapshot.current.undone || busy || panel || settings || manage || citation || (selectedTab && selectedTab!=="compare") || moreStory), (item,pos)=>{
      const turns = conversations.get(JSON.stringify([item.id,item.version]));
      const turn = turns?.at(-1);
      if (pos?.article && turn) remembered.current.set(turn,pos.at);
      // When a cached article expires, let the free preview count again.
      // A reader must never need another generation to finish a story.
      if (!pos && turn?.article && unfinished(profile,item)?.article && !document.getElementById("story-answer")) return;
      progress(item,pos?.article&&turn?.receipt?{...pos,receipt:turn.receipt}:pos, readingSnapshot.current.rows);
    });
  function allowed() {
    if (needsToken && !token) {
      promptCredential(true);
      showSettings(true);
      return false;
    }
    return true;
  }
  function clear() {
    startQuiet(undefined);
    setSelectedClaim(undefined);
    if (linkId() || history.state?.tools) history.replaceState(null, "", "/");
    rerank();
    setMoreStory("");
    setSequence([]);
    select("");
    setTab(undefined);
    cite("");
    markCopied("");
  }
  function focusArticle(item?:Story) {
    requestAnimationFrame(() => {
      const heading = document.getElementById("story-title");
      if (!heading) return;
      const pos = item && unfinished(profile,item);
      const turn = item && conversations.get(JSON.stringify([item.id,item.version]))?.at(-1);
      if (pos?.article && turn && (remembered.current.get(turn)===pos.at || !!pos.receipt && turn.receipt===pos.receipt)) {
        const node = pane.current?.querySelectorAll<HTMLElement>('p[id^="answer-ref-text-"]')[pos.paragraph];
        if (node) {
          node.focus({preventScroll:true});
          node.scrollIntoView({block:"center"});
          return;
        }
      }
      heading.focus({ preventScroll: true });
      pane.current?.scrollIntoView({ block: "start" });
      if (heading.getBoundingClientRect().top >= window.innerHeight)
        heading.scrollIntoView({ block: "start" });
    });
  }
  function focusCard() {
    requestAnimationFrame(() => {
      if (document.getElementById("edition-complete")) return;
      const cards = new Map<string, HTMLElement>();
      for (const node of document.querySelectorAll<HTMLElement>("[data-story]"))
        if (!node.closest(".network-archive") || !cards.has(node.dataset.story!)) cards.set(node.dataset.story!, node);
      // Reading a story can move it, or replace it with another report of its
      // event. Then continue at the nearest story of the list it came from.
      const { id = "", episode, order = [], question } = returnAnchor.current ?? {};
      if (question) {
        const link = document.getElementById(question);
        const questions = link?.closest("details");
        if (link && questions) {
          questions.open = true;
          link.focus();
          return;
        }
      }
      const at = order.indexOf(id);
      const next = [...order.slice(at + 1), ...order.slice(0, Math.max(0, at)).reverse()].find(other => cards.has(other));
      const card = cards.get(id) ??
        (episode && document.querySelector<HTMLElement>('[data-episode="' + CSS.escape(episode) + '"]')) ??
        (next && cards.get(next));
      const target = (history.state?.tools && document.querySelector<HTMLElement>("#edition-tools .edition-answer h2")) ||
        card || document.getElementById("collection-title");
      const archive = target?.closest(".network-archive") as HTMLDetailsElement | null;
      if (archive) archive.open=true;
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
  function showEvidence() {
    const report = document.getElementById("evidence");
    const drawer = report?.closest("details.sources-drawer");
    if (drawer instanceof HTMLDetailsElement) drawer.open = true;
    report?.focus();
  }
  // React can commit the sources tab after the next animation frame.
  // Wait for the selected report to mount before opening its drawer.
  useLayoutEffect(() => {
    if (tab === "sources" && citation) showEvidence();
  }, [tab, citation, story?.id]);
  const lastReport=useRef<{story:string;scroll:number;pane:number;target:HTMLElement|null}|undefined>(undefined);
  function jump(id: string, from = "", claim?: Claim) {
    lastReport.current=tab==="sources"&&story?{story:story.id,scroll:window.scrollY,pane:pane.current?.scrollTop??0,target:document.activeElement as HTMLElement}:undefined;
    setSelectedClaim(
      claim && story ? { story, claim, anchor: from } : undefined,
    );
    setOpened((previous) => new Set([...previous, id]));
    setAnchor(from);
    cite(id);
    setTab("sources");
    if (story) engage(story, 0.25);
    if (tab === "sources" && citation === id) showEvidence();
  }
  useEffect(() => {
    function back() {
      if (restoreCitation()) return;
      startQuiet(current => current?.cover ? current : undefined);
      setSelectedClaim(undefined);
      setMoreStory("");
      select(linkId());
      const state = history.state;
      const view = state?.view;
      setTab(view === "history" || view === "sources" || view === "compare" ? view : undefined);
      cite(state?.citation ?? "");
      setAnchor(state?.anchor ?? "");
      markCopied("");
      const restored = linkedStory(events,linkId());
      setPrevious(restored ? lastRead(profile, restored) : undefined);
      setPanel(state?.tools ? "more" : null);
      if (linkId()) {
        if (!state?.fromBackground) focusArticle();
        if(Number.isFinite(state?.scrollY)) requestAnimationFrame(()=>requestAnimationFrame(()=>{
          if(history.state?.scrollY!==state.scrollY)return;
          if(pane.current) pane.current.scrollTop=state.scrollPane??0;
          window.scrollTo({top:state.scrollY,behavior:"instant"});
          if (state.fromBackground) {
            const origin = document.getElementById("background-story") ?? document.getElementById("story-title");
            origin?.focus({preventScroll:true});
          }
        }));
        if (state?.citation) requestAnimationFrame(showEvidence);
        else if (state?.sourcesOpen && (view === "history" || view === "sources")) requestAnimationFrame(() => {
          const drawer = pane.current?.querySelector<HTMLDetailsElement>(".sources-drawer");
          if (drawer) drawer.open = true;
        });
      } else if (scope==="explore" && coverLink.current && state?.editionOrigin===coverLink.current.key) {
        const {id,top} = coverLink.current;
        switchScope("all");
        requestAnimationFrame(()=>{
          const lead = document.querySelector<HTMLElement>('.folio-headline[data-story="'+CSS.escape(id)+'"]');
          const origin = lead?.closest(".folio-entry")?.querySelector<HTMLElement>(".folio-joint") ?? lead;
          window.scrollTo({top,behavior:"instant"});
          origin?.focus({preventScroll:true});
          if (origin && (origin.getBoundingClientRect().top<0 || origin.getBoundingClientRect().bottom>innerHeight-72))
            origin.scrollIntoView({block:"center"});
        });
      } else if (coverLink.current && state?.editionPath===coverLink.current.key && scope!=="explore") {
        setMapSelection({edge:coverLink.current.edge, origin:coverLink.current.id});
        switchScope("explore");
        focusRegion("collection-title");
      } else if (!readingFurther) {
        rerank();
        focusCard();
      }
    }
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  }, [profile.read, events, readingFurther, scope]);
  const loadSequence = useRef(0);
  // "current" turns false once a newer edition was asked for. A late result
  // belongs to the old one, which can be in another language.
  async function run(action: (current: () => boolean) => Promise<void>,
      { sequence = loadSequence.current, story: item, at, quiet, refresh }: RunOptions = {}) {
    const current = () => sequence === loadSequence.current;
    const request = item && {
      id: item.id, preview: !detail, at,
      title: live && profile.soften && sensitive(item) ? t("clipWatch") : item.title,
    };
    let replaced = false;
    setBusy(true);
    setError(undefined);
    setPrepared(undefined);
    // A refreshed list keeps the notice of an answer that is ready.
    if (!refresh) setReady(undefined);
    setRunning(request);
    try {
      await action(current);
      if (request && !quiet && current() && !here(request)) setReady(request);
    } catch (e) {
      if (!current()) return;
      if (edition && !settings && !refresh) {
        try {
          const fallback = await api<Edition>("edition?lang=" + lang);
          if (!current()) return;
          setEdition(fallback);
          replaced = true;
        } catch {
          /* Keep the last edition offline. */
        }
      }
      if (!current()) return;
      const label = failureLabel(e, edition?.managed);
      setError({
        label, refresh: label === "stale" && !replaced,
        ...(request && (here(request) ? { id: request.id, at } : { title: request.title })),
      });
    } finally {
      if (current()) {
        setBusy(false);
        setRunning(undefined);
      }
    }
  }
  const loadStarted = useRef(0);
  function load() {
    const sequence = ++loadSequence.current;
    loadStarted.current = Date.now();
    document.documentElement.lang = lang;
    try {
      if (!account) localStorage.setItem("language", lang);
    } catch {
      /* session only */
    }
    setRefreshing(true);
    run(async (current) => {
      const request = () => api<Edition>("edition?lang=" + lang);
      const result = await request().catch(async (failure) => {
        if (!temporary(failure)) throw failure;
        await new Promise(resolve => setTimeout(resolve, 1000));
        if (!current()) throw failure;
        return request();
      });
      if (!current()) return;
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
        patch((p) => ({
          initialized: true,
          pins: p.pins.length ? p.pins : (result.defaultCountries ?? []),
        }));
      else rerank();
      setEdition(result);
      const linked = linkedStory(result.events,linkId());
      if (linked) {
        setPrevious(lastRead(profile, linked));
        open(linked);
      }
      if (
        !result.live &&
        !result.route &&
        result.budget.automatic &&
        result.budget.limit &&
        !result.events.some((e) => e.claims.length)
      ) {
        const prepared = await api<Edition>("prepare", { lang });
        if (current()) setEdition(prepared);
      }
    }, { sequence, refresh: true }).finally(() => {
      if (sequence === loadSequence.current) setRefreshing(false);
    });
  }
  useEffect(load, [lang]);
  useEffect(() => {
    if (!busy && edition?.live && !edition.events.length) {
      const timer = window.setTimeout(load, 15000);
      return () => clearTimeout(timer);
    }
  }, [edition, busy]);
  const overdue = useRef(false);
  const latestLoad = useRef(load);
  latestLoad.current = load;
  const revisit = useRef((_?: Event) => {});
  revisit.current = (event) => {
    // Coming back fires several events. Let one of them ask. The end of an
    // outage is a single event, and a reader without an edition waits for it.
    if (document.hidden || busy || edition && Date.now() - loadStarted.current < 5000) return;
    overdue.current = edition ? !!checked && Date.now() - checked.getTime() > staleAfter
      : !!error && event?.type === "online";
    if (!overdue.current || detail || coverTools || panel || settings || manage ||
        document.querySelector("dialog[open], [aria-modal=true]") ||
        // New stories would cut off the briefing that is being read aloud.
        window.speechSynthesis?.speaking) return;
    overdue.current = false;
    load();
  };
  useEffect(() => {
    const returned = (event: Event) => revisit.current(event);
    window.addEventListener("focus", returned);
    window.addEventListener("online", returned);
    document.addEventListener("visibilitychange", returned);
    return () => {
      window.removeEventListener("focus", returned);
      window.removeEventListener("online", returned);
      document.removeEventListener("visibilitychange", returned);
    };
  }, []);
  // The reader came back with something open. Refresh once that is closed.
  useEffect(() => {
    if (overdue.current) revisit.current();
  }, [detail, coverTools, panel, settings, manage, busy, quiet]);
  function choose(id: string, question?: string, fromBackground = false) {
    const item = events.find((e) => e.id === id);
    if (!item) return;
    if (detail && item.id === story?.id) {
      focusArticle();
      return;
    }
    setSelectedClaim(undefined);
    if (!detail) {
      const order = (frontPage ? cards : feed).map(item => item.id);
      returnAnchor.current = { id, episode: item.episode?.key, order, question };
      setSequence(frontPage && dailyIndex && !profile.paused
        ? [id,...cards.filter(row=>row.id!==id && cardState(row)!=="read").map(row=>row.id)] : order);
    }
    setPanel(null);
    setCoverTools(false);
    setMoreStory("");
    setPrevious(lastRead(profile, item));
    open(item);
    markCopied("");
    if (linkId() !== id) {
      const depth = detail ? history.state?.listDepth : 0;
      history.replaceState(
        { ...history.state, scrollY:window.scrollY, scrollPane:pane.current?.scrollTop,
          fromBackground, sourcesOpen:!!pane.current?.querySelector(".sources-drawer[open]"),
          tools: !detail && panel === "more", view: tab, citation, anchor: anchor.startsWith("claim-ref-") ? anchor : "" },
        "",
      );
      history.pushState(
        { listDepth: depth == null ? undefined : depth + 1, returnToReading: fromBackground },
        "",
        "/?story=" + encodeURIComponent(id),
      );
    }
    select(id);
    setTab(undefined);
    cite("");
    if (!busy) setError(undefined);
    setPrepared(undefined);
    focusArticle(item);
  }
  async function saveSources(muted: string[]) {
    setPrior(new Map());
    await api("me/sources", { muted });
    resetConversations(n => n + 1);
    clear();
    setPrepared(undefined);
    setError(undefined);
    markUnsupported("");
    // Never leave stale excluded headlines on screen after a successful write.
    setManage(false);
    setEdition(undefined);
    // The language can have changed on another device during the write.
    latestLoad.current();
  }
  const candidate = live && edition?.managed && edition.route && budget &&
    budget.spent < budget.limit && budget.prepared < Math.floor(budget.limit * budget.automatic / 100)
    ? preparationList.find(e => !conversations.has(JSON.stringify([e.id,e.version])) &&
      !(profile.soften && sensitive(e)) &&
      modelSources(e).some(s=>!s.context_only && !s.clipped_title && s.title.trim().split(/\s+/).length>=3)) : undefined;
  function prepareArticle(event: Story) {
    run(async (current) => {
      const question = [readingCopy[lang].explore,durations.short].join(" · ");
      const result = await api<ReadingReply>("events/"+encodeURIComponent(event.id)+"/prepare-article", {
        lang, version:event.version, question, reading:{web:true,article:{style:"news",depth:"short"}},
      });
      if (!current()) return;
      setEdition(old=>old && {...old,skipped:[],budget:result.budget});
      if (!result.claims.length || result.version!==event.version) {
        setPrepared(readingCopy[lang].unverified);
        return;
      }
      const key = JSON.stringify([event.id,event.version]);
      conversations.set(key,[{article:true,question,claims:result.claims,background:result.background,coverage:result.coverage}]);
      if (conversations.size>5) conversations.delete(conversations.keys().next().value!);
      setPrepared(profile.soften && sensitive(event) ? t("clipWatch") : event.title);
    }, { story: event, quiet: true });
  }
  function prepare() {
    if (!allowed()) return;
    run(async (current) => {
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
      if (!current()) return;
      setEdition(result);
      const ready = new Set(result.events.filter(e => e.claims.length).map(e => e.id));
      setPrepared(toPrepare.filter(e => ready.has(e.id)).length + " / " + toPrepare.length);
    });
  }
  function generate(event: Story) {
    if (!allowed()) return;
    run(async (current) => {
      const result = await api<{ claims: Claim[]; budget: Budget }>(
        "events/" + encodeURIComponent(event.id) + "/syntheses",
        { lang, version: event.version, token: needsToken ? token : undefined },
      );
      if (!current()) return;
      markUnsupported(result.claims.length ? "" : JSON.stringify([event.id,event.version]));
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
    }, { story: event });
  }
  const areas = scopes.filter(s => live || (s !== "discover" && s !== "briefing"));
  const updates = useMemo(() =>
    new Set(search(filterStories(events, country), "updates", query, profile, discoveries)
      .map(e=>e.episode?.key ?? e.id)).size,
    [events, country, query, profile, discoveries]);
  function filterOrigins(only: boolean) {
    if (detail) clear();
    onlyMultiple(only);
  }
  function switchScope(next: Scope) {
    setCoverTools(false);
    setEnding("auto");
    clear();
    setPanel(null);
    if (scope==="all" && folio) {
      archivePosition.current=next!=="all" && allStories && !query && !detail
        ? {limit,top:window.scrollY,session:sessionKey} : null;
    }
    showAllStories(next==="all" && archivePosition.current?.session===sessionKey);
    setScope(next);
  }
  async function copyQuery() {
    try {
      await navigator.clipboard.writeText(query);
      markCopied("search");
      countCopies((count) => count + 1);
    } catch {
      queryInput.current?.focus();
      queryInput.current?.select();
    }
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
  const constraints = { country, refinements, multiOnly: live && multiOnly };
  const found = !feed.length && !detail ? search(events, "all", query, profile, discoveries) : [];
  const relax = scope === "all" ? relaxations(found, profile, constraints)[0] : undefined;
  // The same search in the whole edition, with the filters that apply there.
  const elsewhereCount = scope !== "all" && query.trim() ? constrain(found, profile, constraints).length : 0;
  const emptyResults = !feed.length && !detail && (
    <div className="empty recovery">
      <p>{!events.length ? t("noFeeds") : constrained ? t("emptyFeed") :
        scope === "saved" && !profile.saved.length ? ux("noSaves") : scope === "recent" ? (profile.paused ? t("pausedNote") : ux("noHistory")) :
        scope === "updates" || scope === "following" ? (!profile.following.length && !profile.watch.length ? t("followPrompt") :
          scope === "updates" ? t("caughtUp") : ux("noFollowed")) :
        t("emptyFeed")}</p>
      {relax && <button onClick={() => {
        setCountry(relax.next.country as typeof country);
        onlyMultiple(relax.next.multiOnly);
        refine(relax.next.refinements);
        focusRegion("collection-title");
      }}>× {relax.field === "country" ? t(country) : relax.field === "multiOnly" ? settingsText(lang)("multiple") : ux(relax.field)} · {relax.count}</button>}
      {elsewhereCount > 0 && <button onClick={() => {
        switchScope("all");
        focusRegion("collection-title");
      }}>{t(homeLabel)} · {elsewhereCount}</button>}
      {constrained ? <button onClick={resetResults}>{ux("clearAll")}</button> :
        daily && mode !== "today" ? <button onClick={() => setWindowMode("today")}>{t("today")}</button> :
        scope !== "all" ? <button onClick={() => {
          switchScope(scope === "updates" ? "following" : "all");
          focusRegion("collection-title");
        }}>{t(scope === "updates" ? "following" : homeLabel)}</button> :
        <button disabled={busy} onClick={load}>{t("refresh")}</button>}
    </div>
  );
  const inEdition = folio && frontPage;
  const done = inEdition && !profile.paused && cards.length > 0 && cards.length === finishedCount;
  const showEnding = cover && !coverTools && (ending === "finish" || (done && ending === "auto"));
  useEffect(() => { setEnding("auto"); }, [sessionKey, dailyIndex?.day]);
  useEffect(() => {
    if (!done) setEnding(value=>value==="review" ? "auto" : value);
  }, [done]);
  useLayoutEffect(() => {
    if (showEnding && !quiet && !panel) {
      window.scrollTo({top:0,behavior:"instant"});
      document.getElementById("edition-complete")?.focus({preventScroll:true});
    }
  }, [showEnding, quiet, panel]);
  const readingNavigation = detail && !readingFurther && !graph?.path && <div className="story-footer">
    <button className="back-top" aria-label={ux("top")} title={ux("top")}
      onClick={() => focusRegion("story-title")}><ArrowUp size={18}/></button>
    {position >= 0 && order.length > 1 && !inEdition && <>
      <button disabled={!position} onClick={() => choose(order[position - 1])}>← {t("previousStory")}</button>
      <small>{position + 1} / {order.length}</small>
      {(followingStory || !frontPage) && <button className="next-story" disabled={!followingStory}
        onClick={() => followingStory && choose(followingStory.id)}>
        {t("nextStory")} →
        {followingStory && <strong lang={followingStory.display_lang || followingStory.sources[0]?.lang}>
          {profile.soften && sensitive(followingStory) ? t("clipWatch") : followingStory.title}
        </strong>}
      </button>}
    </>}
    {inEdition && followingStory && <button className="folio-next" onClick={()=>choose(followingStory.id)}>
      {ux("quietNext")} · {profile.soften && sensitive(followingStory) ? t("clipWatch") :
        followingStory.insight?.edition?.section || followingStory.topic} <ArrowRight size={17}/>
    </button>}
    {done && position >= 0 && !followingStory && <p className="folio-caught" role="status">✓ {ux("caught")}</p>}
    {inEdition && position >= 0 && !followingStory &&
      <button className="folio-next" onClick={()=>{
        clear();
        setEnding(profile.paused ? "finish" : "auto");
        window.scrollTo(0,0);
      }}>{ux("finishEdition")} →</button>}
    {!inEdition && frontPage && position >= 0 && position === order.length - 1 &&
      <button className="next-story" onClick={()=>{ clear(); focusCard(); }}>
        {ux("editionEnd")}<strong>← {t(homeLabel)}</strong>
      </button>}
  </div>;
  const bookNav = folio && !detail;
  const showMenu = bookNav && panel === "more";
  function openPanel(value: keyof typeof panels) {
    setCoverTools(false);
    setPanel(value);
    requestAnimationFrame(()=>{
      if (value==="search") queryInput.current?.focus();
      else document.getElementById(panels[value])?.querySelector<HTMLElement>("button:not([disabled])")?.focus();
      window.scrollTo(0,0);
    });
  }
  const CollectionHeading = detail ? "h2" : "h1";
  const alert = prepared ? (
    <div className="notice" role="status">
      {t("done")} {prepared}
      {edition?.skipped?.map(({id,reason})=>{
        const item=events.find(e=>e.id===id);
        if(!item||item.claims.length)return null;
        const prior={en:"Previously attempted",it:"Già tentato",es:"Intento anterior",fr:"Déjà essayé",de:"Bereits versucht"}[lang];
        return <p key={id}>{profile.soften&&sensitive(item)?t("clipWatch"):item.title} · {reason==="previous_attempt"?prior:t(reason==="invalid_evidence"?"unsupported":reason==="model"?"managedError":reason)}</p>;
      })}
    </div>
  ) : (
    !failedAt && failure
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
        {live&&preparationList.length>1&&<label>{t("ready")}
          <select disabled={busy} value={toPrepare.length} onChange={e=>capPreparation(Number(e.target.value))}>
            {preparationList.map((item,i)=><option value={i+1} key={item.id}>{i+1}</option>)}
          </select></label>}
        <small id="prep-guidance">{t("prepNote")}</small>
      </details>
      {candidate && <details className="prepare-reading">
        <summary>{speedCopy[lang].prepare}</summary>
        <p>{candidate.title}</p>
        <small>{speedCopy[lang].cost}</small>
        <button type="button" className="prep" disabled={busy}
          onClick={()=>prepareArticle(candidate)}>{speedCopy[lang].prepare}</button>
      </details>}
    </div>
  );
  const discover = (post: import("./data").Article) =>
    <Discovery key={JSON.stringify([sessionKey, post.id])}
      post={post} lang={lang} api={api} t={t} available={!!edition?.route} exhausted={!!budget && budget.spent>=budget.limit}
      allowed={allowed} busy={busy} run={action => void run(action)} token={needsToken ? token : ""}
      onBudget={budget=>setEdition(old=>old && {...old,budget})}/>;
  // Keep the original reading action, source selection, price and consent together.
  // Other reporting is available for inspection only. Keep the claim
  // references and the sources eligible for synthesis scoped to the lead.
  const background = focused && story ? singleBackground(story, visibleEvents) : undefined;
  const reporting = focused && story ? eventReports(story,visibleEvents,dailyIndex) : [];
  const sourceCount = new Set([...(story?.sources ?? []), ...reporting].map(s=>s.id)).size;
  const readStatus = story && detail && (
    <div className="read-state">
      <span role="status"><CardStatus story={story} profile={profile} lang={lang} state={readingState(profile, story)} reader/></span>
      {!profile.paused && readingState(profile,story)==="read" &&
        <button className="undo-read" onClick={()=>{
          readingSnapshot.current.undone=true;
          focusRegion("story-title");
          const ids=[story,...readingSnapshot.current.rows].flatMap(storyIds);
          patch(p=>{
            const read={...p.read};
            for (const id of ids) if (read[id]?.at===profile.read[id]?.at) delete read[id];
            return {read};
          });
        }}>{deskCopy[lang].unread}</button>}
    </div>
  );
  const quietTools = story && detail && !(profile.soften && activeGroup?.members.some(sensitive)) && (
    <div className="quiet-tools">
      {!readingFurther && <button onClick={()=>startQuiet({key:quietKey,plan:readingPlan([story],allGroups,profile,true)})}>
        <BookOpen size={18} aria-hidden="true"/>{ux("quiet")}
      </button>}
      <Questions key={story.id} {...questionProps} story={story}/>
    </div>
  );
  const developmentGraph = background ? (
    <div className="previous-development">
      <div>
        <span>{t("backstory")}</span>
        <time>{reportingDate(background, lang)}</time>
        {background.sources[0].outlet}
      </div>
      <button id="background-story" lang={background.display_lang || background.sources[0].lang}
        onClick={() => choose(background.id, undefined, true)}>{background.title}</button>
    </div>
  ) : story && (detail || (live && previewGroup)) && (
    <EventGraph stepsOnly={focused} key={JSON.stringify([detail,story.id,profile.clearAt,profile.paused,profile.retention])}
      group={profile.soften && activeGroup?.members.some(sensitive) ? undefined : activeGroup}
      story={story} events={visibleEvents} lang={lang} open={choose}/>
  );
  const readingAction = edition && story && !subduedPreview ? (
    <Discovery
      key={JSON.stringify([story.id, story.version, sessionKey])}
      api={api} lang={lang} t={t} token={needsToken ? token : ""}
      managed={live && edition.managed} available={!!edition.route} exhausted={live && !!budget && budget.spent>=budget.limit}
      allowed={allowed} busy={busy} run={(action, at) => void run(action, { story, at })}
      pending={!!running?.at && running.id === story.id}
      failure={failedAt && { at: failedAt, notice: failure }}
      onBudget={budget => setEdition(old => old && { ...old, budget })}
      fallback={live ? story.id : undefined} privateOnly={!!localOnly}
      primary={{ event: story, eventSourcesListed: focused, sources: refs, jump, conversations, drafts,
        sourceSlot: focused && sourceHost && sourceCount ? {
          host: sourceHost, label: t("sources")+" · "+sourceCount,
        } : undefined,
        restore:detail&&account&&!profile.paused&&profile.retention!==0?(unfinished(profile,story)??true):undefined,
        learnKey: profile.paused ? undefined : styleKey(account?.id),
        onClearAnswer: () => {
          if (anchor.startsWith("answer-ref-")) {
            setSelectedClaim(undefined);
            setAnchor("");
          }
        }
      }}
    >
      {prior.has(story.id) && (
        <EvidenceChange
          story={story}
          old={prior.get(story.id)!}
          lang={lang}
        />
      )}
      <div className="tabs" onKeyDown={moveFocus} role="group" aria-label={t("readerView")}>
        {Object.entries(tabs).filter(([id]) =>
          (id !== "compare" || !singleReport) &&
          (id !== "history" || story.history_gap || (!background && thread.length > 1) || tab === "history")).map(([id, Icon]) => (
          <button
            key={id}
            aria-pressed={id === tab}
            aria-controls="story-panel"
            onClick={() => {
              if (id === tab) {
                if (!focused && singleReport && !citation) setTab("compare");
                return;
              }
              engage(story, 0.2);
              setTab(id as typeof tab);
              cite("");
            }}
          >
            <Icon size={17} />
            {t(id as typeof tab)}
            {id === "sources" && <b>{sourceCount}</b>}
          </button>
        ))}
      </div>
      <div
        id="story-panel"
        hidden={singleReport && tab === "compare"}
        role="region"
        aria-labelledby="panel-title"
      >
        <h2 className="visually-hidden" id="panel-title">
          {t(tab)}
        </h2>
        {singleReport && tab === "sources" && <Signal story={story} lang={lang} detail/>}
        {tab === "compare" && !singleReport && (
          <>
            {live && <Signal story={story} lang={lang} detail/>}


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
                  unsupported === JSON.stringify([story.id,story.version])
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

        {tab==="sources" && citation && lastReport.current?.story===story.id &&
          <button className="prep citation-return" onClick={()=>{
            const saved=lastReport.current;
            if(!saved)return;
            cite("");
            lastReport.current=undefined;
            requestAnimationFrame(()=>{
              if(pane.current)pane.current.scrollTop=saved.pane;
              window.scrollTo({top:saved.scroll,behavior:"instant"});
              (saved.target?.isConnected?saved.target:document.querySelector<HTMLElement>(".report-tools summary"))?.focus({preventScroll:true});
            });
          }}>← {({en:"Back to reports",it:"Torna alle fonti",fr:"Retour aux sources",es:"Volver a las fuentes",de:"Zurück zu den Quellen"})[lang]}</button>}
        {tab === "sources" && citation && anchor && (
          <button
            className="prep citation-return"
            onClick={() => returnToClaim(anchor)}
          >
            ← {t("returnClaim")}
          </button>
        )}
        {tab === "sources" && story.sources.some(s=>s.local_only) &&
          <small>{readerCopy(lang)("privatePapers")}</small>}
        {tab === "sources" && live && (
          <ReferenceDirectory story={story} lang={lang} />
        )}
        {tab === "sources" && (
          <ReportList key={story.id} reporting={reporting} used={story.claims.flatMap(c=>c.sources)} refs={refs} count={story.sources.length} citation={citation} lang={lang}>
            {(s, i) => (
              <Evidence
                key={s.id}
                s={s}
                lang={lang}
                index={i}
                numbered={!focused || citedBy.has(s.id) || s.id === citation}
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
        {tab==="history"&&story.series_id&&<details>
          <summary>{{it:"Stessa serie statistica",es:"Misma serie estadística",fr:"Même série statistique",en:"Same statistical series",de:"Gleiche statistische Reihe"}[lang]}</summary>
          {events.filter(s=>s.id!==story.id&&s.series_id===story.series_id).sort((a,b)=>published(b)-published(a)).map(e=>
            <button className="event" key={e.id} onClick={()=>choose(e.id)}>{reportingDate(e, lang)} · {e.title}</button>)}
        </details>}
        {tab==="history" && (story.history_gap || thread.length<story.timeline.length+1) && <p role="status">{{
          en:"History is incomplete. Some linked reports are unavailable.",
          it:"Cronologia incompleta. Alcune notizie collegate non sono disponibili.",
          es:"Historial incompleto. Faltan algunas noticias vinculadas.",
          fr:"Historique incomplet. Certains articles liés sont indisponibles.",
          de:"Unvollständiger Verlauf. Einige verknüpfte Meldungen fehlen."
        }[lang]}</p>}
        {tab==="history" && !!story.more_history?.length &&
          <details><summary>{({en:"More related stories",it:"Altre notizie correlate",es:"Más noticias relacionadas",de:"Weitere Meldungen",fr:"Autres articles liés"})[lang]}</summary>
            {events.filter(e=>story.more_history?.includes(e.id)).map(e=>
              <button key={e.id} className="event" onClick={()=>choose(e.id)}>{e.title}</button>)}
          </details>}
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
                      {reportingDate(e, lang)}
                      {elapsedUpdates(story,e,lang) && <> · Δ {elapsedUpdates(story,e,lang)}</>}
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
                      {coveredBy(profile,story)===e.id&&<small>{{en:"Reading this update covered the earlier story",it:"Questa lettura copre la notizia precedente",es:"Esta lectura cubre la noticia anterior",fr:"Cette lecture couvre le sujet précédent",de:"Diese Meldung deckt den früheren Bericht ab"}[lang]}</small>}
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
    </Discovery>
  ) : null;
  return (
    <>
      {session && <QuietReader events={visibleEvents} plan={session.plan} lang={lang} suspended={readingFurther}
        open={session.cover ? choose : undefined} close={() => {
        startQuiet(undefined);
        requestAnimationFrame(() => {
          if (document.activeElement === document.body) focusRegion("collection-picker");
        });
      }}
        complete={part=>setProfile(p=>finishPart(part,events,p))}/>}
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
        {copied === "search" && <span key={copySequence}>{studio[lang].copied}</span>}
      </div>
      <header hidden={focused} className={bookNav?"folio-mast":undefined}>
        <div className="bar wrap">
          <a className="brand" href="/" onClick={(event) => {
            if (!edition || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
            event.preventDefault();
            switchScope("all");
            focusRegion("collection-title");
          }}>
            <img src="/mark.svg" alt="" />
            Riscontro
          </a>
          {cover && !profile.paused && <div className="edition-progress" role="status">
            <span>{ux("readCount").replace("%1",String(finishedCount)).replace("%2",String(cards.length))}</span>
            <span aria-hidden="true">{cards.map((item,i)=><i key={item.id} data-read={i<finishedCount}/>)}</span>
          </div>}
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
              disabled={busy || !budget}
              onClick={() => showSettings(true)}
            >
              <SlidersHorizontal size={17} />
              <span>{settingsText(lang)("title")}</span>
            </button>
            {account && (
              <AccountButton
                openRef={accountPanel}
                lang={lang}
                access={access}
                syncing={sync.syncing} acknowledged={sync.acknowledged}
                failed={sync.failed} unsaved={sync.unsaved} retry={sync.retry}
                importData={guest ? importPrevious : undefined}
              />
            )}
          </div>
        </div>
      </header>
      <main id="reading" className={bookNav?"wrap folio-cover":focused?"wrap folio-detail":"wrap"} data-panel={panel || undefined} tabIndex={-1}>
        {bookNav && coverTools && <FolioMenu lang={lang} close={()=>setCoverTools(false)}>
          <div className="menu-list menu-shortcuts">
            <button onClick={()=>openPanel("search")}><Search/>{t("search")}</button>
            {areas.filter(s=>s==="saved" || s==="updates" || s==="recent").map(s=>{
              const Icon = s==="saved"?Bookmark:s==="recent"?History:Bell;
              return <button key={s} onClick={()=>{switchScope(s); window.scrollTo(0,0);}}>
                <Icon/>{t(s)}{s==="updates" && updates>0 && <small>{updates}</small>}
              </button>;
            })}
          </div>
          <div className="menu-list">
            {plan && <button onClick={()=>{
              setCoverTools(false);
              startQuiet({key:quietKey,plan,cover:!!cover});
            }}><BookOpen/>{ux("readEdition")}</button>}
            {areas.filter(s=>s==="briefing" || s==="discover").map(s=>
              <button key={s} onClick={()=>{switchScope(s); window.scrollTo(0,0);}}>
                {s==="briefing"?<Newspaper/>:<Sparkles/>}{t(s)}
              </button>)}
          </div>
          <div className="menu-list">
            <button onClick={()=>openPanel("filters")}><ListFilter/>{ux("refine")}</button>
            <button onClick={()=>openPanel("more")}><SlidersHorizontal/>{ux("tools")}</button>
            <button disabled={busy || !budget} onClick={()=>{setCoverTools(false);showSettings(true);}}>
              <SettingsIcon/>{settingsText(lang)("title")}</button>
            <label><Globe2/>{t("language")}
              <select value={lang} disabled={busy} onChange={e=>{
                setCoverTools(false);
                setLang(e.target.value as Language);
              }}>
                {Object.entries(languages).map(([id,name])=><option key={id} value={id}>{name}</option>)}
              </select>
            </label>
          </div>
        </FolioMenu>}
        {bookNav && <FolioNav active={scope} lang={lang} tools={coverTools}
          more={()=>setCoverTools(true)}
          go={where=>{
            if (where==="all" && scope==="explore" && coverLink.current &&
                history.state?.editionPath===coverLink.current.key) {
              history.back();
              return;
            }
            if(where==="all" && scope==="all" && constrained) resetResults();
            if(where==="explore") setMapSelection({topic:eventTopic});
            switchScope(where);
            window.scrollTo(0,0);
          }}/>}
        {settingsNotice !== undefined && (
          <p className="notice" role="status">
            {settingsNotice}
          </p>
        )}
        {storageFailed && !account && (profile.saved.length || profile.following.length || profile.watch.length) > 0 &&
          <p className="notice" role="status">{ux("notStored")}</p>}
        {sync.conflict && <WatchConflict key={JSON.stringify([sync.conflict.choices,sync.conflict.dates])}
          dates={sync.conflict.dates} choices={sync.conflict.choices} lang={lang} disabled={sync.syncing} resolve={sync.resolve}
          story={id => {
            const item = linkedStory(events, id);
            return {
              title: item && (live && profile.soften && sensitive(item) ? t("clipWatch") : item.title),
              date: profile.read[id]?.date ?? profile.savedDays?.[id],
            };
          }}/>}
        {sync.failed && !sync.conflict && (
          <div className="sync-warning" role="alert">
            {sync.failure==="size" ? ({
              en:"Too many saved items to sync. Reduce saved stories or follows and retry.",
              it:"Troppi elementi da sincronizzare. Riduci i salvataggi o i seguiti e riprova.",
              es:"Demasiados elementos. Reduce los guardados o seguimientos y vuelve a intentarlo.",
              fr:"Trop d’éléments. Réduisez les favoris ou les suivis et réessayez.",
              de:"Zu viele Einträge. Reduziere gespeicherte oder verfolgte Artikel und versuche es erneut."
            })[lang] : sync.failure==="conflict" ? ({
              en:"Another device changed your profile. Retry to merge your edits.",
              it:"Profilo cambiato su un altro dispositivo. Riprova per unire le modifiche.",
              es:"Otro dispositivo cambió el perfil. Reintenta para combinar los cambios.",
              fr:"Profil modifié sur un autre appareil. Réessayez pour fusionner les changements.",
              de:"Profil auf einem anderen Gerät geändert. Versuche die Zusammenführung erneut."
            })[lang] : a("syncError")} <button onClick={sync.retry}>{t("retry")}</button>
          </div>
        )}
        {edition && (
          <div className="filter" hidden={focused && !panel}>
            {bookNav && panel && <button className="close-edition-panel" aria-label={t("close")} onClick={()=>{
              setPanel(null);
              document.querySelector<HTMLElement>(".folio-nav [aria-haspopup]")?.focus();
            }}><X size={19}/></button>}
            <nav className="destinations" aria-label={t("collections")} onKeyDown={moveFocus}>
              {primaryScopes.filter(s => areas.includes(s)).map(s =>
                <button key={s} data-section={bookNav ? undefined : s} aria-current={s === scope ? "page" : undefined}
                  onClick={() => switchScope(s)}>{s === "all" ? t(homeLabel) : t(s)}</button>)}
            </nav>
            <label className="scope-picker" data-secondary={!primaryScopes.includes(scope)}>
              <span aria-hidden="true">{primaryScopes.includes(scope) ? bookNav ? t("collections") : ux("sections") : listLabel}{!detail && scope === "updates" && updates > 0 ? " · " + updates : ""}</span>
              <select id="collection-picker" aria-label={t("collections")} value={detail ? "" : scope} onChange={e => switchScope(e.target.value as Scope)}>
                {detail && <option value="" disabled>{t("collections")}</option>}
                {areas.map(s => <option value={s} key={s}>
                  {t(s === "all" ? homeLabel : s)}{s === "updates" && updates > 0 ? " · " + updates : ""}
                </option>)}
              </select>
            </label>
            <button className="open-search" aria-expanded={panel === "search" || !!query}
              aria-label={t("search")} aria-controls="story-search"
              onClick={() => {
                if (panel === "search" && !query) setPanel(null);
                else {
                  setPanel("search");
                  requestAnimationFrame(() => queryInput.current?.focus());
                }
              }}><Search size={19}/></button>
            <button ref={filtersButton} aria-expanded={panel === "filters"} aria-controls="filter-panel"
              title={ux("refine")} aria-label={ux("refine")}
              onClick={() => setPanel(panel === "filters" ? null : "filters")}>
              <ListFilter size={20}/><span>{ux("refine")}</span>
            </button>
            <button className="open-more" aria-label={ux("tools")} title={ux("tools")}
              aria-expanded={panel === "more"} aria-controls="edition-tools"
              onClick={() => setPanel(panel === "more" ? null : "more")}>
              <Ellipsis size={21}/><span>{ux("tools")}</span>
            </button>
            {plan && !daily && !frontPage && (
              <QuietEntry plan={plan} lang={lang} start={() => startQuiet({key: quietKey, plan})} />
            )}
            <div id="story-search" data-active={panel === "search" || !!query} className={"find" + (query ? " has-query" : "")} role="search" aria-label={t("search")}>
              <label>
                <Search size={16} aria-hidden />
                <input
                  type="search"
                  ref={queryInput}
                  aria-keyshortcuts="/"
                  onFocus={() => setPanel("search")}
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
                      requestAnimationFrame(() => document.querySelector<HTMLElement>(".folio-headline, .reader-list .card, .front-grid button, .map-story")?.focus());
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
                aria-expanded={tips && (panel === "search" || !!query)} aria-controls="query-tips" onClick={() => { setPanel("search"); showTips(!tips); }}>?</button>
            </div>
            <div className="search-help" hidden={!tips || (panel !== "search" && !query)} id="query-tips">
              <p>{readerCopy(lang)("tipsSearch")}</p>
              <label><input type="checkbox" checked={relevance} onChange={e=>setRelevance(e.target.checked)}/>{titleFirst}</label>
              {query && <div style={{overflowWrap:"anywhere"}}><code>{issues.preview}</code>
                <button onClick={copyQuery}>{copied === "search" ? studio[lang].copied : ({en:"Copy query",it:"Copia ricerca",es:"Copiar búsqueda",de:"Suche kopieren",fr:"Copier la recherche"})[lang]}</button></div>}
              <div>{hints?.values.map(value =>
                <button key={value} onClick={() => {
                  clear();
                  setQuery([query.trim(), value].filter(Boolean).join(" "));
                  showTips(false);
                  queryInput.current?.focus();
                }}><code>{value}</code></button>)}</div>
              <div>{suggestOrigins(query, hints?.origins ?? []).map(([origin,count])=>
                <button key={origin} onClick={()=>{clear();setQuery(withOrigin(query, origin));queryInput.current?.focus();}}>{origin} · {count}</button>)}</div>
              <small>{ux("keyboard")}</small>
            </div>
            {issues.quote && <button onClick={()=>{clear();setQuery(query+'"');queryInput.current?.focus()}}>{({en:"Close quotation",it:"Chiudi virgolette",es:"Cerrar comillas",fr:"Fermer les guillemets",de:"Anführungszeichen schließen"})[lang]}</button>}
            {issues.host && <small role="alert">{({en:"Enter a domain only",it:"Inserisci solo il dominio",es:"Introduce solo el dominio",fr:"Indiquez le domaine seul",de:"Nur Domain eingeben"})[lang]} · host:example.org</small>}
          </div>
        )}
        {edition && <>
          <div id="filter-panel">
            <div hidden={panel !== "filters"}>
              <nav className="regions" onKeyDown={moveFocus} aria-label={t("areas")}>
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
              </nav>
            </div>
            {country !== "all" && panel !== "filters" &&
              <button className="clear-region" onClick={() => { clear(); setCountry("all"); filtersButton.current?.focus(); }}>
                {t(country)} <X size={15}/><span className="visually-hidden">{ux("reset")}</span>
              </button>}
            {scope === "all" && (
              <EditionFilters open={panel === "filters"} close={() => {
                  if (detail) clear();
                  setPanel(null);
                  filtersButton.current?.focus();
                }} lang={lang} topics={topics} stories={filtered} count={feed.length}
                value={refinements} change={next => {
                  if (detail) clear();
                  refine(next);
                }} multiple={multiOnly ? settingsText(lang)("multiple") : ""}
                clearMultiple={() => filterOrigins(false)}
                failures={failedFeeds(edition).length}>
                {live && <>
                  <div className="origin-filter">
                    <button
                      aria-pressed={!multiOnly}
                      onClick={() => filterOrigins(false)}
                    >
                      {t("all")} · {matches.length}
                    </button>
                    <button
                      aria-pressed={multiOnly}
                      onClick={() => filterOrigins(true)}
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
          </div>
          <div id="edition-tools" hidden={panel !== "more"}>
            <div className="tool-row">
              <small className="edition-state" role="status" id="refresh-time">
                {edition && t(live ? "live" : "demo")}
                {live && (refreshing ? " · " + t("loading") : checked && <>
                  <span className="visually-hidden"> · {ux("checked")}</span>
                  {" · "}{checked.toLocaleTimeString(lang, {hour:"2-digit", minute:"2-digit"})}
                </>)}
              </small>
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
                    title={t("order")}
                    aria-label={t("order")}
                    aria-pressed={!frontPage && newestFirst}
                    onClick={() => {
                      if (detail) clear();
                      if (frontPage && dailyIndex) {
                        showAllStories(true);
                        if (!profile.chronological) patch({ chronological: true });
                        return;
                      }
                      if (sorted) refine({...refinements, sort: "default"});
                      if (profile.chronological === newestFirst) patch({ chronological: !newestFirst });
                    }}
                  >
                    <Clock3 size={17} />
                  </button>
                  <button
                    title={checked ? ux("checked") + " · " + dateTime(checked, lang) : t("refresh")}
                    aria-label={t("refresh")}
                    aria-describedby="refresh-time"
                    disabled={busy}
                    onClick={load}
                  >
                    <RotateCw className={refreshing ? "spin" : ""} size={17} />
                  </button>
                </div>
              )}
            </div>
            {prepareAction}
            {edition?.route && (
              <AskEdition historyDays={account&&!profile.paused?profile.retention??7:0}
                soften={live && !!profile.soften}
                hidden={detail}
                events={events}
                choose={choose}
                key={[lang,scope,country,profile.clearAt,profile.retention,profile.paused].join("-")}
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
            {live && !multiOnly && scope === "all" && country === "all" && !query &&
              (!!edition.social?.length||!!edition.socialNext) && <SocialDesk more={!edition.socialNext?undefined:async()=>{
                const result=await api<Pick<Edition,"social"|"socialNext">>("leads?lang="+lang+"&after="+encodeURIComponent(edition.socialNext!));
                setEdition(old=>{
                  if(!old||old.social!==edition.social)return old;
                  const seen=new Set(old.social.map(p=>p.id));
                  return {...old,socialNext:result.socialNext,social:[...old.social,...result.social.filter(p=>!seen.has(p.id))]};
                });
              }} soften={live && !!profile.soften} explore={discover} posts={edition.social} events={events} lang={lang} choose={choose}/>}
          </div>
        </>}
        {followingPage && <h1 className="folio-following-title">{t("following")}</h1>}
        {edition && !detail && scope === "following" && (!followingPage || showMenu || !feed.length) && (
          <WatchSettings
            soften={live && !!profile.soften}
            hidden={watchHidden}
            hide={setWatchHidden}
            watch={profile.watch}
            events={events}
            choose={choose}
            unseen={(s) => updated(profile, s)}
            lang={lang}
            rules={profile.watchRules}
            change={(watch,rules) => patch({ watch,watchRules:cleanWatches(watch,rules??profile.watchRules) })}
          />
        )}
        {!detail && scope === "following" && events.length > 0 &&
          <AbsentStories kind="following" lang={lang}
            rows={profile.following.filter(id => !events.some(e => threadIds(e).includes(id)))
              .map(id => ({ id, date: profile.read[id]?.date }))}
            remove={ids => {
              const following = profile.following.filter(id => !ids.includes(id));
              patch({ following, rules: followRules(following, profile.rules) });
            }}/>}
        {missing && (
          <p role="alert">
            {t("unknown")}{" "}
            {successors(events,selected).map(candidate=>
              <button key={candidate.id} onClick={()=>choose(candidate.id)}>{candidate.title}</button>)}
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
        ) : graphIndex && graph && !detail ? (
          <>
            {alert}
            <Explore index={graphIndex} map={graph} lang={lang} edition={edition.editorial} events={visibleEvents}
              change={next => { setLimit(40); setMapSelection(next); }}
              watch={profile.watch} update={watch=>patch({watch,watchRules:cleanWatches(watch,profile.watchRules)})}
              open={choose} limit={limit} more={()=>setLimit(n=>n+40)}/>
            {graph.topic!==editionTopic && emptyResults}
          </>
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
            </div>
            {alert}
            <FrontPage profile={profile} reader={account?.id??"guest"}
              stories={feed}
              lang={lang}
              choose={choose}
              mode={mode}
              setMode={setWindowMode}
              minutes={minutes}
              setMinutes={setMinutes}
              soften={profile.soften}
              paused={!!profile.paused}
              edition={edition.editorial} events={visibleEvents}
            />
            {emptyResults}
          </>
        ) : (
          <div className={"layout " + (detail ? "opened" : frontPage || bookNav ? "front-page" : "")}>
            <aside aria-labelledby="collection-title">
              <div className="line list-heading">
                <CollectionHeading
                  id="collection-title"
                  className="collection-heading"
                  tabIndex={-1}
                >
                  <Newspaper size={20} />
                  {listLabel}
                </CollectionHeading>
              </div>
              {cover && <div className="edition-date"><FolioDate lang={lang} day={dailyIndex?.day || day}/></div>}
              {frontPage && !cover && !detail && <div className="edition-date">
                <time dateTime={day}>{new Date(day + "T12:00:00").toLocaleDateString(lang,
                  {weekday:"long",day:"numeric",month:"long"})}</time>
                {!profile.paused && <div className="edition-progress">
                  <span>{finishedCount === cards.length ? ux("caught") : ux("read") + " · " + finishedCount + " / " + cards.length}</span>
                  <span aria-hidden="true">{cards.map(item=><i key={item.id} data-read={cardState(item) === "read"}/>)}</span>
                </div>}
              </div>}
              {bookNav && !frontPage && !followingPage && <div className="folio-following-title">
                {scope==="all" ? query.trim() ? t("search") : ux("allStories") : listLabel}
              </div>}
              {plan && (!bookNav || showMenu) && <Questions {...questionProps} openStory={choose}/>}
              {scope === "updates" && feed.length > 0 && (
                <div className="brief-note">
                  <small>
                    {t(profile.paused ? "pausedNote" : "inboxNote")}
                  </small>
                </div>
              )}
              {scope === "saved" && events.length > 0 &&
                <AbsentStories kind="saved" lang={lang}
                  rows={profile.saved.filter(id => !events.some(e => storyIds(e).includes(id))).map(id => {
                    const version = profile.savedVersions?.[id];
                    const last = version === undefined ? profile.read[id] : { date: profile.savedDays?.[id], version };
                    return { id, ...last, children: successors(events, id).map(e =>
                      <button key={e.id} onClick={() => choose(e.id)}>{e.title}</button>) };
                  })}
                  remove={ids => setProfile({ ...profile, ...withSaved(profile, profile.saved.filter(id => !ids.includes(id))) })}/>}
              {scope === "saved" && (
                <div hidden={!feed.length} className="brief-note">
                  <ExportSaved
                    key={lang + "-" + live}
                    stories={feed}
                    events={events}
                    lang={lang}
                    live={live}
                    history={profile.exports}
                    savedDays={profile.savedDays}
                    soften={live && !!profile.soften}
                    onDownload={(downloaded,options) => {
                      setProfile((p) => ({
                        ...p,
                        exports: recordExport(p, downloaded, lang,options),
                      }));
                    }}
                  />
                </div>
              )}
              {!detail && alert}
              {emptyResults}
              {showEnding && <section className="folio-finished">
                <h2 id="edition-complete" tabIndex={-1}>{done && <span aria-hidden="true">✓ </span>}{ux(done ? "caught" : "editionEnd")}</h2>
                <button onClick={()=>{setEnding("review");focusRegion("card-0");}}>{ux("backEdition")}</button>
              </section>}
              <StoryList cards={cards} byDay={byDay} lang={lang} folio={folio} today={live && grouping} hidden={showEnding}>
                {(e, index) => {
                  const group = e.episode && grouped.get(e.episode.key);
                  const headline = live || editionRows ? e : group?.lead ?? e;
                  const extra = headline !== e ? e : group?.highlight?.id !== e.id ? group?.highlight : undefined;
                  const showExtra = extra && !headline.insight?.brief && !(live && profile.soften && sensitive(extra));
                  const hideHeadline = live && profile.soften && (sensitive(headline) || sensitive(e));
                  const state = cardState(e);
                  const fresh = scope === "saved" && needsExport(e, profile.exports, lang) &&
                    storyIds(e).some((id) => {
                      const history = profile.exports?.[id];
                      return typeof history === "object" && history[lang] !== undefined && history[lang] !== e.version;
                    });
                  const why = whyMatched(e, "card-match-" + index);
                  const reported = cardDate(frontPage ? {...e,sources:e.sources.slice(0,1)} : e, lang);
                  const evidence = !hideHeadline && !(profile.soften && group?.members.some(sensitive));
                  const inlineEvidence = live && grouping && evidence && headline.insight?.check.revision === 2;
                  const compactRead = frontPage && !profile.paused && state==="read";
                  const update = frontPage && !hideHeadline && state!=="resume" && !compactRead
                    ? catchUp(headline,visibleEvents,profile,lang) : undefined;
                  if(folio) return <FolioStory edition={dailyIndex} key={e.id} story={e} index={index} lang={lang}
                    events={visibleEvents} hidden={!evidence}
                    open={()=>choose(e.id)} read={state==="read" && !profile.paused} change={update} secondary={!frontPage}
                    match={<>{why}{fresh && <small>{t("freshVersion")}</small>}
                      {scope==="updates" && <small>{t(development(profile,e).label)} {development(profile,e).count || ""}</small>}</>}
                    status={state==="updated"?ux("updated"):state==="resume"?ux("resume"):undefined}
                    link={linkedRows?.pairs.get(e.id)} related={linkedRows?.related.get(e.id)}
                    map={edge=>{
                      const key = Date.now();
                      coverLink.current = {key,edge,id:e.id,top:window.scrollY};
                      history.replaceState({...history.state,editionOrigin:key},"");
                      history.pushState({editionPath:key},"");
                      setMapSelection({edge, origin:e.id});
                      switchScope("explore");
                      focusRegion("collection-title");
                      window.scrollTo(0,0);
                    }}/>;
                  const showSummary = !update && (!live || !grouping || (index === 0 && state !== "read") || state === "updated");
                  const shownText = showSummary && headline.insight?.edition?.detail || (showSummary && live && !headline.insight?.brief && !showExtra && headline === e &&
                    e.summary_kind !== "related" && e.summary && e.summary.trim() !== e.title.trim() &&
                    !hideHeadline ? preview(e.summary) : undefined);
                  const meta = <small id={"card-meta-" + index}>
                    {group ? <CoverageLabel group={group} lang={lang}/> : live ? (
                      <CardFacts story={e} lang={lang} inlineEvidence={inlineEvidence} />
                    ) : (
                      e.sources.length + " " + t("sources").toLowerCase()
                    )}
                    {!group && <CardStatus story={e} lang={lang} profile={profile} state={state} />}
                  </small>;
                  return <li key={group?.lead.episode?.key ?? e.id} data-compact={compactRead}>
                    {!frontPage && editionRows && (index===0 || index===editionRows.count) &&
                      <h2 className="today-section">{index===0 && editionRows.count ? deskCopy[lang].top : deskCopy[lang].latest}</h2>}
                    <button
                      key={e.id}
                      className="card"
                      id={"card-" + index}
                      data-story={e.id}
                      data-episode={e.episode?.key}
                      data-finished={state === "read"}
                      aria-labelledby={"card-title-" + index}
                      aria-describedby={[scope === "updates" && "card-update-", fresh && "card-fresh-", "card-info-", "card-meta-",
                        showExtra && !hideHeadline && "card-extra-", why && "card-match-"]
                        .filter(Boolean).map((id) => id + String(index)).join(" ")}
                      aria-current={e.id === story?.id}
                      onClick={() => choose(e.id)}
                    >
                      <div>
                        <div className="kicker" id={"card-info-" + index}>
                          {compactRead ? <span className="compact-check"><span aria-hidden="true">✓</span><span className="visually-hidden">{ux("read")}</span></span>
                            : state === "read" && <ReadCheck lang={lang} />}
                          {live &&
                            scope === "all" &&
                            storyDay(e) !== day &&
                            (!index || storyDay(cards[index - 1]) === day) && (
                              <span className="archive-day">
                                {t("archiveDay")}
                              </span>
                            )}
                          {!compactRead && (!hideHeadline && frontPage && headline.insight?.edition?.section || sectionLabel(e, lang))}
                          <time dateTime={reported.instant}>{reported.text}</time>
                        </div>
                        {fresh && <b id={"card-fresh-" + index}>{t("freshVersion")}</b>}
                        {scope === "updates" && (
                          <b id={"card-update-" + index}>
                            {t(development(profile, e).label)}{" "}
                            {development(profile, e).count || ""}
                          </b>
                        )}
                        <strong
                          id={"card-title-" + index}
                          lang={
                            live && !hideHeadline
                              ? headline.display_lang || headline.sources[0]?.lang
                              : lang
                          }
                        >
                          {hideHeadline ? t("clipWatch") : editionHeadline(headline)}
                        </strong>
                        {update && <span className="edition-change">{update}</span>}
                        {!compactRead && !update && showExtra && !hideHeadline &&
                          <span className="card-excerpt" id={"card-extra-" + index}>
                            {extra.episode?.rank === 1 && <span className="episode-step">
                              {group?.developments[0]?.id===extra.id ? deskCopy[lang].newest : ux("developments")} · </span>}
                            <span lang={extra.display_lang || extra.sources[0]?.lang}>{extra.title}</span>
                          </span>}
                        {showSummary && headline.insight?.brief && !hideHeadline &&
                          <span className="card-excerpt">{deskCopy[lang].summary} · {headline.insight.brief.summary}</span>}
                        {shownText && (
                            <span
                              className="card-excerpt"
                              lang={e.display_lang || e.sources[0]?.lang}
                            >
                              {shownText}
                            </span>
                          )}
                        {why}
                        {!inlineEvidence && meta}
                      </div>
                      {!live && <Artwork id={e.id} small />}
                    </button>
                    {!compactRead && evidence && <InsightLine events={visibleEvents} shownText={shownText} story={headline} members={group?.members} lang={lang}
                      profile={profile} meta={inlineEvidence ? meta : undefined}/>}
                    {frontPage && !index && plan && <QuietEntry cover lang={lang} plan={plan}
                      start={()=>startQuiet({key:quietKey,plan,cover:true})}/>}
                  </li>;
                }}
              </StoryList>
              {frontPage && <div className="edition-end">
                {updates > 0 ? <button onClick={()=>switchScope("updates")}>{t("updates")} · {updates} <ArrowRight size={16}/></button>
                  : !showEnding && <span>{done ? ux("caught") : ux("editionEnd")}</span>}
                {feed.length > cards.length && <button onClick={()=>{
                  setCoverTools(false);
                  setEnding("auto");
                  showAllStories(true);
                  focusRegion("card-" + (dailyIndex ? 0 : cards.length));
                }}>{ux("allStories")} · {feed.length} <ArrowRight size={17} aria-hidden="true"/></button>}
              </div>}
              {bookNav && !frontPage && limit < feed.length &&
                <ContinueList count={limit} lang={lang} more={()=>setLimit(n=>n+40)}/>}
              {!folio && !frontPage && feed.length > 40 && <div className="batch">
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
                {detail && <ReadingBar lang={lang} key={story.id} label={readingFurther || history.state?.returnToReading ? ux("quietBack") : focused && position>=0 ? t(scope==="all"?"today":scope) : t("back")} position={readingFurther ? -1 : position} total={order.length}
                  back={() => {
                    const depth = history.state?.listDepth;
                    if (history.state?.returnToReading || (focused && position<0 && depth>1)) history.back();
                    else if (depth && returnAnchor.current) history.go(-depth);
                    else {
                      clear();
                      focusCard();
                    }
                  }}>{focused && <button className="folio-follow" aria-pressed={activeThread(profile,story)}
                    onClick={()=>setProfile({...profile,...toggleFollow(profile,story)})}>
                    {activeThread(profile,story) ? "✓ "+t("following") : "+ "+t("follow")}</button>}</ReadingBar>}
                {detail && alert}
                <div className="kicker">
                  {(focused && story.insight?.edition?.section) || sectionLabel(story, lang)}{" "}
                  <time>{reportingDate(story, lang)}</time>
                </div>
                {match && (
                  <span className="watch-match">
                    {t("watchReason")} · {match}
                  </span>
                )}
                <h1
                  id="story-title"
                  data-passage={storyPassage(story.title)}
                  tabIndex={-1}
                  lang={
                    live ? story.display_lang || story.sources[0]?.lang : lang
                  }
                >
                  {editionHeadline(story)}
                </h1>
                {!focused && readStatus}
                {live && (
                  <small className="byline">
                    {originalUrl ? (
                      <a href={originalUrl} target="_blank" rel="noopener noreferrer"
                        onClick={() => original(story)}>
                        {lead.outlet} ↗<span className="visually-hidden"> {t("original")} · {t("newWindow")}</span>
                      </a>
                    ) : lead?.outlet} ·{" "}
                    {lead?.lang.toUpperCase()}{" "}
                    {lead?.primary && " · " + t("institution")}
                    {/* A lead-only signal can misdescribe a grouped event. Keep it in the source detail. */}
                    {sourceCount === story.sources.length && (singleReport ? <> · <Signal story={story} lang={lang}/></>
                      : originCount(story) === 1 ? " · " + t("oneOrigin") : "")}
                  </small>
                )}
                {live &&
                  story.display_lang &&
                  story.display_lang !== story.sources[0]?.lang && (
                    <small>
                      {settingsText(lang)("translated")} · {languages[lang]}
                    </small>
                  )}
                {live && !showBrief && !summary && !extract && (
                  <small>{settingsText(lang)("noExcerpt")}</small>
                )}
                {!showBrief && (summary || extract) && (
                  <p
                    className="dek"
                    data-passage={storyPassage(summary || extract || "")}
                    lang={
                      live ? (summary && story.display_lang) || lead?.lang : lang
                    }
                  >
                    {preview(summary || extract || "")}
                  </p>
                )}
                {focused && story.insight && !showBrief ? <div className="folio-info">
                  <Verification shield check={story.insight.check} events={visibleEvents}
                    sources={story.sources}
                    lang={lang} headline={story.insight.check.fact===story.title ? story.title : editionHeadline(story)}
                    scoped={!!story.insight.edition?.detail}/>
                  <div className="folio-references" ref={setSourceHost}/>
                </div> : (detail || showBrief) && <InsightLine events={visibleEvents} shownText={showBrief ? undefined : preview(summary || extract || "")} story={story} members={activeGroup?.members ?? previewMembers} lang={lang} profile={profile} detail/>}
                {detail && !(profile.soften && activeGroup?.members.some(sensitive)) &&
                  <PreviousDevelopment story={story} group={activeGroup} events={visibleEvents} lang={lang} open={choose}/>}
                {detail && !profile.paused && earlier && earlier.version !== (story.read_version ?? story.version) &&
                  <ReturnNews key={JSON.stringify([story.id,story.version,lang])} ask={edition.route&&!localOnly?{api,allowed,busy,run:action=>void run(action,{story}),token:needsToken?token:"",
                  onBudget:budget=>setEdition(old=>old&&{...old,budget})}:undefined} story={story} earlier={earlier} lang={lang} jump={jump}/>}
                {!live && <Artwork id={story.id} />}
                {focused && readingAction}
                {focused && developmentGraph}
                {focused && <TopicLinks edition={edition.editorial} story={story} events={visibleEvents} open={choose}
                  skip={frontPage ? followingStory?.id : undefined}/>}
                {focused && frontPage && readingNavigation}
                <div className="story-actions">
                {!detail && live && <button className="open-story" onClick={() => choose(story.id)}>
                  {ux("openStory")} <ArrowRight size={18} aria-hidden="true"/>
                </button>}
                <div className="actions">
                  <button
                    data-saved={bookmarked(profile, story)}
                    onClick={() => {
                      const next = withSaved(profile, toggleSaved(profile, story));
                      if (next.saved.includes(story.id)) {
                        next.savedDays[story.id] = calendarDay(Date.now());
                        next.savedVersions[story.id] = story.version;
                      }
                      setProfile({ ...profile, ...next });
                    }}
                  >
                    <Bookmark size={16} />
                    {t(bookmarked(profile, story) ? "unsave" : "saveStory")}
                  </button>
                  {!focused && <button
                    aria-pressed={activeThread(profile, story)}
                    aria-describedby={followEnded ? "follow-ended" : undefined}
                    onClick={() => setProfile({ ...profile, ...toggleFollow(profile, story) })}
                  >
                    <Bell size={16} />
                    {t("follow")}
                  </button>}
                  {followEnded && <small id="follow-ended">{ux("followEnded")} {dateLabel(followEnded, lang)}</small>}
                  <button className="story-more" aria-label={ux("storyTools")} title={ux("storyTools")}
                    aria-expanded={moreStory === story.id} aria-controls="story-tools"
                    onClick={() => setMoreStory(moreStory === story.id ? "" : story.id)}>
                    <Ellipsis size={19}/>{focused && ux("storyTools")}
                  </button>
                </div>
                </div>
                <div id="story-tools" hidden={moreStory !== story.id}>
                  {focused && readStatus}
                  {focused && quietTools}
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
                  {live && followedId && (
                    <details className="lens">
                      <summary>{t("followOptions")}</summary>
                      <div className="follow-controls">
                        <FollowUntil key={followedId} label={t("followUntil")} lang={lang} today={day}
                          until={rule?.until ?? ""} change={(until) => changeRule({ until })}/>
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
                  {!background && (before || after) && (
                    <div className="related-stories">
                      <b>{ux("related")}</b>
                      <div className="thread-links">
                        {before && (
                          <button
                            title={before.title}
                            onClick={() => choose(before.id)}
                          >
                            ← {t("previousStory")} · {reportingDate(before, lang)}{" "}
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
                            {t("nextStory")} · {reportingDate(after, lang)} ·{" "}
                            {after.sources[0]?.outlet} →
                            <span lang={live ? after.sources[0]?.lang : lang}>
                              {after.title}
                            </span>
                          </button>
                        )}
                      </div>
                    </div>
                  )}
                </div>
                {!focused && quietTools}
                {!focused && developmentGraph}
                {!focused && detail && <TopicLinks edition={edition.editorial} story={story} events={visibleEvents} open={choose}/>}
                {!focused && frontPage && readingNavigation}
                {!focused && readingAction}
                {!frontPage && readingNavigation}
              </article>
            )}
          </div>
        )}
        <div className="story-request" role="status">
          {elsewhere && <div>
            {running && <LoaderCircle className="spin" size={16} aria-hidden />}
            <span>{ux(running ? "preparing" : "prepared")} · {elsewhere.title}</span>
            {events.some(e => e.id === elsewhere.id) &&
              <button type="button" onClick={() => choose(elsewhere.id)}>{ux("openStory")}</button>}
            {!running && <button type="button" aria-label={t("close")} onClick={() => setReady(undefined)}>
              <X size={16} aria-hidden />
            </button>}
          </div>}
        </div>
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
            resetConversations(n => n + 1);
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
  <AuthGate>{(access) => <Recovery><App access={access} /></Recovery>}</AuthGate>,
);
