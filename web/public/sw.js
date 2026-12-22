// Cache only public static files. Never store edition responses, AI output or credentials.
const version = "riscontro-shell-1";
const paths = [
  "/mark.svg",
  "/app.webmanifest",
  "/riscontro-192.png",
  "/riscontro-512.png",
];
self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(version).then((cache) => cache.addAll(paths)));
});
self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter(
              (key) => key.startsWith("riscontro-shell-") && key !== version,
            )
            .map((key) => caches.delete(key)),
        ),
      ),
  );
});
self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (
    url.search ||
    url.origin !== self.location.origin ||
    request.method !== "GET"
  )
    return;
  if (
    url.pathname !== "/" &&
    !paths.includes(url.pathname) &&
    !url.pathname.startsWith("/assets/")
  )
    return;
  event.respondWith(
    (async () => {
      const cache = await caches.open(version);
      try {
        const result = await fetch(request);
        if (
          result.ok &&
          !result.redirected &&
          !/private|no-store/.test(result.headers.get("cache-control") || "")
        ) {
          await cache.put(request, result.clone()).catch(() => {});
        }
        return result;
      } catch (e) {
        return (await cache.match(request)) || Response.error();
      }
    })(),
  );
});
