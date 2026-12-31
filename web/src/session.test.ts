import { afterEach, expect, it, vi } from "vitest";
import {
  client,
  providerAddress,
  strongEnough,
  usernamePattern,
  type User,
} from "./session";
import {
  bounded,
  expiryChoices,
  guestKey,
  importedProfile,
  merge,
  preferences,
  signalKey,
} from "./sync";
import { empty, restore } from "./profile";
import { authFailure } from "./authCopy";
import { failureLabel, temporary } from "./failure";

const user: User = {
  id: "a",
  name: "A",
  username: "reader",
  session: "binding",
  owner: true,
  linked: false,
  hasPassword: true,
};
afterEach(() => vi.unstubAllGlobals());
it("binds reads and writes to the original session, including password changes", async () => {
  const fetch = vi.fn(async (_path: string, _init: RequestInit) =>
    Response.json({}),
  );
  vi.stubGlobal("fetch", fetch);
  const api = client(user);
  await api("edition?lang=es");
  await api("me/profile", { revision: 2, profile: {} });
  await api("auth/password", { current: "old", password: "replacement" });
  expect(fetch.mock.calls.map(([url, init]) => [url, init.method])).toEqual([
    ["/api/v1/edition?lang=es", "GET"],
    ["/api/v1/me/profile", "PUT"],
    ["/auth/password", "POST"],
  ]);
  for (const [, init] of fetch.mock.calls)
    expect(init.headers).toMatchObject({ "X-Riscontro-Session": "binding" });
});
it("reuses an unchanged edition of the same session and language only", async () => {
  const sent: (string | undefined)[] = [];
  const fetch = vi.fn(async (path: string, init: RequestInit) => {
    const headers = init.headers as Record<string, string>;
    const tag = `"${headers["X-Riscontro-Session"]} ${path.split("=")[1]}"`;
    sent.push(headers["If-None-Match"]);
    return headers["If-None-Match"] === tag
      ? new Response(null, { status: 304, headers: { ETag: tag } })
      : Response.json({ events: [] }, { headers: { ETag: tag } });
  });
  vi.stubGlobal("fetch", fetch);
  const api = client(user);
  const first = await api("edition?lang=it");
  expect(await api("edition?lang=it")).toBe(first);
  const spanish = await api("edition?lang=es");
  expect(spanish).not.toBe(first);
  expect(await api("edition?lang=it")).not.toBe(first);
  expect(await client({ ...user, session: "other" })("edition?lang=it")).not.toBe(first);
  expect(sent).toEqual([undefined, '"binding it"', undefined, undefined, undefined]);
  // A failure is not kept, and a reply that changed replaces the old one.
  fetch.mockResolvedValueOnce(Response.json({ error: "database" }, { status: 503 }));
  await expect(api("edition?lang=it")).rejects.toThrow("database");
  const changed = { events: [1] };
  fetch.mockResolvedValueOnce(Response.json(changed, { headers: { ETag: '"binding it"' } }));
  expect(await api("edition?lang=it")).toEqual(changed);
  expect(await api("edition?lang=it")).toEqual(changed);
});
it("invalidates an old account on a session change without treating an AI rejection as logout", async () => {
  const expire = vi.fn();
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(Response.json({ error: "token" }, { status: 401 }))
    .mockResolvedValueOnce(
      Response.json({ error: "identity_changed" }, { status: 409 }),
    )
    .mockResolvedValueOnce(
      Response.json({ error: "session" }, { status: 401 }),
    );
  vi.stubGlobal("fetch", fetch);
  const api = client(user, undefined, expire);
  await expect(api("prepare", { lang: "it" })).rejects.toThrow("token");
  expect(expire).not.toHaveBeenCalled();
  await expect(api("me/profile")).rejects.toThrow("identity_changed");
  await expect(api("auth/sessions")).rejects.toThrow("session");
  expect(expire).toHaveBeenCalledTimes(2);
  expect(fetch).toHaveBeenCalledTimes(3);
});
it("isolates anonymous reading, device scores and signed-in settings", () => {
  const store = new Map([
    [
      guestKey,
      JSON.stringify({
        ...empty,
        saved: ["old"],
        signals: { guest: { score: 1, at: 1 } },
      }),
    ],
    [signalKey("a"), JSON.stringify({ spain: { score: 4, at: 5 } })],
  ]);
  vi.stubGlobal("localStorage", { getItem: (key: string) => store.get(key) });
  const initial = { revision: 0, profile: null };
  const a = restore({ id: "a", api: client(user), initial });
  const b = restore({ id: "b", api: client(user), initial });
  expect(a.saved).toEqual([]);
  expect(a.signals).toEqual({ spain: { score: 4, at: 5 } });
  expect(b.signals).toEqual({});
  expect(importedProfile()?.saved).toEqual(["old"]);
  expect(importedProfile()).not.toHaveProperty("signals");
  expect(preferences({ ...a, token: "never sync" }, "it")).not.toHaveProperty(
    "token",
  );
  expect(preferences(a, "it")).not.toHaveProperty("signals");
});
it("preserves independent edits and deliberate removals on revision conflict", () => {
  const before = preferences(
    { ...empty, saved: ["one"], following: ["two"] },
    "it",
  );
  const mine = { ...before, saved: ["mine"], paused: true };
  const other = {
    ...before,
    saved: ["one", "theirs"],
    following: [],
    language: "es" as const,
  };
  expect(merge(before, mine, other)).toMatchObject({
    saved: ["theirs", "mine"],
    following: [],
    paused: true,
    language: "es",
  });
});
it("drops oldest cursors first while staying below the document cap", () => {
  const read = Object.fromEntries(
    Array.from({ length: 500 }, (_, i) => [
      String(i),
      { at: i, date: "2026-01-01", version: 1, ids: ["a".repeat(220)] },
    ]),
  );
  const packed = bounded(preferences({ ...empty, read, saved: ["one"] }, "en"));
  expect(packed.read["0"]).toBeUndefined();
  expect(packed.read["499"]).toBeDefined();
  expect(packed.saved).toEqual(["one"]);
  expect(new TextEncoder().encode(JSON.stringify(packed)).length).toBeLessThan(
    96 * 1024,
  );
});
it("validates provider redirects, local usernames and UTF-8 password limits", () => {
  expect(() => providerAddress("javascript:void(0)")).toThrow();
  expect(() => providerAddress("http://auth.example.org")).toThrow();
  expect(providerAddress("https://auth.example.org/link")).toBe(
    "https://auth.example.org/link",
  );
  expect(strongEnough("short")).toBe(false);
  expect(strongEnough("é".repeat(513))).toBe(false);
  const pattern = new RegExp("^" + usernamePattern + "$");
  expect(pattern.test("user-1.name")).toBe(true);
  expect(pattern.test("-user")).toBe(false);
});
it("discards a late response from a previous identity", async () => {
  const signal = new AbortController();
  const fetch = vi.fn(async () => {
    signal.abort();
    return Response.json({ owner: "previous" });
  });
  vi.stubGlobal("fetch", fetch);
  await expect(client(user, signal.signal)("edition")).rejects.toMatchObject({
    name: "AbortError",
  });
});

it("gives up on a silent server except while AI work runs", async () => {
  vi.useFakeTimers();
  try {
    // Answers only when the caller gives up.
    vi.stubGlobal("fetch", vi.fn((_: string, { signal }: RequestInit) =>
      new Promise((_, reject) => signal!.addEventListener("abort", () => reject(new Error("aborted"))))));
    const page = new AbortController();
    const api = client(user, page.signal);
    const ended: string[] = [];
    const ask = (path: string, body?: object) => api(path, body).catch((error) => {
      ended.push(path);
      return error;
    });
    const save = ask("me/profile", { revision: 1 });
    void ask("auth/session");
    void ask("edition?lang=it");
    const answer = ask("events/x/ask", { question: "?" });
    await vi.advanceTimersByTimeAsync(19_999);
    expect(ended).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(ended).toEqual(["me/profile", "auth/session"]);
    expect(temporary(await save)).toBe(true);
    await vi.advanceTimersByTimeAsync(10_000);
    expect(ended.slice(2)).toEqual(["edition?lang=it"]);
    await vi.advanceTimersByTimeAsync(3_600_000);
    expect(ended).toHaveLength(3);
    page.abort();
    expect(await answer).toMatchObject({ name: "AbortError" });
  } finally { vi.useRealTimers(); }
});
it("lets a profile save of a size that browsers accept outlive the page", async () => {
  const fetch = vi.fn(async (_path: string, _init: RequestInit) => Response.json({}));
  vi.stubGlobal("fetch", fetch);
  const api = client(user);
  await api("me/profile", { profile: "a" });
  await api("me/profile", { profile: "語".repeat(23_000) });
  await api("me/profile");
  await api("ask", { question: "a" });
  expect(fetch.mock.calls.map(([, init]) => init.keepalive)).toEqual([true, false, false, false]);
});
it("names account failures for a reader who is signed in", () => {
  expect(authFailure(new Error("credentials"))).toBe("credentials");
  expect(authFailure(new Error("credentials"), true)).toBe("wrongPassword");
  expect(authFailure(new TypeError("Failed to fetch"))).toBe("unavailable");
  expect(authFailure(new TypeError("Failed to fetch"), true)).toBe("requestFailed");
  expect(authFailure(new Error("rate_limited"), true)).toBe("rate_limited");
});

import { hourLabel, upcomingRuns } from "./Settings";
it("previews two scheduled UTC runs through Madrid daylight saving",()=>{
  const runs=upcomingRuns(7,Date.parse("2026-03-28T06:00:00Z"));
  const local=new Intl.DateTimeFormat("en-GB",{timeZone:"Europe/Madrid",hour:"2-digit",minute:"2-digit"});
  expect(runs.map(d=>local.format(d))).toEqual(["08:00","09:00"]);
});

it.each([["2026-01-10T12:00:00Z","07:00 (06:00 UTC)"],["2026-07-10T12:00:00Z","08:00 (06:00 UTC)"]])(
  "names a preparation hour in local time from %s",(now,label)=>{
  vi.stubEnv("TZ","Europe/Rome");
  try{ expect(hourLabel(6,"it",Date.parse(now))).toBe(label); } finally { vi.unstubAllEnvs(); }
});

it("prevents a future cursor from dominating a deliberate read",()=>{
  const base=preferences(empty,"en");
  const cursor={at:Date.now(),version:3,date:"2026-03-01",ids:["x"]};
  const local={...base,read:{x:cursor}};
  const remote={...base,read:{x:{...cursor,at:cursor.at+86400000,version:2}}};
  expect(merge(base,local,remote).read.x.version).toBe(3);
  expect(merge(base,remote,local).read.x.version).toBe(3);
});
it("retains concurrent changes through an acknowledged save and a retry",()=>{
  const base=preferences(empty,"en");
  const sent={...base,saved:["one"]};
  const later={...sent,saved:["one","two"]};
  const server={...sent,following:["remote"]};
  expect(merge(sent,later,server)).toMatchObject({following:["remote"],saved:["one","two"]});
  expect(merge(base,sent,sent)).toEqual(sent);
});
it("fails visibly on excessive explicit data and bounds tied multilingual cursors",()=>{
  const base=preferences(empty,"de");
  expect(()=>bounded({...base,saved:["語".repeat(40000)]})).toThrow("profile_size");
  const records=Array.from({length:501},(_,i)=>["Über"+i,{at:1,version:1,ids:["語".repeat(100)],date:"2026-03-10"}]);
  const pack=()=>bounded({...base,read:Object.fromEntries(records)});
  const first=pack();records.reverse();
  expect(pack()).toEqual(first);
  expect(new TextEncoder().encode(JSON.stringify(first)).length).toBeLessThanOrEqual(94*1024);
});

it("offers both changed follow expiries, including removal",()=>{
  const base=preferences({...empty,following:["news"],rules:{news:{until:"2027-01-03"}}},"en");
  const mine={...base,rules:{news:{until:"2027-01-09"}}},server={...base,rules:{}};
  expect(expiryChoices(base,mine,server)).toEqual([{id:"news",local:"2027-01-09",server:""}]);
  expect(expiryChoices(base,base,server)).toEqual([]);
  expect(merge(base,mine,server,[],{news:""}).rules).toBeUndefined();
  expect(merge(base,mine,server,[],{news:"2027-01-09"}).rules).toEqual(mine.rules);
});

it("keeps a local pin reorder when the other edit is an unrelated save",()=>{
 const base=preferences({...empty,pins:["ES","IT"]},"en");
 const result=merge(base,{...base,pins:["IT","ES"]},{...base,saved:["a"]});
 expect(result.pins).toEqual(["IT","ES"]);
 expect(result.saved).toEqual(["a"]);
});

it("restores a saved edition number after article, title and read history have expired",()=>{
  const record=JSON.stringify({
    savedDays:{old:"2026-12-01"},savedVersions:{old:3,orphan:5}
  });
  vi.stubGlobal("localStorage",{getItem:(key:string)=>key==="riscontro.reader.1.a"?record:null});
  const initial={revision:1,profile:preferences({...empty,saved:["old"]},"it")};
  const a=restore({id:"a",api:client(user),initial});
  expect(a.savedVersions).toEqual({old:3});
  expect(a.savedDays?.old).toBe("2026-12-01");
  expect(a.read.old).toBeUndefined();
  expect(preferences(a,"it")).not.toHaveProperty("savedVersions");
  expect(restore({id:"b",api:client(user),initial}).savedVersions).toEqual({});
});

import { readingLanguage } from "./sync";
it("starts in the first supported browser language unless one was chosen", () => {
  expect(readingLanguage(null, ["de-AT", "en"])).toBe("de");
  expect(readingLanguage(null, ["pt", "es-MX"])).toBe("es");
  expect(readingLanguage(null, ["pt"])).toBe("it");
  expect(readingLanguage("fr", ["de-AT", "en"])).toBe("fr");
});

it.each<[unknown, string, boolean]>([
  [new Error("rate_limited"), "rateLimited", false],
  [new Error("model_rate_limited"), "rateLimited", false],
  [new Error("unavailable"), "serviceDown", true],
  [new Error("database"), "serviceDown", true],
  [new SyntaxError("<html>"), "serviceDown", true],
  [new TypeError("Failed to fetch"), "noConnection", true],
  [new Error("exhausted"), "exhausted", false],
  [new Error("token"), "token", false],
  [new Error("model"), "error", false],
  [new Error("toString"), "error", false],
])("names the failure %s and decides whether to try again", (error, label, again) => {
  expect(failureLabel(error, false, true)).toBe(label);
  expect(temporary(error)).toBe(again);
});
it("blames the connection only when the server did not answer", () => {
  expect(failureLabel(new Error("error"), false, false)).toBe("noConnection");
  expect(failureLabel(new Error("exhausted"), false, false)).toBe("exhausted");
  expect(failureLabel(new Error("token"), true, true)).toBe("managedError");
});
