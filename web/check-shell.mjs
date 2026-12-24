import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import vm from "node:vm";

const code = await readFile(new URL("./dist/sw.js", import.meta.url), "utf8");
const { version, required, optional } = JSON.parse(
  code.split("\n")[0].slice(14, -1),
);
const origin = "https://example.test";
const hooks = {};
const cache = new Map(),
  removed = [];
const caches = {
  async open() {
    return { put: (path, response) => cache.set(path, response) };
  },
  async match(path) {
    return cache.get(path)?.clone();
  },
  async keys() {
    return [version, "riscontro-shell-1", "other"];
  },
  async delete(key) {
    removed.push(key);
    if (key === version) cache.clear();
  },
};
let fail,
  offline = false;
function fetch(path, options) {
  if (offline) throw Error("offline");
  if (typeof path !== "string") return new Response("down", { status: 503 });
  assert.equal(options.credentials, "omit");
  if (path === fail || optional.includes(path)) throw Error("unavailable");
  const type = path.endsWith(".js")
    ? "text/javascript"
    : path.endsWith(".css")
      ? "text/css"
      : "text/html";
  return new Response(path, { headers: { "Content-Type": type } });
}
const context = {
  self: {
    location: { origin },
    addEventListener: (name, fn) => (hooks[name] = fn),
  },
  caches,
  fetch,
  URL,
  Response,
  AbortSignal,
};
vm.runInNewContext(code, context);
function emit(name, request) {
  let promise;
  const capture = (p) => {
    promise = p;
  };
  hooks[name]({ request, waitUntil: capture, respondWith: capture });
  return promise;
}
fail = required.find((p) => p.endsWith(".js"));
assert.ok(fail);
await assert.rejects(emit("install"), /Incomplete/);
assert.equal(cache.size, 0);
fail = null;
await emit("install");
assert.equal(cache.size, required.length);
await emit("activate");
assert.deepEqual(removed, [version, "riscontro-shell-1"]);
for (const headers of [
  { "Cache-Control": "public, PRIVATE" },
  { "Cache-Control": "No-Store" },
  { Vary: "Cookie" },
  { "Content-Range": "bytes 1-3/4" },
  { "Content-Type": "text/plain" },
])
  assert.equal(
    context.eligible(
      "/",
      new Response("", {
        headers: { "Content-Type": "text/html", ...headers },
      }),
    ),
    false,
  );
const request = (path, mode = "cors") => ({
  url: new URL(path, origin).href,
  mode,
  method: "GET",
  headers: new Headers(),
});
for (const path of [
  "/api/me",
  "/assets/unknown.js",
  "/?token=value",
  "https://other.example/",
])
  assert.equal(emit("fetch", request(path)), undefined);
const nav = request("/?story=test", "navigate");
assert.equal(await (await emit("fetch", nav)).text(), "/offline.html");
offline = true;
assert.equal(await (await emit("fetch", nav)).text(), "/offline.html");
assert.equal(cache.size, required.length);
caches.match = async () => {
  throw Error("storage disabled");
};
offline = false;
assert.equal(
  (await emit("fetch", request(required.find((p) => p.endsWith(".js")))))
    .status,
  503,
);
