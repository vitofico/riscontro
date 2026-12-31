import { chromium } from "playwright";
import assert from "node:assert/strict";

const browser = await chromium.launch({
  channel: process.env.CHROME_CHANNEL || "chrome",
});
try {
  for (const width of [1350, 390, 320]) {
    const page = await browser.newPage({ viewport: { width, height: 920 } });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("response", (r) => {
      if (r.status() >= 400) errors.push(r.url() + " " + r.status());
    });
    await page.goto(process.env.SMOKE_ORIGIN || "http://127.0.0.1:3917");
    await page.locator(".open-more").click();
    await page.waitForSelector(".prep-tools .prep:enabled");
    // Seven developments, including three in the same housing event.
    assert.equal(await page.locator(".card").count(), 5);
    assert.equal(await page.locator(".card[data-episode='demo-es-rent']").count(), 1);
    const fits = async () =>
      assert.ok(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
        "layout overflow " + width,
      );
    await fits();
    await page.evaluate(() => document.fonts.ready);
    if (process.env.SHOTS)
      await page.screenshot({
        path: process.env.SHOTS + "/ris-" + width + ".png",
      });
    // Five languages prepare three demo comparisons apiece. Increase only
    // this disposable reader’s allowance before switching editions.
    await page.locator(".tools .budget-open").click();
    await page.locator("[name=limit]").fill("30");
    await page.locator("dialog .primary").click();
    await page.locator("dialog").waitFor({ state: "hidden" });
    await page.locator(".card").first().click();
    for (const lang of ["it", "es", "fr", "de", "en"]) {
      console.log(width, lang);
      await page.selectOption("select", lang);
      await page.waitForSelector(".ref");
      assert.equal(await page.locator("html").getAttribute("lang"), lang);
      await fits();
      await page.locator(".ref").first().click();
      await page.locator("#evidence").waitFor();
      await page.locator(".tabs button").last().click();
      assert.equal(await page.locator(".event").count(), 3);
      await page.locator(".tabs button").first().click();
    }
    await page.locator(".tabs button").last().click();
    await page.locator(".event:enabled").first().click();
    await page.locator(".tools .budget-open").click();
    await page.locator("[name=limit]").fill("16");
    await page.locator("dialog .primary").click();
    await page.locator("dialog").waitFor({ state: "hidden" });
    await page.goto(process.env.SMOKE_ORIGIN || "http://127.0.0.1:3917/");
    await page.locator(".open-more").click();
    await page.waitForSelector(".prep-tools .prep:enabled");
    await page.locator(".tools .budget-open").click();
    assert.equal(
      await page.locator("dialog progress").getAttribute("value"),
      "15",
    );
    assert.equal(await page.locator("[name=limit]").inputValue(), "16");
    await page.keyboard.press("Escape");
    await page.locator(".card").nth(3).click();
    await page.locator("article .primary").click();
    await page.locator(".ref").first().waitFor();
    await page.locator(".tools .budget-open").click();
    assert.equal(
      await page.locator("dialog progress").getAttribute("value"),
      "16",
    );
    assert.deepEqual(errors, []);
    console.log("passed", width);
    await page.close();
  }
} finally {
  await browser.close();
}
