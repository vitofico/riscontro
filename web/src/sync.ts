import { cleanWatches, watched, watchLimit } from "./watch";
import { useEffect, useRef, useState } from "react";
import type { Language } from "./data";
import type { FollowRule, Profile } from "./profile";
import type { Requester } from "./session";

export type Preferences = Omit<
  Profile,
  "questions" | "positions" | "signals" | "corrections" | "soften" | "exports" | "savedDays" | "savedVersions"
> & { language: Language };
export type Revision = { revision: number; profile: Preferences | null };
export type AccountSync = { api: Requester; id: string; initial: Revision };
export const guestKey = "riscontro.profile.1";
export const signalKey = (id: string) => "riscontro.interests.1." + id;
export const isLanguage = (lang: unknown): lang is Language =>
  lang === "it" ||
  lang === "en" ||
  lang === "es" ||
  lang === "fr" ||
  lang === "de";
/** The stored choice, else the first browser language that the app speaks. */
export function readingLanguage(
  stored: unknown,
  browser: readonly string[] = navigator.languages ?? [],
): Language {
  return (
    [stored, ...browser.map((tag) => tag.toLowerCase().split("-")[0])].find(isLanguage) ?? "it"
  );
}
export function local(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function validStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((v) => typeof v === "string");
}
export function followRules(following: string[], value: Profile["rules"]) {
  const clean: Record<string, FollowRule> = {};
  if (value && typeof value === "object" && !Array.isArray(value)) {
    let count = 0;
    for (const id of following) {
      if (Object.hasOwn(Object.prototype, id) || !Object.hasOwn(value, id))
        continue;
      const rule = value[id];
      if (!rule || typeof rule !== "object") continue;
      const next: FollowRule = {};
      if (rule.confirm === true) next.confirm = true;
      const until = rule.until;
      if (
        typeof until === "string" &&
        /^\d{4}-\d{2}-\d{2}$/.test(until) &&
        Number.isFinite(Date.parse(until)) &&
        new Date(until).toISOString().slice(0, 10) === until
      )
        next.until = until;
      if (next.until || next.confirm) {
        clean[id] = next;
        if (++count === 500) break;
      }
    }
  }
  return Object.keys(clean).length ? clean : undefined;
}
// Whitelist all fields. A profile loaded from another device cannot opt into
// uploading local behavioural signals, passwords or connection credentials.
function validPlaces(p:Partial<Profile>){
  const cutoff=Math.max(p.clearAt??0,Date.now()-(p.retention??7)*86400000);
  if(p.retention===0)return {};
  return Object.fromEntries(Object.entries(p.places??{})
    .filter(([id,v])=>/^[\w-]{1,128}$/.test(id)&&!Object.hasOwn(Object.prototype,id)&&v&&Number.isSafeInteger(v.at)&&v.at>cutoff&&
      Number.isInteger(v.version)&&v.version>=0&&Number.isInteger(v.paragraph)&&v.paragraph>=0&&v.paragraph<=512&&
      (v.receipt===undefined||typeof v.receipt==="string"&&/^[a-f0-9-]{36}$/i.test(v.receipt))&&!(p.read?.[id]?.at!>=v.at))
    .sort((a,b)=>b[1].at-a[1].at).slice(0,100)
    .map(([id,{at,version,paragraph,receipt}])=>[id,{at,version,paragraph,receipt}]));
}
export function preferences(value: unknown, language: Language): Preferences {
  const p = (value ?? {}) as Partial<Profile>;
  const read: Profile["read"] = {};
  for (const [id, c] of Object.entries(p.read ?? {})) {
    if (
      !c ||
      !Number.isFinite(c.at) ||
      !Number.isInteger(c.version) ||
      typeof c.date !== "string" ||
      !validStrings(c.ids) ||
      Object.hasOwn(Object.prototype, id)
    )
      continue;
    read[id] = { at: c.at, date: c.date, version: c.version, ids: c.ids };
  }
  const following = validStrings(p.following) ? p.following : [];
  const rules = followRules(following, p.rules);
  return {
    language,
    ...(rules ? { rules } : {}),
    initialized: !!p.initialized,
    saved: validStrings(p.saved) ? p.saved : [],
    following,
    watch: watched(p.watch),
    watchRules:cleanWatches(watched(p.watch),p.watchRules),
    pins: validStrings(p.pins)
      ? p.pins.filter((c) => ["IT", "ES", "EU", "WORLD"].includes(c))
      : [],
    paused: !!p.paused,
    retention: [0,1,7,30].includes(p.retention!) ? p.retention : undefined,
    clearAt: Number.isSafeInteger(p.clearAt)?p.clearAt:undefined,
    places:validPlaces(p),
    chronological: !!p.chronological,
    read,
  };
}
export function importedProfile() {
  try {
    const raw = local(guestKey);
    if (!raw) return null;
    const p = JSON.parse(raw);
    if (
      !p ||
      !(
        p.saved?.length ||
        p.following?.length ||
        p.watch?.length ||
        p.pins?.length ||
        Object.keys(p.read ?? {}).length
      )
    )
      return null;
    const lang = local("language");
    return preferences(p, isLanguage(lang) ? lang : "it");
  } catch {
    return null;
  }
}
export async function fetchProfile(api: Requester, known?: Revision):Promise<Revision> {
  const result = await api<Revision & {unchanged?: boolean}>("me/profile" + (known ? "?since="+known.revision : ""));
  if (result.unchanged) {
    if (!known || known.revision !== result.revision) throw new Error("invalid");
    return known;
  }
  if (!Number.isSafeInteger(result.revision) || result.revision < 0)
    throw new Error("invalid");
  if (result.profile) {
    const lang = result.profile.language;
    result.profile = preferences(
      result.profile,
      isLanguage(lang) ? lang : "it",
    );
  }
  return result;
}
const same = (a: unknown, b: unknown) =>
  JSON.stringify(a) === JSON.stringify(b);
function edits(before: string[], mine: string[], remote: string[]) {
  return Array.from(
    new Set([
      ...remote.filter((id) => !before.includes(id) || mine.includes(id)),
      ...mine.filter((id) => !before.includes(id)),
    ]),
  );
}
function watchChoices(before: Preferences, mine: Preferences, remote: Preferences) {
  return watched(edits(before.watch, mine.watch, remote.watch), 2 * watchLimit);
}

export function expiryChoices(before:Preferences,mine:Preferences,remote:Preferences){
  return edits(before.following,mine.following,remote.following).flatMap(id=>{
    const base=before.rules?.[id]?.until??"", local=mine.rules?.[id]?.until??"", server=remote.rules?.[id]?.until??"";
    return local!==server && local!==base && server!==base ? [{id, local, server}] : [];
  });
}
export function merge(
  before: Preferences,
  mine: Preferences,
  remote: Preferences,
  selected?: string[],
  dates:Record<string,string>={},
) {
  // Leave local edits pending and surface the existing sync failure state
  // when combining concurrent additions exceeds the server limit.
  const choices = watchChoices(before, mine, remote);
  const watch = selected === undefined ? choices : choices.filter(item => selected.includes(item));
  if (watch.length > watchLimit || (selected && watch.length !== selected.length))
    throw new Error("watch_limit");
  const read = { ...remote.read };
  // Do not let a clock set far ahead win against a later deliberate read.
  const ceiling = Date.now()+300000;
  const time = (stamp:number) => stamp>ceiling ? 0 : stamp;
  for (const id of Object.keys(before.read))
    if (!mine.read[id] && same(read[id], before.read[id])) delete read[id];
  for (const [id, value] of Object.entries(mine.read)) {
    if (!same(value, before.read[id]) && (!read[id] || time(read[id].at) <= time(value.at)))
      read[id] = value;
  }
  const clearAt=Math.max(mine.clearAt??0,remote.clearAt??0)||undefined;
  const retention=mine.retention!==before.retention?mine.retention:remote.retention;
  const places={...remote.places};
  for(const [id,value] of Object.entries(mine.places??{})){
    if(!same(value,before.places?.[id])&&(!places[id]||time(places[id].at)<time(value.at)))places[id]=value;
  }
  if(clearAt)for(const id in read)if(read[id].at<=clearAt)delete read[id];
  const following = edits(before.following, mine.following, remote.following);
  const merged: Record<string, FollowRule> = {};
  for (const id of following) {
    if (Object.hasOwn(Object.prototype, id)) continue;
    const base = before.rules?.[id],
      local = mine.rules?.[id],
      server = remote.rules?.[id];
    merged[id] = {
      confirm:
        local?.confirm !== base?.confirm ? local?.confirm : server?.confirm,
      until: Object.hasOwn(dates,id) ? dates[id] : local?.until !== base?.until ? local?.until : server?.until,
    };
  }
  const rules = followRules(following, merged);
  const { rules: _previousRules, ...rest } = remote;
  return {
    ...rest,
    ...(rules ? { rules } : {}),
    saved: edits(before.saved, mine.saved, remote.saved),
    following,
    watch,
    watchRules:cleanWatches(watch,Object.fromEntries(watch.map(name=>[name,same(mine.watchRules?.[name],before.watchRules?.[name])?remote.watchRules?.[name]:mine.watchRules?.[name]]))),
    pins: same(mine.pins,before.pins)?remote.pins:edits(before.pins,remote.pins,mine.pins),
    read, clearAt,retention,places:validPlaces({places,read,clearAt,retention}),
    initialized:
      mine.initialized !== before.initialized
        ? mine.initialized
        : remote.initialized,
    language:
      mine.language !== before.language ? mine.language : remote.language,
    paused: mine.paused !== before.paused ? mine.paused : remote.paused,
    chronological:
      mine.chronological !== before.chronological
        ? mine.chronological
        : remote.chronological,
  };
}
export function bounded(p: Preferences) {
  const read = Object.entries(p.read)
    .sort((a, b) => b[1].at - a[1].at || (a[0]<b[0] ? -1 : a[0]>b[0] ? 1 : 0))
    .slice(0, 500);
  const packed = { ...p, read: Object.fromEntries(read) };
  // Prefer trimming the oldest cursors over losing explicit bookmarks or follows.
  const bytes = (value: unknown) =>
    new TextEncoder().encode(JSON.stringify(value)).length;
  let size = bytes(packed);
  while (size > 94 * 1024 && read.length) {
    const [id] = read.pop()!;
    size -= bytes(id) + bytes(packed.read[id]) + 1;
    delete packed.read[id];
  }
  if (size > 94 * 1024) throw new Error("profile_size");
  return packed;
}
export function useSync(
  account: AccountSync | undefined,
  profile: Profile,
  lang: Language,
  apply: (p: Preferences) => void,
) {
  const [conflict, setConflict] = useState<{next: Revision; choices: string[]; dates:ReturnType<typeof expiryChoices>}>();
  const [failure, fail] = useState<"conflict" | "size" | "network">();
  const active = useRef(true);
  const retryCount = useRef(0);
  const [acknowledged, setAcknowledged] = useState<number>();
  const [syncing, status] = useState(false);
  const base = useRef(account?.initial.profile ?? preferences(null, lang));
  const revision = useRef(account?.initial.revision ?? 0);
  const pref = preferences(profile, lang);
  const current = useRef(pref);
  const pending = useRef<Promise<void> | null>(null);
  const latest = useRef(apply);
  latest.current = apply;
  const key = JSON.stringify(pref);
  useEffect(() => {
    current.current = pref;
    if (account && !same(base.current, pref)) void flush();
  }, [key]);
  function accept(next: Revision, selected?:string[], datesPicked?:Record<string,string>) {
    if (!active.current) return;
    const remote = next.profile ?? preferences(null, lang);
    const choices = watchChoices(base.current, current.current, remote);
    const dates=expiryChoices(base.current,current.current,remote);
    if (!selected && (dates.length || choices.length > watchLimit)) {
      setConflict({next, choices,dates});
      throw new Error("watch_limit");
    }
    setConflict(undefined);
    const combined = same(base.current, current.current)
      ? remote
      : merge(base.current, current.current, remote, selected, datesPicked);
    base.current = remote;
    revision.current = next.revision;
    if (!same(current.current, combined)) {
      current.current = combined;
      latest.current(combined);
    }
  }
  function flush(refresh = false): Promise<void> {
    if (!account) return Promise.resolve();
    if (pending.current) return pending.current;
    const { api } = account;
    status(true);
    const task = (async () => {
      if (refresh) accept(await fetchProfile(api,{revision:revision.current,profile:base.current}));
      let retries = 0;
      while (active.current && !same(base.current, current.current)) {
        const sent = current.current;
        try {
          const payload = bounded(sent);
          const next = await api<Revision>("me/profile", {
            revision: revision.current,
            profile: payload,
          });
          if (!Number.isSafeInteger(next.revision)) throw new Error("invalid");
          base.current = sent;
          accept({ revision: next.revision, profile: preferences(next.profile??payload,lang) });
          retries = 0;
        } catch (error) {
          if (
            !(error instanceof Error) ||
            error.message !== "conflict" ||
            ++retries > 2
          )
            throw error;
          if (!active.current) return;
          await new Promise(resolve=>setTimeout(resolve,50+Math.random()*150));
          if (active.current) accept(await fetchProfile(api));
        }
      }
      retryCount.current=0;
      if (active.current) {
        setAcknowledged(Date.now());
        fail(undefined);
      }
    })()
      .catch(error => {
        retryCount.current++;
        const code = error instanceof Error ? error.message : "";
        fail(code==="conflict" || code==="watch_limit" ? "conflict" : code==="profile_size" ? "size" : "network");
      })
      .finally(() => {
        pending.current = null;
        status(false);
      });
    pending.current = task;
    return task;
  }
  useEffect(() => {
    if (!account) return;
    const refresh = () => {
      if (!document.hidden) void flush(true);
    };
    active.current=true;
    window.addEventListener("focus", refresh);
    window.addEventListener("online", refresh);
    let timer:number;
    function schedule(){
      timer=window.setTimeout(async()=>{
        if (!document.hidden && account) {
          await sharePoll(account.id, () => revision.current, async () => {
            if (!active.current || pending.current || document.hidden) return false;
            await flush(true);
            return retryCount.current===0;
          }, () => !same(base.current, current.current));
        }
        if (active.current) schedule();
      },60000*2**Math.min(4,retryCount.current));
    }
    schedule();
    return () => {
      active.current=false;
      window.removeEventListener("focus", refresh);
      window.removeEventListener("online", refresh);
      window.clearTimeout(timer);
    };
  }, []);
  const unsaved = !!failure && !same(base.current, pref);
  useEffect(() => {
    if (!unsaved) return;
    const ask = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener("beforeunload", ask);
    return () => window.removeEventListener("beforeunload", ask);
  }, [unsaved]);
  function resolve(selected: string[], picked:Record<string,string>) {
    if (!conflict || pending.current || selected.length > watchLimit) return;
    const choices = watchChoices(base.current, current.current, conflict.next.profile ?? preferences(null,lang));
    const dates=expiryChoices(base.current,current.current,conflict.next.profile??preferences(null,lang));
    if (!same(dates,conflict.dates) || !same(choices, conflict.choices)) {
      void flush(true);
      return;
    }
    if(dates.some(({id,local,server})=>![local,server].includes(picked[id]))) return;
    accept(conflict.next, selected,picked);
    void flush();
  }
  return { acknowledged, conflict, resolve, failure, failed:!!failure, unsaved, syncing, retry: () => void flush(true) };
}

// Store only the time and revision. A tab with an older revision must still
// fetch its own authenticated copy. Focus, reconnect and unsent edits always
// bypass this.
export async function sharePoll(id:string, revision:()=>number, poll:()=>Promise<boolean>, unsent:()=>boolean){
  const key="riscontro.poll.1."+id;
  if (!navigator.locks || unsent()) { await poll(); return; }
  let started=false;
  try {
    await navigator.locks.request(key, async()=>{
      started=true;
      try {
        const last=JSON.parse(localStorage.getItem(key) || "null");
        const elapsed=Date.now()-last?.time;
        if(last?.revision===revision() && elapsed>=0 && elapsed<55000) return;
      } catch { /* Storage is optional. */ }
      if(await poll()){
        try { localStorage.setItem(key,JSON.stringify({time:Date.now(),revision:revision()})); } catch { /* private browsing */ }
      }
    });
  } catch { if(!started) await poll(); }
}
