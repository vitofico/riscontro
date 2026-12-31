import { positions, unfinished, type Positions, type Checkpoint } from "./progress";
import { compileQuery } from "./query";
import { matchWatch } from "./watch";
import {
  followRules,
  merge,
  preferences,
  guestKey,
  signalKey,
  local,
  type AccountSync,
} from "./sync";
import { useEffect, useRef, useState } from "react";
import {
  calendarDay,
  published,
  storyDay,
  international,
  leadSource,
  originCount,
  headlineOnly,
  type Story,
} from "./data";

export type Scope =
  | "all"
  | "briefing"
  | "saved"
  | "following"
  | "updates"
  | "recent"
  | "explore"
  | "discover";
type Signal = { score: number; at: number };
type Cursor = { at: number; version: number; date: string; ids: string[] };
export type FollowRule = { until?: string; confirm?: boolean };
export type Correction = "wrongCountry" | "duplicate" | "fewerVideos";
export const questionKinds = ["price","start","scope","outcome"] as const;
export type QuestionKind = typeof questionKinds[number];
export type Question = {id:string; event?:string; kind:QuestionKind};
export function validQuestions(value:unknown): Question[] {
  if (!Array.isArray(value)) return [];
  return value.filter(q => q && questionKinds.includes(q.kind) && typeof q.id === "string" && q.id &&
    q.id.length <= 256 && (q.event === undefined || typeof q.event === "string" && q.event.length <= 512))
    .slice(0,40).map(({id,event,kind})=>({id,event,kind}));
}
export type Profile = {
  questions?: Question[];
  rules?: Record<string, FollowRule>;
  soften?: boolean;
  savedDays?: Record<string,string>;
  savedVersions?: Record<string,number>;
  exports?: Record<string, number | Partial<Record<string, number>>>;
  corrections?: Record<string, Correction>;
  initialized?: boolean;
  saved: string[];
  following: string[];
  watch: string[];
  watchRules?:import("./watch").WatchRules;
  pins: string[];
  read: Record<string, Cursor>;
  positions?: Positions;
  places?: import("./progress").Places;
  retention?: number;
  clearAt?: number;
  signals: Record<string, Signal>;
  paused: boolean;
  chronological: boolean;
};
export const empty: Profile = {
  saved: [],
  following: [],
  watch: [],
  pins: [],
  read: {},
  signals: {},
  paused: false,
  chronological: false,
};
export function toggle(values: string[], id: string) {
  return values.includes(id) ? values.filter((v) => v !== id) : [...values, id];
}
export function storyIds(story: Story) {
  return [story.id, ...(story.aliases ?? [])];
}
export function successors(events: Story[], id: string) {
  const exact=events.find(e=>e.id===id);
  return exact ? [exact] : events.filter(e=>e.aliases?.includes(id)||e.possible_predecessors?.includes(id));
}
export function linkedStory(events:Story[], id:string) {
  const candidates=successors(events,id);
  return candidates.length===1 && storyIds(candidates[0]).includes(id) ? candidates[0] : undefined;
}
export function bookmarked(profile: Profile, story: Story) {
  return storyIds(story).some((id) => profile.saved.includes(id));
}
export function toggleSaved(profile: Profile, story: Story) {
  return bookmarked(profile, story)
    ? profile.saved.filter((id) => !storyIds(story).includes(id))
    : [...profile.saved, story.id];
}
/** Change the saved list together with everything kept for its stories. */
export function withSaved(profile: Profile, saved: string[]) {
  const keep = <T,>(values: Record<string, T> | undefined) =>
    Object.fromEntries(Object.entries(values ?? {}).filter(([id]) => saved.includes(id)));
  return {
    saved,
    exports: keep(profile.exports),
    savedDays: keep(profile.savedDays),
    savedVersions: keep(profile.savedVersions),
  };
}
export function lastRead(profile: Profile, story: Story) {
  return storyIds(story)
    .map((id) => profile.read[id])
    .filter(Boolean)
    .sort((a, b) => b.at - a.at || b.version - a.version)[0];
}
// A contextual link, such as a separate decree in a budget liveblog,
// remains navigable without opting the reader into the other thread.
export function threadIds(story: Story) {
  return [
    ...storyIds(story),
    ...story.timeline.filter(
      (id) =>
        !story.links?.some((link) => link.id === id && link.kind === "related"),
    ),
  ];
}
function follows(profile: Profile, story: Story, now = Date.now()) {
  return (
    activeThread(profile, story, now) || !!matchWatch(profile.watch, story,profile.watchRules,now)
  );
}
function active(profile: Profile, id: string, now: number) {
  const until = profile.rules?.[id]?.until;
  return (
    profile.following.includes(id) && (!until || calendarDay(now) <= until)
  );
}
export function activeThread(profile: Profile, story: Story, now = Date.now()) {
  return threadIds(story).some((id) => active(profile, id, now));
}
export function followsThread(profile: Profile, story: Story) {
  return threadIds(story).some((id) => profile.following.includes(id));
}
/** The last day of a follow that has ended, if nothing else follows the story. */
export function followEnd(profile: Profile, story: Story, now = Date.now()) {
  if (!followsThread(profile, story) || activeThread(profile, story, now)) return;
  return threadIds(story)
    .filter((id) => profile.following.includes(id))
    .map((id) => profile.rules?.[id]?.until ?? "")
    .sort()
    .at(-1);
}
/** Stop an active follow. Start again, without the old rule, when it ended. */
export function toggleFollow(profile: Profile, story: Story, now = Date.now()) {
  const thread = threadIds(story);
  const others = profile.following.filter((id) => !thread.includes(id));
  return {
    following: activeThread(profile, story, now) ? others : [...others, story.id],
    rules: followRules(others, profile.rules),
  };
}
export function updated(profile: Profile, story: Story, now = Date.now()) {
  const last = lastRead(profile, story);
  if (
    !matchWatch(profile.watch, story,profile.watchRules,now) &&
    followsThread(profile, story) &&
    !threadIds(story).some(
      (id) =>
        active(profile, id, now) &&
        (!profile.rules?.[id]?.confirm ||
          (originCount(story) > 1 &&
            (!last ||
              originCount({
                ...story,
                sources: story.sources.filter((s) => last.ids.includes(s.id)),
              }) < 2))),
    )
  )
    return false;
  if (last) return last.version !== (story.read_version ?? story.version);
  if (story.claims.some(c=>c.kind==="correction" && c.sources.length)) return follows(profile, story, now);
  return follows(profile,story,now)&&!coveredBy(profile,story);
}
export function coveredBy(profile:Profile,story:Story){
  if(lastRead(profile,story)||story.claims.some(c=>c.kind==="correction"&&c.sources.length))return;
  // Episode membership is acknowledged explicitly, including late arrivals.
  if(story.episode)return;
  return threadIds(story).find((id) => {
      const cursor = profile.read[id];
      if (!cursor) return false;
      return (
        cursor.date > storyDay(story) ||
        (cursor.date === storyDay(story) &&
          story.links?.some(
            (link) => link.id === id && link.kind === "follow-up",
          ))
      );
    });
}
const day = 86400000;
function weight(signal: Signal | undefined, now: number) {
  return signal
    ? signal.score * 2 ** (-Math.max(0, now - signal.at) / (21 * day))
    : 0;
}
// Keep reader preferences stable across the translated catalogue labels.
const canonical = new Map(
  [
    ["Environment", "Ambiente", "Medio ambiente"],
    ["Markets", "Mercati", "Mercados", "Marchés", "Märkte"],
    ["Economy", "Economia", "Economía"],
    ["World", "Esteri", "Internacional"],
    ["Politics", "Politica", "Política"],
    ["News", "Attualità", "Actualidad"],
  ].flatMap((row) => row.map((label) => [label, row[0]] as const)),
);
function topics(event: Story, profile: Profile) {
  const topic = event.topic_key || canonical.get(event.topic) || event.topic;
  const correction = profile.corrections?.[event.id];
  if (correction === "duplicate") return [];
  const formats = leadSource(event)?.format === "video" ? ["format:video"] : [];
  if (event.confidence === "low" || correction === "wrongCountry")
    return ["topic:" + topic, ...formats];
  return [
    "country:" + event.country,
    "topic:" + topic,
    "joint:" + event.country + ":" + topic,
    ...(event.tag_keys ?? event.tags ?? [])
      .filter((tag) => tag !== topic)
      .slice(0, 3)
      .map((tag) => "subject:" + event.country + ":" + tag),
    ...formats,
  ];
}
export function learn(
  profile: Profile,
  event: Story,
  change: number,
  now = Date.now(),
) {
  if (profile.paused) return profile;
  const signals = { ...profile.signals };
  for (const key of topics(event, profile)) {
    const score = weight(signals[key], now);
    const delta =
      change < 0 &&
      leadSource(event)?.format === "video" &&
      key !== "format:video"
        ? 0
        : key === "format:video"
          ? change * 0.5
          : change;
    signals[key] = {
      score: Math.max(-1, Math.min(10, score + delta)),
      at: now,
    };
  }
  return { ...profile, signals };
}
export function record(profile: Profile, event: Story, now = Date.now()) {
  if (profile.paused) return profile;
  const read = {
    ...profile.read,
    [event.id]: {
      at: now,
      version: (event.read_version ?? event.version),
      date: storyDay(event),
      ids: event.sources.slice(0,32).map((s) => s.id),
    },
  };
  const recent = Object.entries(read)
    .sort((a, b) => b[1].at - a[1].at)
    .slice(0, 500);
  const remaining = { ...profile.positions };
  delete remaining[event.id];
  const places={...profile.places};
  delete places[event.id];
  return {
    ...profile, positions:remaining, places,
    read: Object.fromEntries(recent),
  };
}
export type Reason =
  | "world"
  | "pinned"
  | "discover"
  | "updates"
  | "recent"
  | "personal"
  | "edition";
// Only consolidate identical lead reporting. Never fold a correction into an older report.
export function reportKey(story:Story){
  const first=story.sources.find(s=>!s.social&&!s.context_only);
  if(!first?.origin?.trim()||first.title.trim().length<28||story.claims.some(c=>c.kind==="correction"))return story.id;
  return JSON.stringify([storyDay(story),first.origin.toLowerCase(),first.title.toLowerCase().trim()]);
}
export function priority(profile:Profile,story:Story){
  if(profile.paused)return 0;
  const last=lastRead(profile,story);
  if(last&&last.version!==(story.read_version??story.version)){
    return story.claims.some(c=>c.kind==="correction"&&c.sources.length&&c.sources.every(id=>story.sources.some(s=>s.id===id)))?4:2;
  }
  if(unfinished(profile,story))return 1;
  return last||coveredBy(profile,story)?-1:0;
}
export function rank(events: Story[], profile: Profile, now = Date.now()) {
  // The number of selectable stories must match the loop bound, even if
  // a refresh supplies the same ID twice at a discovery boundary.
  const seen = new Set<string>();
  const unique = events.filter(({ id }) => {
    if (seen.has(id)) return false;
    seen.add(id);
    return true;
  });
  const reasons = new Map<string, Reason>();
  if (profile.chronological) {
    const ordered = unique
      .map((event) => ({ event, instant: published(event) }))
      .sort((a, b) => b.instant - a.instant)
      .map(({ event }) => event);
    for (const event of ordered) reasons.set(event.id, "recent");
    return { ordered, reasons };
  }
  const weights = new Map<string, number>();
  function preference(key: string) {
    const cached = weights.get(key);
    if (cached !== undefined) return cached;
    const value = weight(profile.signals[key], now);
    weights.set(key, value);
    return value;
  }
  const today = calendarDay(now);
  const preferText =
    !profile.paused &&
    Object.values(profile.corrections ?? {}).includes("fewerVideos");
  const candidates = unique.map((event, index) => {
    const correction = profile.paused
      ? undefined
      : profile.corrections?.[event.id];
    const learned = profile.paused
      ? 0
      : topics(event, profile).reduce((sum, key) => sum + preference(key), 0);
    const instant = published(event);
    const fresh = calendarDay(instant) === today && instant <= now;
    const source = leadSource(event);
    const outlet = source?.outlet;
    const penalty =
      correction === "duplicate"
        ? 100
        : preferText && source?.format === "video"
          ? 5
          : 0;
    const interest=priority(profile,event);
    const score = learned - penalty + 6*interest;
    const quality =
      Math.min(2, originCount(event)) +
      Number(!!source?.text) -
      2 * Number(source?.format === "video") -
      penalty;
    return { event, index, score, instant, fresh, outlet, quality:quality+interest*3, correction };
  });
  const ordered: Story[] = [];
  type Item = (typeof candidates)[number];
  const take = (item: Item | undefined, reason: Reason) => {
    if (!item || reasons.has(item.event.id)) return;
    reasons.set(item.event.id, reason);
    ordered.push(item.event);
  };
  // Never borrow a pin or discovery from the archive while today's news remains.
  const fresh = candidates.filter((c) => c.fresh);
  const pool = fresh.length ? fresh : candidates;
  const ranked = [...pool].sort(
    (a, b) => b.score - a.score + (a.index - b.index) * 0.8,
  );
  const unseen = () => pool.filter((c) => !reasons.has(c.event.id));
  // Reserve only fresh reporting. Mix subjects in the opening ten,
  // using stable keys even when the displayed topic is translated.
  const subject = (e: Story) => e.topic_key || e.topic;
  const variety = () => {
    const seen = new Set(ordered.slice(-9).map(subject));
    const eligible = fresh.filter(
      (c) =>
        !reasons.has(c.event.id) &&
        c.correction !== "duplicate" &&
        !(preferText && leadSource(c.event)?.format === "video") &&
        !seen.has(subject(c.event)) &&
        c.event.sources.some((s) => !s.social),
    );
    // Give fresh markets one discovery opportunity, leaving the other
    // positions for science and culture. No stale or duplicate requests.
    if (ordered.length === 7) {
      const market = eligible.find(c => subject(c.event) === "Markets");
      if (market) return market;
    }
    for (const group of [
      ["Technology", "Environment", "Science"],
      ["Culture", "Health", "Education", "Cybersecurity"],
    ]) {
      const pick = eligible.find((c) => group.includes(subject(c.event)));
      if (pick) return pick;
    }
  };
  const discovery = () => {
    const recent = ordered.slice(-8);
    const topics = new Set(recent.map((e) => e.topic));
    const places = new Set(recent.map((e) => e.country));
    const outlets = new Set(recent.map((e) => leadSource(e)?.outlet));
    const novelty = (c: Item) =>
      Number(!topics.has(c.event.topic)) * 3 +
      Number(!places.has(c.event.country)) +
      Number(!outlets.has(c.outlet));
    let best: Item | undefined;
    let fallback: Item | undefined;
    let bestNovelty = -1;
    for (const item of pool) {
      if (reasons.has(item.event.id)) continue;
      fallback ??= item;
      if (item.correction === "duplicate") continue;
      const value = novelty(item);
      // Stable ties retain the original edition order.
      if (
        !best ||
        value > bestNovelty ||
        (value === bestNovelty &&
          (item.score < best.score ||
            (item.score === best.score &&
              !profile.read[item.event.id] &&
              !!profile.read[best.event.id])))
      ) {
        best = item;
        bestNovelty = value;
      }
    }
    return best ?? fallback;
  };
  const strongest = (choices: Item[]) => {
    if (!fresh.length) return choices[0];
    const recent = ordered.slice(-2).map((s) => leadSource(s)?.outlet);
    const strength = (c: Item) =>
      c.quality - (c.outlet && recent.includes(c.outlet) ? 2 : 0);
    return choices
      .slice(0, 12)
      .sort((a, b) => strength(b) - strength(a) || a.index - b.index)[0];
  };
  take(strongest(pool), "edition");
  for (const pin of profile.pins)
    if (!ordered.some((s) => s.country === pin))
      take(
        strongest(
          unseen().filter(
            (c) =>
              c.event.country === pin &&
              c.correction !== "wrongCountry" &&
              c.correction !== "duplicate",
          ),
        ),
        "pinned",
      );
  const world = () =>
    strongest(
      unseen().filter(
        (c) =>
          international(c.event) &&
          c.correction !== "duplicate" &&
          c.correction !== "wrongCountry",
      ),
    );
  take(world(), "world");
  take(variety() ?? discovery(), "discover");
  take(
    unseen().find(
      (c) => follows(profile, c.event, now) && updated(profile, c.event, now),
    ),
    "updates",
  );
  take(world(), "world");
  let cursor = 0;
  while (ordered.length < pool.length) {
    const n = ordered.length % 20;
    const different = (ordered.length === 7 || ordered.length === 9) && variety();
    if (different) {
      take(different, "discover");
    } else if (n === 10 || n === 16) {
      const pick = discovery();
      if (!pick) break;
      take(pick, "discover");
    } else {
      while (cursor < ranked.length && reasons.has(ranked[cursor].event.id))
        cursor++;
      const first = ranked[cursor];
      if (!first) break;
      const last = ordered.slice(-2).map((s) => leadSource(s)?.outlet);
      // Avoid three successive cards from one newsroom where alternatives exist.
      const next =
        first.outlet &&
        last.length === 2 &&
        last.every((v) => v === first.outlet)
          ? (ranked.find(
              (c) => !reasons.has(c.event.id) && c.outlet !== first.outlet,
            ) ?? first)
          : first;
      take(next, next.score > 0 ? "personal" : "edition");
    }
  }
  if (fresh.length)
    candidates
      .filter((c) => !c.fresh)
      .sort((a, b) => b.instant - a.instant)
      .forEach((item) => take(item, "recent"));
  if(!profile.paused && (Object.keys(profile.read).length||Object.keys(profile.places??{}).length||Object.keys(profile.positions??{}).length)){
    const groups=new Map<string,Story[]>();
    for(const story of ordered.slice(0,pool.length)){
      const key=reportKey(story);
      if(!groups.has(key))groups.set(key,[]);
      groups.get(key)!.push(story);
    }
    const items=[...groups.values()].map(group=>({group,level:Math.max(...group.map(s=>priority(profile,s)))}));
    items.sort((a,b)=>b.level-a.level);
    return {ordered:items.flatMap(item=>item.group).concat(ordered.slice(pool.length)),reasons};
  }
  return { ordered, reasons };
}
export function search(
  events: Story[],
  scope: Scope,
  query: string,
  p: Profile,
  discoveries: Set<string>,
) {
  const matches = compileQuery(query);
  if (!matches && (scope === "all" || scope === "briefing" || scope === "explore")) return events;
  const saved = scope === "saved" ? new Set(p.saved) : null;
  const found = events.filter((e) => {
    if (saved && !storyIds(e).some((id) => saved.has(id))) return false;
    if (scope === "following" && !follows(p, e)) return false;
    if (scope === "updates" && (!follows(p, e) || !updated(p, e))) return false;
    if (scope === "recent" && !lastRead(p, e) && !unfinished(p,e)) return false;
    if (scope === "discover" && !discoveries.has(e.id)) return false;
    return !matches || matches(e);
  });
  if (scope === "updates")
    return found.sort((a, b) => published(b) - published(a));
  const visited = (e:Story) => unfinished(p,e)?.at ?? lastRead(p,e).at;
  return scope === "recent"
    ? found.sort((a, b) => visited(b) - visited(a))
    : found;
}
const localChoicesKey = (id: string) => "riscontro.reader.1." + id;
function localChoices(raw: string | null) {
  try {
    const saved = JSON.parse(raw ?? "{}");
    const corrections = Object.fromEntries(
      Object.entries(saved.corrections ?? {}).filter(
        ([key, v]) =>
          !Object.hasOwn(Object.prototype, key) &&
          (v === "duplicate" || v === "wrongCountry" || v === "fewerVideos"),
      ),
    ) as Record<string, Correction>;
    const exports: NonNullable<Profile["exports"]> = {};
    for (const [key, value] of Object.entries(saved.exports ?? {})) {
      if (
        typeof value === "number" &&
        Number.isSafeInteger(value) &&
        value >= 0 &&
        !Object.hasOwn(Object.prototype, key)
      )
        exports[key] = value;
      else if (value && typeof value === "object" && !Object.hasOwn(Object.prototype,key)) {
        const versions = Object.entries(value).filter(([lang,n]) =>
          /^(it|en|es|fr|de)(?:-[1-9]|-1[0-5])?$/.test(lang) && typeof n === "number" && Number.isSafeInteger(n) && n >= 0);
        if (versions.length) exports[key] = Object.fromEntries(versions);
      }
    }
    const savedDays=Object.fromEntries(Object.entries(saved.savedDays??{}).filter(([id,value])=>
      !Object.hasOwn(Object.prototype,id)&&typeof value==="string"&&/^\d{4}-\d{2}-\d{2}$/.test(value)
    ).slice(-500)) as Record<string,string>;
    const savedVersions=Object.fromEntries(Object.entries(saved.savedVersions??{}).filter(([id,value])=>
      Object.hasOwn(savedDays,id)&&typeof value==="number"&&Number.isSafeInteger(value)&&value>=0
    )) as Record<string,number>;
    return { questions: validQuestions(saved.questions), positions:positions(saved.positions), soften: saved.soften === true, corrections, exports, savedDays, savedVersions };
  } catch {
    return {};
  }
}
export function restore(account?: AccountSync, guest = local(guestKey)): Profile {
  const signals: Profile["signals"] = {};
  const server = account?.initial.profile ?? empty;
  try {
    const saved = JSON.parse(
      (account ? local(signalKey(account.id)) : guest) ?? "{}",
    );
    const cached = account ? saved : saved?.signals;
    for (const [k, v] of Object.entries((cached ?? {}) as Profile["signals"])) {
      if (
        !Object.hasOwn(Object.prototype, k) &&
        v &&
        Number.isFinite(v.at) &&
        Number.isFinite(v.score)
      )
        signals[k] = { at: v.at, score: v.score };
    }
    if (!account) {
      const { language: _, ...choices } = preferences(saved, "it");
      return { ...choices, signals, ...localChoices(guest) };
    }
  } catch {
    // Invalid local storage must never hide an authenticated profile.
  }
  return { ...server, signals, ...localChoices(account ? local(localChoicesKey(account.id)) : guest) };
}
/** Compare stored values. The order of the keys carries no meaning. */
function sameValue(a: unknown, b: unknown) {
  const text = (value: unknown) => JSON.stringify(value, (_, v) =>
    v && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([x], [y]) => (x < y ? -1 : 1)))
      : v);
  return text(a) === text(b);
}
function mergeRecords<T>(before: Record<string, T> = {}, mine: Record<string, T> = {}, theirs: Record<string, T> = {}) {
  const merged = { ...theirs };
  for (const id of new Set([...Object.keys(before), ...Object.keys(mine)])) {
    if (sameValue(before[id], mine[id])) continue;
    if (Object.hasOwn(mine, id)) merged[id] = mine[id];
    else delete merged[id];
  }
  return merged;
}
/** Combine this tab's changes since "before" with what another guest tab stored. */
export function mergeGuest(before: Profile, mine: Profile, theirs: Profile): Profile {
  const [a, b, c] = [before, mine, theirs].map((p) => preferences(p, "it"));
  let merged: ReturnType<typeof merge>;
  try {
    merged = merge(a, b, c);
  } catch {
    // Too many watch phrases together. Keep the ones of this tab.
    merged = merge(a, b, { ...c, watch: b.watch });
  }
  const { language: _, ...choices } = merged;
  // History erased in one tab must not come back from the other.
  const erased = (theirs.clearAt ?? 0) - (mine.clearAt ?? 0);
  const learned = <T,>(field: (p: Profile) => Record<string, T> | undefined) =>
    erased ? field(erased > 0 ? theirs : mine) ?? {} : mergeRecords(field(before), field(mine), field(theirs));
  return {
    ...choices,
    signals: learned((p) => p.signals),
    positions: learned((p) => p.positions),
    corrections: learned((p) => p.corrections),
    questions: sameValue(mine.questions, before.questions) ? theirs.questions : mine.questions,
    soften: mine.soften === before.soften ? theirs.soften : mine.soften,
    exports: mergeRecords(before.exports, mine.exports, theirs.exports),
    savedDays: mergeRecords(before.savedDays, mine.savedDays, theirs.savedDays),
    savedVersions: mergeRecords(before.savedVersions, mine.savedVersions, theirs.savedVersions),
  };
}

const revision = (story: Story) => JSON.stringify([story.id, story.version]);
export function canSkip(p: Profile, story: Story) {
  return (
    !p.paused &&
    !bookmarked(p, story) &&
    !follows(p, story) &&
    !lastRead(p, story)
  );
}
export function useProfile(account?: AccountSync) {
  const [profile, showProfile] = useState(() => restore(account));
  const [snapshot, snapshotProfile] = useState(profile);
  // Handlers can run after a request, when the profile they rendered is old.
  const latest = useRef(profile);
  function setProfile(change: Profile | ((p: Profile) => Profile)) {
    latest.current = typeof change === "function" ? change(latest.current) : change;
    showProfile(latest.current);
    return latest.current;
  }
  const [storageFailed, failStorage] = useState(false);
  // What this guest tab last wrote or read. Another tab may have saved since.
  const stored = useRef({ raw: account ? null : local(guestKey), profile });
  function readGuest() {
    const raw = localStorage.getItem(guestKey);
    if (raw === null || raw === stored.current.raw) return;
    try { JSON.parse(raw); } catch { return; }
    const theirs = restore(undefined, raw);
    const merged = mergeGuest(stored.current.profile, latest.current, theirs);
    stored.current = { raw, profile: theirs };
    if (sameValue(merged, latest.current)) return;
    const erased = merged.clearAt !== latest.current.clearAt;
    setProfile(merged);
    if (erased) snapshotProfile(merged);
  }
  useEffect(() => {
    if (account) return;
    const changed = (event: StorageEvent) => {
      if (event.key !== guestKey) return;
      try { readGuest(); } catch { /* Keep this tab's profile. */ }
    };
    window.addEventListener("storage", changed);
    return () => window.removeEventListener("storage", changed);
  }, []);
  const impressions = useRef(new Set<string>());
  const opened = useRef(new Set<string>());
  useEffect(() => {
    try {
      if (account) {
        localStorage.setItem(
          localChoicesKey(account.id),
          JSON.stringify({
            questions: profile.questions,
            positions: profile.positions,
            soften: profile.soften,
            corrections: profile.corrections,
            exports: profile.exports,
            savedDays: profile.savedDays,
            savedVersions: profile.savedVersions,
          }),
        );
        localStorage.setItem(
          signalKey(account.id),
          JSON.stringify(profile.signals),
        );
      } else {
        readGuest();
        // Writing an unchanged profile would make two tabs answer each other.
        if (!sameValue(latest.current, stored.current.profile)) {
          const raw = JSON.stringify(latest.current);
          localStorage.setItem(guestKey, raw);
          stored.current = { raw, profile: latest.current };
        }
      }
      failStorage(false);
    } catch {
      // The profile lives in memory only.
      failStorage(true);
    }
  }, [profile]);
  const patch = (changes: Partial<Profile> | ((p: Profile) => Partial<Profile>)) => {
    snapshotProfile(setProfile((p) => ({ ...p, ...(typeof changes === "function" ? changes(p) : changes) })));
  };
  function forget() {
    opened.current.clear();
    impressions.current.clear();
    patch({ signals: {}, read: {}, positions:{}, places:{}, clearAt:Date.now(), corrections: {} });
  }
  function open(event: Story) {
    if (!latest.current.paused) opened.current.add(revision(event));
  }
  function progress(event:Story, pos:Checkpoint|null, snapshot: Story[] = []) {
    setProfile(p=>{
      if (p.paused) return p;
      const done = lastRead(p,event)?.version === (event.read_version ?? event.version);
      const deep = unfinished(p,event)?.article;
      // Do not lose an interrupted article just by looking at its preview.
      if (pos && !pos.article && (done || deep)) return p;
      if (pos) {
        const places={...p.places};
        if(account && p.retention!==0 && (!pos.article||pos.receipt)){
          const {at,version,paragraph,receipt}=pos;
          places[event.id]={at,version,paragraph,receipt};
        }
        return {...p,places, positions:positions({...p.positions,[event.id]:pos})};
      }
      const at = Date.now();
      let next = p;
      for (const row of snapshot) {
        if (row.id === event.id || lastRead(p,row)?.version === (row.read_version ?? row.version)) continue;
        next = record(next,row,at);
      }
      return done && !deep && next === p ? p : record(next,event,at);
    });
  }
  function engage(event: Story, score: number) {
    setProfile((p) => learn(p, event, score));
  }
  function original(event: Story) {
    if (latest.current.paused || opened.current.has("out:" + event.id)) return;
    opened.current.add("out:" + event.id);
    engage(event, 0.5);
  }
  function pass(event: Story) {
    const key = revision(event);
    if (
      canSkip(latest.current, event) &&
      !opened.current.has(key) &&
      !impressions.current.has(key)
    ) {
      impressions.current.add(key);
      engage(event, -0.05);
    }
  }
  return {
    profile,
    setProfile,
    snapshot,
    storageFailed,
    rerank: () => snapshotProfile(latest.current),
    patch,
    forget,
    progress,
    open,
    engage,
    original,
    pass,
  };
}

export function readingCredit(
  delta: number,
  credited: number,
  cap: number,
  thin: boolean,
) {
  const elapsed = Math.max(0, Math.min(delta, cap - credited));
  return { elapsed, score: (elapsed / cap) * (thin ? 0.25 : 2) };
}

// Count only sustained foreground activity, with a hard upper bound per opening.
export function useReading(
  event: Story | undefined,
  engage: (event: Story, n: number) => void,
) {
  const current = useRef(engage);
  current.current = engage;
  useEffect(() => {
    if (!event) return;
    const target = event;
    let last = performance.now(),
      active = last,
      credited = 0;
    function touch() {
      active = performance.now();
    }
    function visibility() {
      last = performance.now();
      touch();
    }
    const signals = ["keydown", "pointerdown", "scroll"];
    for (const name of signals)
      window.addEventListener(name, touch, { passive: true });
    document.addEventListener("visibilitychange", visibility);
    const timer = setInterval(() => {
      const now = performance.now();
      const delta = Math.min(5000, now - last);
      last = now;
      if (
        document.hidden ||
        !document.hasFocus() ||
        now - active > 60000 ||
        document.querySelector("dialog[open]")
      )
        return;
      const cap = Math.min(
        120000,
        15000 + target.sources.reduce((a, s) => a + s.text.length, 0) * 35,
      );
      const tick = readingCredit(
        delta,
        credited,
        cap,
        headlineOnly(target) && !target.claims.length,
      );
      if (tick.elapsed <= 0) return;
      credited += tick.elapsed;
      current.current(target, tick.score);
    }, 5000);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", visibility);
      for (const name of signals) window.removeEventListener(name, touch);
    };
  }, [event?.id, event?.version]);
}
export function useImpressions(
  events: Story[],
  pass: (event: Story) => void,
  layout = "list",
) {
  const current = useRef(pass);
  current.current = pass;
  const ids = JSON.stringify(events.map(revision));
  useEffect(() => {
    if (!window.IntersectionObserver) return;
    const stories = new Map(events.map((e) => [e.id, e]));
    const since = new Map<Element, number>();
    const active = () =>
      !document.hidden &&
      document.hasFocus() &&
      !document.querySelector('dialog[open], [aria-modal="true"]');
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (active() && entry.intersectionRatio >= 0.5)
            since.set(entry.target, entry.time);
          else {
            const start = since.get(entry.target);
            since.delete(entry.target);
            const story = stories.get(
              entry.target.getAttribute("data-story") ?? "",
            );
            if (
              story &&
              start !== undefined &&
              entry.time - start >= 2000 &&
              entry.boundingClientRect.bottom <
                entry.boundingClientRect.height / 2 &&
              active()
            )
              current.current(story);
          }
        }
      },
      { threshold: 0.5 },
    );
    const clear = () => since.clear();
    window.addEventListener("blur", clear);
    const dialogs = new MutationObserver(clear);
    dialogs.observe(document.body, {
      subtree: true,
      attributeFilter: ["open", "aria-modal"],
    });
    document.addEventListener("visibilitychange", clear);
    document
      .querySelectorAll("[data-story]")
      .forEach((node) => observer.observe(node));
    return () => {
      observer.disconnect();
      dialogs.disconnect();
      window.removeEventListener("blur", clear);
      document.removeEventListener("visibilitychange", clear);
    };
  }, [ids, layout]);
}
