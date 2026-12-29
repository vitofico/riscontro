// Run only against a disposable test database. Start the debug binary in demo
// mode with no inherited model, proxy, identity provider or feed configuration.
import { checkBrowser } from "../web/smoke-auth-real.mjs";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { createServer } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const { DATABASE_URL, RISCONTRO_TEST_PASSWORD } = process.env;
assert.ok(DATABASE_URL, "Set DATABASE_URL to a disposable database");
const secret = () => randomBytes(32).toString("hex");
const ownerPassword = RISCONTRO_TEST_PASSWORD || secret();
assert.ok(ownerPassword.length >= 32);
const probe = createServer();
probe.listen(0, "127.0.0.1");
await once(probe, "listening");
const bind = "127.0.0.1:" + probe.address().port;
const origin = "http://" + bind;
await new Promise((resolve) => probe.close(resolve));

const child = spawn("./target/debug/riscontro", [], {
  cwd: fileURLToPath(new URL("../", import.meta.url)),
  env: {
    BIND: bind,
    PUBLIC_ORIGIN: origin,
    OWNER_PASSWORD: ownerPassword,
    LOCAL_SIGNUP: "true",
    RISCONTRO_MODE: "demo",
    DATABASE_URL,
  },
  stdio: ["ignore", "ignore", "inherit"],
});
const closed = new Promise((resolve) => child.once("close", resolve));
let spawnError;
child.once("error", (error) => {
  spawnError = error;
});

async function admin(action, name, input, expected = 0) {
  const proc = spawn("./target/debug/riscontro", ["account-" + action, name], {
    cwd: fileURLToPath(new URL("../", import.meta.url)),
    env: { DATABASE_URL, RISCONTRO_MODE: "demo" },
    stdio: ["pipe", "ignore", "inherit"],
  });
  const result = once(proc, "close");
  proc.stdin.end(input ? input + "\n" : "");
  assert.equal((await result)[0], expected, "Operator command failed: " + action);
}

async function ready() {
  const end = Date.now() + 30_000;
  while (Date.now() < end) {
    if (spawnError) throw spawnError;
    assert.equal(child.exitCode, null, "Debug server exited before startup");
    try {
      const response = await fetch(origin + "/healthz", {
        signal: AbortSignal.timeout(1500),
      });
      await response.body?.cancel();
      if (response.ok) return;
    } catch {
      // The service may still be binding its socket or bootstrapping the owner.
    }
    await sleep(150);
  }
  assert.fail("Local authentication smoke server did not become ready");
}

const profile = "/api/v1/me/profile";
const edition = "/api/v1/edition?lang=it";
const budget = "/api/v1/me/budget";
const anonymous = {};
const denied = [401, 409];

async function request(client, path, body, expected = [200], extra = {}) {
  const method =
    body === undefined
      ? "GET"
      : [profile, budget].includes(path)
        ? "PUT"
        : "POST";
  const headers = {
    ...(body === undefined
      ? {}
      : { Origin: origin, "Content-Type": "application/json" }),
    ...(client.cookie ? { Cookie: client.cookie } : {}),
    ...(client.session ? { "X-Riscontro-Session": client.session } : {}),
    ...extra,
  };
  if (headers.Origin === null) delete headers.Origin;
  const response = await fetch(origin + path, {
    method,
    headers,
    body: JSON.stringify(body),
    redirect: "manual",
    signal: AbortSignal.timeout(15_000),
  });
  assert.equal(response.headers.get("www-authenticate"), null);
  if (path === edition && response.ok && client !== anonymous) {
    client.tag = response.headers.get("etag");
    assert.ok(client.tag);
    assert.equal(response.headers.get("content-encoding"), "gzip");
  }
  // Compressed responses must never carry session secrets.
  if (path.startsWith("/auth/"))
    assert.equal(response.headers.get("content-encoding"), null);
  const raw = await response.text();
  if (path === edition && response.ok)
    assert.equal(
      Number(response.headers.get("x-riscontro-size")),
      Buffer.byteLength(raw),
    );
  // Never emit credentials, cookies, session IDs or raw response payloads.
  assert.ok(
    expected.includes(response.status),
    method + " " + path + " returned " + response.status,
  );
  if (!response.ok) return;
  const data = raw ? JSON.parse(raw) : null;
  const cookies = response.headers
    .getSetCookie()
    .filter((c) => /^[^=;]+=[^;]+/.test(c));
  if (cookies.length && client !== anonymous) {
    assert.ok(
      cookies.some((c) => /;\s*HttpOnly\b/i.test(c)),
      "Missing HttpOnly",
    );
    client.cookie = cookies.map((c) => c.split(";")[0]).join("; ");
  }
  if (data?.user?.session && client !== anonymous)
    client.session = data.user.session;
  return data;
}

async function signIn(credentials, register = false) {
  const client = {};
  const data = await request(
    client,
    register ? "/auth/register" : "/auth/login",
    credentials,
    register ? [200, 201] : [200],
  );
  assert.ok(
    client.cookie && client.session && data.user.id,
    "Incomplete session",
  );
  const check = await request({ cookie: client.cookie }, "/auth/session");
  assert.ok(
    check.user?.id === data.user.id && check.user.session === client.session,
  );
  return { ...client, user: data.user };
}

const fresh = () => ({
  username: "reader" + randomBytes(7).toString("hex"),
  password: secret(),
});
const ok = [200, 204];

try {
  await ready();
  const startup = await request(anonymous, "/auth/session");
  assert.ok(
    startup.enabled && startup.local && startup.signup && !startup.oidc,
  );
  assert.equal(startup.user, null);
  await request(anonymous, edition, undefined, [401]);
  const owner = await signIn({ username: "owner", password: ownerPassword });
  assert.equal(owner.user.owner, true);
  assert.equal(owner.user.id, "00000000-0000-4000-8000-000000000001");
  if (process.env.RISCONTRO_TEST_LEGACY === "true") {
    const migrated = await request(owner, edition);
    assert.equal(migrated.budget.limit, 37);
    assert.equal(migrated.budget.automatic, 42);
  }
  const editionTitles = new Set();
  for (const language of ["en", "it", "es", "de", "fr"]) {
    const view = await request(owner, "/api/v1/edition?lang=" + language);
    assert.equal(view.events.length, 7);
    assert.ok(view.events.every(story => story.title && story.summary));
    editionTitles.add(view.events[0].title);
  }
  assert.equal(editionTitles.size, 5);
  const browserReader = fresh();
  await signIn(browserReader, true);
  await checkBrowser(origin, browserReader);

  const first = fresh();
  const a = await signIn(first, true);
  const b = await signIn(fresh(), true);
  assert.ok(a.user.id !== b.user.id && !a.user.owner && a.user.hasPassword);
  await request(anonymous, "/auth/register", first, [409]);
  const tablet = await signIn(first);
  assert.ok(tablet.user.id === a.user.id && tablet.session !== a.session);
  await request({ cookie: a.cookie }, edition, undefined, denied);
  await request({ session: a.session }, edition, undefined, denied);
  await request(
    { cookie: a.cookie, session: b.session },
    edition,
    undefined,
    denied,
  );
  await request(
    { cookie: a.cookie, session: tablet.session },
    edition,
    undefined,
    denied,
  );

  const incremental = { "X-Riscontro-Delta": "1" };
  const initialEdition = await request(a, edition, undefined, [200], incremental);
  assert.equal(initialEdition.delta, undefined);
  const oldTag = a.tag;
  await request(tablet, edition, undefined, [304], { "If-None-Match": oldTag });
  const otherEdition = await request(b, edition, undefined, [200], {
    ...incremental,
    "If-None-Match": oldTag,
  });
  assert.equal(otherEdition.delta, undefined);
  await request(anonymous, edition, undefined, [401], {
    "If-None-Match": oldTag,
  });
  const none = await request(a, "/api/v1/ask", {
    lang: "it",
    question: "zzyyxx",
  });
  assert.deepEqual(none.events, []);
  assert.deepEqual(none.claims, []);
  assert.equal(none.budget.spent, 0);
  await request(
    a,
    "/api/v1/ask",
    { lang: "it", question: "affitti", ids: ["missing"] },
    [409],
  );
  await request(
    a,
    "/api/v1/ask",
    { lang: "it", question: "affitti", ids: [] },
    [400],
  );
  await request(a, "/api/v1/ask", { lang: "it", question: "affitti" }, [401]);
  const original = await request(a, profile);
  assert.equal(original.profile, null);
  const write = {
    revision: original.revision,
    profile: {
      pins: ["IT"],
      saved: ["abc"],
      language: "de",
      watch: ["Pedro Sánchez", "Parlamento europeo"],
    },
  };
  await request(a, profile, write, [403], { Origin: null });
  await request(a, profile, write, [403], { Origin: "https://other.invalid" });
  await request(a, profile, write, [403], { Origin: "null" });
  await request(a, profile, write, [403], { "Sec-Fetch-Site": "cross-site" });
  await request(
    { cookie: a.cookie, session: b.session },
    profile,
    write,
    denied,
  );
  const saved = await request(a, profile, write);
  assert.ok(saved.revision > original.revision);
  assert.deepEqual(saved.profile, write.profile);
  assert.deepEqual(await request(a, profile + "?since=" + saved.revision), {revision:saved.revision, unchanged:true});
  assert.deepEqual(await request(a, profile + "?since=" + original.revision), saved);
  await request(
    tablet,
    profile,
    { ...write, profile: { pins: ["ES"] } },
    [409],
  );
  assert.deepEqual(await request(tablet, profile), saved);
  assert.equal((await request(b, profile)).profile, null);

  await request(a, budget, { limit: 1, automatic: 0 });
  await request(b, budget, { limit: 0, automatic: 0 });
  const patch = await request(tablet, edition, undefined, [200], {
    ...incremental,
    "If-None-Match": oldTag,
  });
  assert.deepEqual(patch.events, []);
  assert.deepEqual(patch.delta, {
    base: oldTag,
    previous: initialEdition.events.length,
    order: initialEdition.events.map((_, i) => i),
  });
  assert.equal(patch.budget.limit, 1);
  const compactTag = tablet.tag;
  const view = await request(tablet, edition, undefined, [200], {
    "If-None-Match": oldTag,
  });
  assert.equal(tablet.tag, compactTag);
  assert.deepEqual({ ...patch, events: view.events, delta: undefined }, { ...view, delta: undefined });
  console.log("Edition transfer bytes", JSON.stringify(patch).length, JSON.stringify(view).length);
  assert.equal(view.budget.limit, 1);
  assert.equal(view.budget.spent, 0);
  const [event, next] = view.events;
  const synth = (client, story, status) =>
    request(
      client,
      "/api/v1/events/" + story.id + "/syntheses",
      { lang: "it", version: story.version },
      status,
    );
  const comparison = await synth(a, event);
  assert.ok(comparison.claims.length > 0);
  const replay = await synth(tablet, event);
  assert.deepEqual(replay.claims, comparison.claims);
  assert.equal(replay.budget.spent, 1);
  assert.equal((await request(tablet, edition)).usage.cacheHits, 1);
  assert.equal((await request(b, edition)).usage.cacheHits, 0);
  await synth(a, next, [429]);
  await synth(b, event, [429]);
  const isolated = await request(b, edition);
  assert.equal(isolated.budget.spent, 0);
  assert.equal(isolated.budget.limit, 0);
  assert.ok(isolated.events.every((e) => !e.claims.length));

  const list = (await request(a, "/auth/sessions")).sessions;
  assert.ok(list.some((s) => s.id === tablet.session));
  assert.ok(!list.some((s) => s.id === b.session));
  await request(a, "/auth/revoke", { id: tablet.session }, ok);
  await request(tablet, edition, undefined, denied);
  assert.ok(
    !(await request(a, "/auth/sessions")).sessions.some(
      (s) => s.id === tablet.session,
    ),
  );

  const replacement = { username: first.username, password: secret() };
  await request(
    a,
    "/auth/password",
    { current: secret(), password: replacement.password },
    [401],
  );
  await request(
    a,
    "/auth/password",
    { current: first.password, password: replacement.password },
    ok,
  );
  const current = await request(a, "/auth/session");
  assert.ok(current.user?.id === a.user.id);
  await request(anonymous, "/auth/login", first, [401]);
  const renewed = await signIn(replacement);
  assert.deepEqual(await request(renewed, profile), saved);
  assert.equal((await request(renewed, edition)).budget.spent, 1);
  const stale = { ...renewed };
  await request(renewed, "/auth/logout", {}, ok);
  await request(stale, profile, undefined, denied);
  assert.ok((await request(stale, "/auth/session")).user === null);
  assert.equal((await request(b, profile)).profile, null);
  const managed = fresh();
  await admin("create", managed.username, managed.password);
  const oldLogin = await signIn(managed);
  const rotated = { username: managed.username, password: secret() };
  await admin("password", rotated.username, rotated.password);
  await request(oldLogin, edition, undefined, denied);
  await request(anonymous, "/auth/login", managed, [401]);
  const afterReset = await signIn(rotated);
  await admin("revoke", "ffffffff-ffff-4fff-8fff-ffffffffffff", undefined, 1);
  await admin("revoke", afterReset.user.id);
  await admin("revoke", afterReset.user.id);
  await request(afterReset, edition, undefined, denied);
  const beforeDisable = await signIn(rotated);
  await admin("disable", beforeDisable.user.id);
  await request(beforeDisable, edition, undefined, denied);
  await request(anonymous, "/auth/login", rotated, [401]);
  await admin("enable", beforeDisable.user.id);
  assert.equal((await signIn(rotated)).user.id, oldLogin.user.id);
  await request(beforeDisable, edition, undefined, denied);
  console.log(
    "Local authentication, CSRF, revocation, profile and budget isolation passed",
  );
} finally {
  if (child.exitCode === null && !spawnError) child.kill();
  const force = setTimeout(() => child.kill("SIGKILL"), 3000);
  try {
    await closed;
  } finally {
    clearTimeout(force);
  }
}
