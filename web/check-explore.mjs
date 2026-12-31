import { strict as assert } from "node:assert";

export async function checkExplore(browser, home) {
  const page = await browser.newPage({ viewport: { width: 360, height: 800 }, locale: "en" });
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  const today = new Date().toISOString().slice(0, 10);
  const prior = new Date(Date.now() - 86400000).toISOString().slice(0, 10);
  const events = ["Energy", "Culture", "Schools", "Transport", "Water", "Wind"].map((tag, i) => {
    const id = "report-" + i, title = "Local news on " + tag;
    const date = i === 4 ? prior : today;
    return {
      id, title, version: 1, date, topic: i === 5 ? "Energy" : "Economy", tags: [tag],
      summary: title, country: "IT", timeline: [], claims: [],
      sources: [{ id, title, date, outlet: "City Times", origin: "City desk", lang: "en",
        url: "https://example.org/" + id, text: title, social: false }],
    };
  });
  const edition = {
    live: true, managed: false, route: null, defaultCountries: [],
    budget: { limit: 0, spent: 0, automatic: 0, prepared: 0 },
    sources: { outlets: ["City Times"], muted: [] }, events, social: [], schedule: null,
  };
  await page.route("**/auth/session", r => r.fulfill({ json: { enabled: false, user: null } }));
  await page.route("**/api/v1/**", r => {
    const path = new URL(r.request().url()).pathname;
    if (path.endsWith("/ask")) errors.push("Explore made an AI request");
    return r.fulfill({ json: path.endsWith("/edition") ? edition : edition.budget });
  });
  try {
    await page.goto(home);
    await page.locator(".card").first().waitFor();
    await page.locator(".scope-picker select").selectOption("explore");
    const nodes = page.locator(".map-node"), stories = page.locator(".map-story");
    await nodes.first().waitFor();
    assert.equal(await nodes.count(), 4);
    const more = page.getByRole("button", { name: /More topics/ });
    await more.click();
    assert.equal(await nodes.count(), 1);
    await more.click();
    await nodes.filter({ hasText: "Energy" }).click();
    assert.equal(await page.locator("#map-topic").inputValue(), "Energy");
    assert.equal(await stories.count(), 1);
    await page.getByRole("button", { name: "Follow topic", exact: true }).click();
    await page.locator(".map-side [role=status]").filter({ hasText: "Energy" }).waitFor();
    await stories.first().click();
    await page.locator("#story-title:focus").waitFor();
    await page.locator(".reading-bar .back").click();
    await page.locator(".map-story:focus").waitFor();
    assert.match(await page.locator("#map-results-title").innerText(), /Economy \+ Energy/);
    await page.locator(".map-header select").selectOption(today);
    assert.equal(await stories.count(), 1);
    await page.getByRole("button", { name: "Back to Economy" }).click();
    assert.equal(await stories.count(), 4);
    await nodes.filter({ hasText: "Energy" }).click();
    await page.locator(".map-caption button").click();
    assert.equal(await stories.count(), 2);
    await page.locator(".map-header select").selectOption(prior);
    assert.equal(await stories.count(), 1);
    assert.match(await stories.innerText(), /Water/);
    assert.deepEqual(errors, []);
  } finally {
    await page.close();
  }
}
