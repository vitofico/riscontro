import { chromium } from "playwright";
import { strict as assert } from "node:assert";
const url = process.env.SMOKE_ORIGIN || "http://127.0.0.1:3917";
const browser = await chromium.launch({
  channel: process.env.CHROME_CHANNEL || "chrome",
});
try {
  const page = await browser.newPage();
  const context = page.context();
  await page.goto(url);
  await page.evaluate(() =>
    Promise.race([
      navigator.serviceWorker.ready.then(() => true),
      new Promise((_, reject) =>
        setTimeout(() => reject(Error("Installation failed")), 20000),
      ),
    ]),
  );
  const inventory = await page.evaluate(async () => {
    const keys = await caches.keys();
    const cache = await caches.open(
      keys.find((k) => k.startsWith("riscontro-shell-")),
    );
    return (await cache.keys()).map((req) => new URL(req.url).pathname);
  });
  console.log(inventory);
  assert.ok(
    inventory.includes("/offline.html") &&
      inventory.some((k) => k.endsWith(".js")),
  );
  assert.ok(
    inventory.every(
      (k) =>
        k.startsWith("/assets/") ||
        [
          "/",
          "/offline.html",
          "/mark.svg",
          "/app.webmanifest",
          "/riscontro-192.png",
          "/riscontro-512.png",
          "/riscontro-maskable-512.png",
        ].includes(k),
    ),
  );
  await page.reload();
  await page.locator("#root").waitFor();
  await context.setOffline(true);
  await page.goto(url + "/?story=test");
  await page.getByText("Try again").waitFor();
  assert.equal(new URL(page.url()).search, "?story=test");
  await context.setOffline(false);
  await page.getByText("Try again").click();
  await page.locator("#root").waitFor();
  assert.equal(new URL(page.url()).search, "?story=test");
  console.log("Public assets, offline navigation and reconnect passed");
} finally {
  await browser.close();
}
