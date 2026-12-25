// Isolated identity fixture. No real account, identity provider or database.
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
    [320, "it"],
    [390, "es"],
    [1280, "en"],
  ]) {
    const page = await browser.newPage({
      viewport: { width, height: 890 },
      serviceWorkers: "block",
    });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (err) => errors.push(err.message));
    const options = {
      enabled: true,
      local: true,
      oidc: true,
      signup: true,
      user: null,
    };
    const user = {
      id: "reader",
      name: "Reader",
      username: "reader",
      linked: false,
      hasPassword: true,
      owner: true,
      session: "current",
    };
    const devices = ["current", "other"].map((id) => ({
      id,
      created: "2026-12-01T10:00:00Z",
      expires: "2027-01-01T00:00:00Z",
      method: "local",
    }));
    let snapshot = { revision: 0, profile: null };
    const stale = [];
    const edition = {
      live: true,
      managed: false,
      route: null,
      events: [],
      social: [],
      schedule: null,
      budget: {
        limit: 0,
        spent: 0,
        prepared: 0,
        automatic: 0,
        reset: "2027-01-01T00:00:00Z",
      },
    };
    await page.route(/\/(auth|api)\//, async (route) => {
      const request = route.request();
      const path = new URL(request.url()).pathname;
      const json = (data) => route.fulfill({ json: data });
      if (path === "/auth/session") return json(options);
      if (path === "/auth/login") {
        options.user = user;
        return json(options);
      }
      if (
        !options.user ||
        request.headers()["x-riscontro-session"] !== options.user.session
      ) {
        stale.push(path);
        return route.fulfill({
          status: 409,
          json: { error: "identity_changed" },
        });
      }
      if (path === "/api/v1/me/profile") {
        if (request.method() === "PUT") {
          const body = request.postDataJSON();
          if (body.revision !== snapshot.revision)
            return route.fulfill({ status: 409, json: { error: "conflict" } });
          snapshot = { revision: body.revision + 1, profile: body.profile };
        }
        return json(snapshot);
      }
      if (path === "/api/v1/edition") return json(edition);
      if (path === "/auth/sessions") return json({ sessions: devices });
      if (path === "/auth/revoke") {
        devices.pop();
        return json({});
      }
      if (path === "/auth/logout") {
        options.user = null;
        return json({});
      }
      return route.fulfill({ status: 404, json: { error: "invalid" } });
    });
    await page.addInitScript(() =>
      localStorage.setItem(
        "riscontro.profile.1",
        JSON.stringify({ saved: ["private"] }),
      ),
    );
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".signin select").selectOption(lang);
    assert.equal(
      await page.locator(".oidc").getAttribute("href"),
      "/auth/login/oidc",
    );
    const fits = async () =>
      assert.ok(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      );
    await fits();
    await page.locator(".signin .switch").click();
    await page.locator("[name=confirm]").waitFor();
    const reveal = page.locator(".reveal-password input");
    await reveal.check();
    assert.equal(await page.locator("[name=confirm]").getAttribute("type"), "text");
    assert.equal(await page.locator("[name=password]").getAttribute("spellcheck"), "false");
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await page.locator("[name=confirm][type=password]").waitFor();
    await reveal.check();
    await page.locator(".signin .switch").click();
    await page.locator("[name=password][type=password]").waitFor();
    await page.locator("[name=username]").fill("reader");
    await page.locator("[name=password]").fill("fixture only");
    await page.locator(".signin .primary").click();
    await page.locator(".account-open").click();
    await page.locator(".device button").click();
    await page.locator(".device button").waitFor({ state: "detached" });
    assert.equal(await page.locator(".device").count(), 1);
    await fits();
    assert.equal(snapshot.profile?.saved.includes("private") ?? false, false);
    await page.locator(".account-sheet .exit").click();
    await page.locator(".signin [name=username]").waitFor();
    assert.equal(await page.locator(".account-open").count(), 0);
    assert.deepEqual(stale, []);
    assert.deepEqual(errors, []);
    console.log("passed account flow", width, lang);
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
