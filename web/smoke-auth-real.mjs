// Called by the isolated local-auth fixture while the real Rust server is up.
import { chromium } from "playwright";
import assert from "node:assert/strict";

export async function checkBrowser(origin, credentials) {
  const browser = await chromium.launch({
    channel: process.env.CHROME_CHANNEL || "chrome",
  });
  const errors = [];
  async function login() {
    const page = await browser.newPage();
    page.setDefaultTimeout(10000);
    page.on("pageerror", (e) => errors.push(e.message));
    const shell = await page.goto(origin);
    assert.equal(shell.status(), 200);
    assert.equal(shell.headers()["www-authenticate"], undefined);
    await page.locator("[name=username]").fill(credentials.username);
    await page.locator("[name=password]").fill(credentials.password);
    await page.locator(".signin .primary").click();
    await page.locator(".card").first().waitFor();
    return page;
  }
  try {
    const first = await login();
    const card = first.locator(".card").first();
    const id = await card.getAttribute("data-story");
    await card.click();
    const [saved] = await Promise.all([
      first.waitForResponse((response) => {
        const request = response.request();
        return (
          request.method() === "PUT" &&
          request.url() === origin + "/api/v1/me/profile" &&
          request.postDataJSON().profile.saved.includes(id)
        );
      }),
      first.locator("article .actions button").first().click(),
    ]);
    assert.ok(saved.ok());
    const second = await login();
    await second.locator(`.card[data-story="${id}"]`).click();
    assert.equal(
      await second.locator("article .actions button").first().getAttribute("aria-pressed"),
      "true",
    );
    await second.locator(".account-open").click();
    await second.locator(".account-sheet .exit").click();
    await second.locator(".signin [name=username]").waitFor();
    await second.reload();
    await second.locator(".signin [name=username]").waitFor();
    assert.equal(await second.locator(".card").count(), 0);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}
