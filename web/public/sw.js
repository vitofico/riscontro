// The production build injects shell. Never cache requests with private state.
const declared = new Set([...shell.required, ...shell.optional]);
const types = {
  js: /^(application|text)\/(javascript|ecmascript)$/,
  css: /^text\/css$/,
  html: /^text\/html$/,
  png: /^image\/png$/,
  svg: /^image\/svg\+xml$/,
  webmanifest: /^application\/(manifest\+)?json$/,
  woff2: /^font\/woff2$/,
};
function eligible(path, response) {
  const mime = response.headers
    .get("content-type")
    ?.split(";")[0]
    .trim()
    .toLowerCase();
  const kind = path === "/" ? "html" : path.split(".").pop();
  return (
    response.status === 200 &&
    !response.redirected &&
    types[kind]?.test(mime) &&
    !response.headers.has("content-range") &&
    !/(?:^|,)\s*(?:no-store|private|no-cache)\b/i.test(
      response.headers.get("cache-control") || "",
    ) &&
    !/(?:^|,)\s*(?:cookie|authorization|\*)\s*(?:,|$)/i.test(
      response.headers.get("vary") || "",
    )
  );
}

async function stage(cache, path) {
  const result = await fetch(path, {
    credentials: "omit",
    cache: "reload",
    redirect: "error",
    signal: AbortSignal.timeout(12000),
  });
  if (!eligible(path, result)) throw new Error("Public resource unavailable");
  await cache.put(path, result);
}
self.addEventListener("install", (event) => {
  event.waitUntil(
    (async () => {
      const cache = await caches.open(shell.version);
      const results = await Promise.allSettled(
        shell.required.map((path) => stage(cache, path)),
      );
      if (results.some((r) => r.status === "rejected")) {
        await caches.delete(shell.version);
        throw new Error("Incomplete shell");
      }
      await Promise.allSettled(
        shell.optional.map((path) => stage(cache, path)),
      );
    })(),
  );
});
// No skipWaiting. Retain the old generation until its last client closes.
self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.allSettled(
          keys
            .filter(
              (key) =>
                key.startsWith("riscontro-shell-") && key !== shell.version,
            )
            .map((key) => caches.delete(key)),
        ),
      )
      .catch(() => {}),
  );
});
async function cached(path) {
  try {
    const response = await caches.match(path, { cacheName: shell.version });
    if (response && eligible(path, response)) return response;
  } catch {
    /* storage disabled or evicted */
  }
}
async function load(request, path, navigation) {
  if (!navigation && path.startsWith("/assets/")) {
    const existing = await cached(path);
    if (existing) return existing;
  }
  let response;
  try {
    response = await fetch(
      request,
      navigation ? { signal: AbortSignal.timeout(8000) } : {},
    );
    if (response.status < 500) return response;
  } catch {
    /* Fall back only to a declared resource or the public landing page. */
  }
  return (
    (await cached(navigation ? "/offline.html" : path)) ||
    response ||
    Response.error()
  );
}
self.addEventListener("fetch", (event) => {
  const req = event.request;
  const url = new URL(req.url);
  if (
    req.method !== "GET" ||
    url.origin !== self.location.origin ||
    req.headers.has("range") ||
    req.headers.has("authorization")
  )
    return;
  const nav = req.mode === "navigate" && url.pathname === "/";
  if (!nav && (url.search || !declared.has(url.pathname))) return;
  // Only install writes the public shell. Never persist a runtime request,
  // user-specific HTML, a navigation query, or a stale deployment response.
  event.respondWith(load(req, url.pathname, nav));
});
