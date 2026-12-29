// Device-only rendering checks against a disposable sign-in fixture.
import { chromium } from "playwright";
import { preview } from "vite";
import assert from "node:assert/strict";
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
    [1366, "en"],
    [360, "de"],
    [412, "fr"],
  ]) {
    const page = await browser.newPage({
      viewport: { width, height: 720 },
      serviceWorkers: "block",
      colorScheme: "light",
    });
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.setDefaultTimeout(5000);
    await page.route("**/auth/session", (route) =>
      route.fulfill({
        json: {
          enabled: true,
          local: true,
          oidc: true,
          signup: false,
          user: null,
        },
      }),
    );
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".signin select").selectOption(lang);
    const dialog = page.locator(".appearance-dialog");
    const show = async () => {
      await page.locator(".appearance-open").click();
      await dialog.waitFor();
      assert.ok(
        await dialog.evaluate((el) => el.clientWidth >= el.scrollWidth),
        "Appearance overflows its dialog",
      );
    };
    const choose = async (key, value) =>
      dialog
        .locator(`label:has(input[name="${key}"][value="${value}"])`)
        .click();
    const palette = async (id) =>
      page.locator(`html[data-palette="${id}"]`).waitFor();
    await palette("edicola");
    await show();
    const history = dialog.locator(".look-history button");
    const preview = dialog.locator(".appearance-preview");
    const compare = dialog.locator(".look-compare button");
    const scan = dialog.locator(".look-presets button").first();
    assert.ok(await history.first().isDisabled());
    await scan.click();
    assert.equal(await scan.getAttribute("aria-pressed"), "true");
    const draft = await page.evaluate(() => localStorage.getItem("riscontro.appearance.1"));
    const draftFont = await preview.evaluate(el => getComputedStyle(el).fontFamily);
    await compare.first().click();
    assert.equal(await preview.getAttribute("data-palette"), "vespro");
    await palette("edicola");
    await compare.last().click();
    assert.notEqual(await preview.evaluate(el => getComputedStyle(el).fontFamily), draftFont);
    assert.equal(await page.evaluate(() => localStorage.getItem("riscontro.appearance.1")), draft);
    await history.first().click();
    assert.equal(await scan.getAttribute("aria-pressed"), "false");
    await history.nth(1).click();
    assert.equal(await scan.getAttribute("aria-pressed"), "true");
    await history.last().click();
    assert.ok(await compare.last().isDisabled());
    await choose("day", "riviera");
    await choose("night", "fondale");
    await palette("riviera");
    await page.emulateMedia({ colorScheme: "dark" });
    await palette("fondale");
    await choose("night", "vespro");
    await palette("vespro");
    await choose("night", "fondale");
    await choose("scale", "large");
    await choose("contrast","high");
    await choose("spacing","spaced");
    await choose("targets","generous");
    await choose("typeface","device");
    assert.equal(await preview.locator("p[lang]").count(),5);
    await choose("contrast","standard");
    await choose("density", "compact");
    await choose("typeface", "sans");
    await choose("measure", "narrow");
    await page.keyboard.press("Escape");
    await dialog.waitFor({ state: "detached" });
    await page.reload();
    await palette("fondale");
    await page
      .locator(
        'html[data-scale="large"][data-density="compact"][data-typeface="sans"][data-measure="narrow"]',
      )
      .waitFor();
    await show();
    assert.ok(await history.first().isDisabled());
    await dialog.locator(".appearance-pair").click();
    await palette("aegean-dark");
    await page.emulateMedia({ colorScheme: "light" });
    await palette("aegean-light");
    await choose("mode", "oled");
    await palette("aegean-dark");
    assert.equal(
      await page
        .locator("html")
        .evaluate((el) => getComputedStyle(el).backgroundColor),
      "rgb(0, 0, 0)",
    );
    await dialog.locator(".line:last-child button:first-child").click();
    await palette("edicola");
    await dialog.locator(".primary").click();
    await dialog.waitFor({ state: "detached" });
    assert.ok(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
      "Sign-in layout overflow",
    );
    assert.deepEqual(errors, []);
    await page.close();
  }
  // Before the script runs, and on the offline page, the system theme decides.
  for (const colorScheme of ["light", "dark"]) {
    const page = await browser.newPage({ serviceWorkers: "block", colorScheme });
    await page.route("**/*.js", (route) => route.abort());
    const luminance = (role) => page.evaluate((role) => {
      const node = role === "color" ? document.body : [document.body, document.documentElement]
        .find((e) => getComputedStyle(e).backgroundColor !== "rgba(0, 0, 0, 0)");
      const [r, g, b] = getComputedStyle(node)[role].match(/\d+/g).map((v) => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4);
      return .2126 * r + .7152 * g + .0722 * b;
    }, role);
    for (const path of ["", "offline.html"]) {
      await page.goto(server.resolvedUrls.local[0] + path);
      const paper = await luminance("backgroundColor"), ink = await luminance("color");
      assert.equal(paper < .1, colorScheme === "dark", path + " paper in " + colorScheme);
      assert.ok((Math.max(paper, ink) + .05) / (Math.min(paper, ink) + .05) >= 4.5);
    }
    // A forced mode also colours the browser bar, whatever the system prefers.
    await page.unroute("**/*.js");
    await page.route("**/auth/session", (route) => route.fulfill({ json: { enabled: true, local: true, oidc: false, signup: false, user: null } }));
    await page.addInitScript(() => localStorage.setItem("riscontro.appearance.1", '{"mode":"oled"}'));
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator("html[data-theme=dark]").waitFor();
    assert.deepEqual(await page.locator("meta[name=theme-color]").evaluateAll((all) => all.map((e) => e.content)), ["#000000", "#000000"]);
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
