// Run against the built reader. Identity, profile and paid-service endpoints are local fixtures.
import assert from "node:assert/strict";
import { chromium } from "playwright";
import { preview } from "vite";

const server = await preview({
  root: import.meta.dirname,
  build: { outDir: process.env.SETTINGS_PREVIEW || "dist" },
  preview: { host: "127.0.0.1", port: 0 },
});
const locales = [
  ["it", "Impostazioni", "Lettura", 320, "posizione tra dispositivi"],
  ["es", "Ajustes", "Lectura", 390, "posicion entre dispositivos"],
  ["en", "Settings", "Reading", 1280, "positions across devices"],
  ["fr", "Paramètres", "Lecture", 768, "position entre appareils"],
  ["de", "Einstellungen", "Lesen", 320, "geräteübergreifend"],
];
let browser;
try {
  browser = await chromium.launch({
    channel: process.env.CHROME_CHANNEL || "chrome",
  });
  for (const [lang, heading, reading, width, retention] of locales) {
    const page = await browser.newPage({
      viewport: { width, height: 800 },
      serviceWorkers: "block",
    });
    page.setDefaultTimeout(5000);
    const errors = [],
      writes = [],
      loads = [];
    page.on("pageerror", (error) => errors.push(error.message));
    const session = {
      enabled: true,
      local: true,
      signup: false,
      oidc: false,
      user: null,
    };
    let snapshot = { revision: 0, profile: null };
    const edition = {
      live: true,
      managed: true,
      route: "fixture",
      events: [],
      social: [],
      schedule: null,
      budget: {
        limit: 12,
        spent: 2,
        automatic: 50,
        prepared: 1,
        reset: "2027-01-01T00:00:00Z",
      },
    };
    let fail = true;
    await page.route(/\/(auth|api)\//, async (route) => {
      const req = route.request();
      const url = new URL(req.url());
      const send = (json, status = 200) => route.fulfill({ json, status });
      const path = url.pathname;
      if (path === "/auth/session") return send(session);
      if (path === "/auth/login") {
        session.user = {
          id: "reader",
          name: "Reader",
          username: "reader",
          linked: false,
          hasPassword: true,
          owner: true,
          session: "current",
        };
        return send(session);
      }
      if (req.headers()["x-riscontro-session"] !== "current")
        errors.push("Missing session " + path);
      if (path === "/auth/sessions") return send({ sessions: [] });
      if (path === "/api/v1/me/profile") {
        if (req.method() === "PUT") {
          const body = req.postDataJSON();
          snapshot = { revision: body.revision + 1, profile: body.profile };
        }
        return send(snapshot);
      }
      if (path === "/api/v1/edition") {
        loads.push(url.searchParams.get("lang"));
        return send(edition);
      }
      const body = req.postDataJSON();
      writes.push([req.method(), path, body]);
      if (path === "/api/v1/me/budget") {
        Object.assign(edition.budget, body);
        return send(edition.budget);
      }
      if (path === "/api/v1/me/schedule") {
        if (fail) {
          fail = false;
          return send({ error: "unavailable" }, 503);
        }
        edition.schedule = body.hour === null ? null : body;
        return send({ schedule: edition.schedule });
      }
      errors.push("Unexpected request " + path);
      return send({}, 404);
    });
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".signin select").selectOption(lang);
    await page.locator("[name=username]").fill("reader");
    await page.locator("[name=password]").fill("fixture only");
    await page.locator(".signin .primary").click();
    const open = page.locator(".tools .budget-open");
    const dialog = page.locator("dialog.settings[open]");
    const menu = dialog.locator("nav button");
    const limit = dialog.locator("[name=limit]");
    const search = dialog.locator("input[type=search]");
    const submit = dialog.locator(".settings-footer .primary");
    async function fits() {
      const overflows = await dialog.evaluate((el) =>
        [el, ...el.querySelectorAll(".settings-content,.settings-footer")]
          .filter((node) => node.scrollWidth > node.clientWidth + 1)
          .map((node) => node.className),
      );
      assert.deepEqual(
        overflows,
        [],
        lang + " horizontal overflow " + overflows,
      );
    }
    async function capture(view) {
      if (process.env.SHOTS && ["de", "en"].includes(lang))
        await page.screenshot({
          path: `${process.env.SHOTS}/settings-${lang}-${view}.png`,
        });
    }
    await open.click();
    assert.equal(loads[0], lang);
    assert.equal(await dialog.locator("h2").innerText(), heading);
    assert.equal(await menu.count(), 3);
    await capture("budget");
    await fits();
    await search.fill("zzzz-no-results");
    await dialog.locator(".settings-content [role=status]").waitFor();
    assert.equal(await menu.count(), 0);
    await search.fill(reading);
    await dialog.locator(".preferences select").waitFor();
    assert.equal(
      await dialog.locator(".preferences select").inputValue(),
      lang,
    );
    await search.fill(retention);
    await dialog.locator(".preferences select option[value='30']").waitFor({ state: "attached" });
    await search.clear();
    await menu.nth(1).click();
    // A pin for Europe or the world set on the phone shows here too.
    const pins = dialog.locator(".scopes button");
    assert.equal(await pins.count(), 4);
    const saved = () => page.waitForResponse((r) => r.request().method() === "PUT" && r.url().endsWith("/me/profile"));
    for (const expected of [["EU"], []]) {
      const answer = saved();
      await pins.nth(2).click();
      await answer;
      assert.equal(await pins.nth(2).getAttribute("aria-pressed"), String(!!expected.length));
      assert.deepEqual(snapshot.profile.pins, expected);
    }
    await capture("reading");
    await fits();
    await menu.first().click();
    await limit.fill("1001");
    await submit.click();
    assert.equal(writes.length, 0);
    await limit.fill("20");
    await dialog.locator("[name=hour]").selectOption("0");
    assert.equal(
      await dialog.locator("[name=scheduledLanguage]").inputValue(),
      lang,
    );
    page.once("dialog", (d) => d.dismiss());
    await page.keyboard.press("Escape");
    assert.equal(await limit.inputValue(), "20");
    await menu.last().click();
    await fits();
    await menu.first().click();
    assert.equal(await limit.inputValue(), "20");
    await submit.click();
    await dialog.locator("[role=alert]").waitFor();
    await fits();
    await submit.click();
    await dialog.waitFor({ state: "detached" });
    const call = ["PUT", "/api/v1/me/schedule", { hour: 0, lang }];
    assert.deepEqual(writes, [
      ["PUT", "/api/v1/me/budget", { limit: 20, automatic: 50 }],
      call,
      call,
    ]);
    await open.click();
    assert.equal(await limit.inputValue(), "20");
    assert.equal(await dialog.locator("[name=hour]").inputValue(), "0");
    await limit.fill("10");
    await dialog.locator(".settings-footer button:not(.primary)").click();
    assert.equal(await limit.inputValue(), "20");
    // The browser closes the dialog itself when Escape is refused repeatedly.
    await limit.fill("10");
    const refuse = (d) => d.dismiss();
    page.on("dialog", refuse);
    for (let i = 0; i < 4 && await dialog.count(); i++) {
      await page.keyboard.press("Escape");
      await page.waitForTimeout(50);
    }
    page.off("dialog", refuse);
    assert.equal(await dialog.count(), 0);
    await open.click();
    assert.equal(await limit.inputValue(), "20");
    await menu.last().click();
    await dialog.locator(".preferences > button").last().click();
    await page.locator(".account-sheet").waitFor();
    assert.equal(await dialog.count(), 0);
    assert.deepEqual(errors, []);
    console.log("Settings passed", lang, width);
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
