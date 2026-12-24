import { chromium } from "playwright";
import { preview } from "vite";
import { strict as assert } from "node:assert";

const server = await preview({
  root: import.meta.dirname,
  preview: { host: "127.0.0.1", port: 0 },
});
let browser;
try {
  browser = await chromium.launch({
    channel: process.env.CHROME_CHANNEL || "chrome",
  });
  for (const [width, lang] of [
    [1280, "it"],
    [390, "en"],
    [320, "es"],
  ]) {
    const page = await browser.newPage({ viewport: { width, height: 830 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(4000);
    const events = ["IT", "WORLD", "ES", "WORLD", "EU", "IT", "ES"].map(
      (country, i) => ({
        id: String(i),
        country,
        date: "2026-12-0" + (i + 1),
        version: 1,
        title: "Tetto agli affitti in Parlamento " + i,
        summary: "Il testo passa al Senato.",
        topic: "Politica",
        timeline: i === 0 ? ["1"] : [],
        claims: [],
        sources: [
          {
            id: "ref" + i,
            origin: "Il Quotidiano",
            outlet: "Il Quotidiano",
            lang: "it",
            title: "Titolo",
            date: "2026-12-01",
            text: "Una nuova legge sugli affitti",
            url: "https://example.org/report",
          },
        ],
      }),
    );
    const budget = {
      limit: 15,
      spent: 0,
      prepared: 0,
      automatic: 60,
      reset: "2026-12-22T00:00:00Z",
    };
    const edition = {
      live: true,
      route: "middle",
      managed: true,
      budget,
      events,
      social: [],
      schedule: null,
    };
    const writes = [];
    await page.route("**/auth/session", (route) =>
      route.fulfill({
        json: {
          enabled: false,
          user: null,
          oidc: false,
          local: false,
          signup: false,
        },
      }),
    );
    await page.route("**/api/v1/**", async (route) => {
      const path = new URL(route.request().url()).pathname.split("/").pop();
      const body = route.request().postDataJSON();
      if (body) writes.push({ path, body });
      if (path === "schedule") edition.schedule = body;
      const reply = {
        budget,
        claims: [{ kind: "answer", text: "Approvato", sources: ["ref1"] }],
      };
      await route.fulfill({
        json: path === "budget" ? budget : path === "ask" ? reply : edition,
      });
    });
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".tools select").selectOption(lang);
    await page.locator(".card").first().waitFor();
    const fits = async () =>
      assert.ok(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
        "layout overflow " + width,
      );
    await fits();
    assert.equal(writes.length, 0);
    await page.locator(".find input").fill("Parlamento 0");
    await page.locator(".card").click();
    await fits();
    await page.locator(".actions button").nth(0).click();
    await page.locator(".actions button").nth(1).click();
    assert.match(page.url(), /story=0/);
    await page.locator(".ask input").fill("What happened?");
    await page.locator(".ask .primary").click();
    await page.locator(".ref").first().click();
    await page.locator("#evidence").waitFor();
    assert.equal(
      await page.locator("#evidence a").getAttribute("href"),
      "https://example.org/report",
    );
    await page.locator(".tools button").click();
    await page.locator("[name=hour]").selectOption("7");
    await page.locator("dialog .primary").click();
    await page.locator("dialog").waitFor({ state: "hidden" });
    assert.deepEqual(edition.schedule, { lang, hour: 7 });
    await page.reload();
    await page.locator(".actions button").first().waitFor();
    assert.equal(await page.locator(".actions [aria-pressed=true]").count(), 2);
    await page.locator(".filter .scopes button").nth(2).click();
    await page.locator(".card").waitFor();
    assert.deepEqual(errors, []);
    console.log("passed live reader", width, lang);
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
