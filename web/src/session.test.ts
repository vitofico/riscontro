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
  guestKey,
  importedProfile,
  merge,
  preferences,
  signalKey,
} from "./sync";
import { empty, restore } from "./profile";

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
