import { watched, matchWatch } from "./watch";
import { guestKey, signalKey, local, type AccountSync } from "./sync";
import { useEffect, useRef, useState } from "react";
import { type Story } from "./data";

export type Scope =
  | "all"
  | "briefing"
  | "saved"
  | "following"
  | "updates"
  | "recent"
  | "discover";
type Signal = { score: number; at: number };
type Cursor = { at: number; version: number; date: string; ids: string[] };
export type Profile = {
  initialized?: boolean;
  saved: string[];
  following: string[];
  watch: string[];
  pins: string[];
  read: Record<string, Cursor>;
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
export function follows(profile: Profile, story: Story) {
  return followsThread(profile, story) || !!matchWatch(profile.watch, story);
}
export function followsThread(profile: Profile, story: Story) {
  return [story.id, ...story.timeline].some((id) =>
    profile.following.includes(id),
  );
}
export function updated(profile: Profile, story: Story) {
  const last = profile.read[story.id];
  if (last) return last.version !== story.version;
  return (
    follows(profile, story) &&
    !story.timeline.some(
      (id) => profile.read[id] && profile.read[id].date > story.date,
    )
  );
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
    ["Economy", "Economia", "Economía"],
    ["World", "Esteri", "Internacional"],
    ["Politics", "Politica", "Política"],
    ["News", "Attualità", "Actualidad"],
  ].flatMap((row) => row.map((label) => [label, row[0]] as const)),
);
function topics(event: Story) {
  const topic = canonical.get(event.topic) ?? event.topic;
  return [
    "country:" + event.country,
    "topic:" + topic,
    "joint:" + event.country + ":" + topic,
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
  for (const key of topics(event)) {
    const score = weight(signals[key], now);
    signals[key] = {
      score: Math.max(-1, Math.min(10, score + change)),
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
      version: event.version,
      date: event.date,
      ids: event.sources.map((s) => s.id),
    },
  };
  const recent = Object.entries(read)
    .sort((a, b) => b[1].at - a[1].at)
    .slice(0, 500);
  return {
    ...learn(profile, event, 0.5, now),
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
export function rank(events: Story[], profile: Profile, now = Date.now()) {
  const candidates = events.map((event, index) => {
    const score = topics(event).reduce(
      (sum, key) => sum + weight(profile.signals[key], now),
      0,
    );
    return { event, index, score };
  });
  const ordered: Story[] = [];
  const reasons = new Map<string, Reason>();
  type Item = (typeof candidates)[number];
  const take = (item: Item | undefined, reason: Reason) => {
    if (!item || reasons.has(item.event.id)) return;
    reasons.set(item.event.id, reason);
    ordered.push(item.event);
  };
  if (profile.chronological) {
    candidates
      .sort((a, b) => b.event.date.localeCompare(a.event.date))
      .forEach((item) => take(item, "recent"));
    return { ordered, reasons };
  }
  // Preserve a fresh lead. Reserve positions for pins, world coverage and unfamiliar topics.
  const ranked = [...candidates].sort(
    (a, b) => b.score - a.score + (a.index - b.index) * -0.8,
  );
  const unseen = () => candidates.filter((c) => !reasons.has(c.event.id));
  const discovery = () => {
    const seenTopics = new Set(ordered.slice(-8).map((e) => e.topic));
    return unseen().sort(
      (a, b) =>
        Number(seenTopics.has(a.event.topic)) -
          Number(seenTopics.has(b.event.topic)) ||
        a.score - b.score ||
        Number(!!profile.read[a.event.id]) -
          Number(!!profile.read[b.event.id]) ||
        a.index - b.index,
    )[0];
  };
  take(candidates[0], "edition");
  for (const pin of profile.pins)
    if (!ordered.some((s) => s.country === pin))
      take(
        unseen().find((c) => c.event.country === pin),
        "pinned",
      );
  take(
    unseen().find((c) => c.event.country === "WORLD"),
    "world",
  );
  take(discovery(), "discover");
  take(
    unseen().find(
      (c) => follows(profile, c.event) && updated(profile, c.event),
    ),
    "updates",
  );
  take(
    unseen().find((c) => c.event.country === "WORLD"),
    "world",
  );
  while (ordered.length < candidates.length) {
    const n = ordered.length % 20;
    if (n === 10 || n === 16) take(discovery(), "discover");
    else {
      const next = ranked.find((c) => !reasons.has(c.event.id));
      if (!next) break;
      take(next, next.score > 0 ? "personal" : "edition");
    }
  }
  return { ordered, reasons };
}
const normalize = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
export function search(
  events: Story[],
  scope: Scope,
  query: string,
  p: Profile,
  discoveries: Set<string>,
) {
  const term = normalize(query.trim());
  const found = events.filter((e) => {
    if (scope === "saved" && !p.saved.includes(e.id)) return false;
    if (scope === "following" && !follows(p, e)) return false;
    if (scope === "updates" && (!follows(p, e) || !updated(p, e))) return false;
    if (scope === "recent" && !p.read[e.id]) return false;
    if (scope === "discover" && !discoveries.has(e.id)) return false;
    return (
      !term ||
      normalize(
        [
          e.topic,
          e.title,
          e.summary,
          ...e.sources.flatMap((s) => [s.outlet, s.title, s.text]),
        ].join(" "),
      ).includes(term)
    );
  });
  if (scope === "updates")
    return found.sort((a, b) => b.date.localeCompare(a.date));
  return scope === "recent"
    ? found.sort((a, b) => p.read[b.id].at - p.read[a.id].at)
    : found;
}
export function restore(account?: AccountSync): Profile {
  if (account) {
    const server = account.initial.profile ?? empty;
    let signals: Profile["signals"] = {};
    try {
      const cached = JSON.parse(local(signalKey(account.id)) ?? "{}");
      for (const [k, v] of Object.entries(cached as Profile["signals"])) {
        if (v && Number.isFinite(v.at) && Number.isFinite(v.score))
          signals[k] = { at: v.at, score: v.score };
      }
    } catch {
      /* No local behavioural data available. */
    }
    return { ...server, signals };
  }
  try {
    const saved = JSON.parse(local(guestKey) ?? "{}");
    return { ...empty, ...saved, watch: watched(saved?.watch) };
  } catch {
    return empty;
  }
}
export function useProfile(account?: AccountSync) {
  const [profile, setProfile] = useState(() => restore(account));
  const [snapshot, snapshotProfile] = useState(profile);
  const impressions = useRef(new Set<string>());
  const opened = useRef(new Set<string>());
  useEffect(() => {
    try {
      if (account)
        localStorage.setItem(
          signalKey(account.id),
          JSON.stringify(profile.signals),
        );
      else localStorage.setItem(guestKey, JSON.stringify(profile));
    } catch {
      /* In-memory fallback */
    }
  }, [profile]);
  const patch = (changes: Partial<Profile>) => {
    const next = { ...profile, ...changes };
    setProfile(next);
    snapshotProfile(next);
  };
  function forget() {
    opened.current.clear();
    impressions.current.clear();
    patch({ signals: {}, read: {} });
  }
  function open(event: Story) {
    opened.current.add(event.id);
    setProfile((p) => record(p, event));
  }
  function engage(event: Story, score: number) {
    setProfile((p) => learn(p, event, score));
  }
  function pass(event: Story) {
    if (!opened.current.has(event.id) && !impressions.current.has(event.id)) {
      impressions.current.add(event.id);
      engage(event, -0.05);
    }
  }
  return {
    profile,
    setProfile,
    snapshot,
    rerank: () => snapshotProfile(profile),
    patch,
    forget,
    open,
    engage,
    pass,
  };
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
      if (credited >= cap) return;
      credited += delta;
      current.current(target, (delta / cap) * 2);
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
  const ids = events.map((e) => e.id).join(",");
  useEffect(() => {
    if (!window.IntersectionObserver) return;
    const since = new Map<Element, number>();
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!document.hidden && entry.intersectionRatio >= 0.5)
            since.set(entry.target, entry.time);
          else {
            const start = since.get(entry.target);
            since.delete(entry.target);
            const story = events.find(
              (e) => e.id === entry.target.getAttribute("data-story"),
            );
            if (
              story &&
              start !== undefined &&
              entry.time - start >= 2000 &&
              entry.boundingClientRect.bottom <
                entry.boundingClientRect.height / 2 &&
              !document.hidden
            )
              current.current(story);
          }
        }
      },
      { threshold: 0.5 },
    );
    const clear = () => since.clear();
    document.addEventListener("visibilitychange", clear);
    document
      .querySelectorAll("[data-story]")
      .forEach((node) => observer.observe(node));
    return () => {
      observer.disconnect();
      document.removeEventListener("visibilitychange", clear);
    };
  }, [ids, layout]);
}
