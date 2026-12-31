import { strict as assert } from "node:assert";

// Simulate a live edition. Only public, invented reports enter this fixture.
export async function checkEventReader(browser, home) {
  const page = await browser.newPage({ viewport: { width: 360, height: 800 }, locale: "en" });
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  const date = new Date().toISOString().slice(0, 10);
  function stage(id, step, hour, title) {
    return {
      id, title, version: 1, date, topic: "Transport", country: "IT",
      summary: "A local report about the bridge.", timeline: [], claims: [],
      episode: { key: "bridge", step, rank: step === "closure" ? 2 : 1 },
      sources: [{
        id: id + "-report", title, date, published_at: date + "T" + hour + ":00:00Z",
        outlet: id, origin: "City desk", lang: "en", url: "https://example.org/" + id,
        text: title, social: false,
      }],
      insight: { impact: "safety", check: {
        revision: 2, status: "unknown", fact: title, checked_at: date, proofs: [],
      } },
    };
  }
  const closure = stage("one", "closure", "08", "Floods close the river bridge");
  const detour = stage("two", "detour", "11", "Buses divert via the east bank");
  const brief = "Buses now use the east bank until the river bridge reopens.";
  detour.insight.brief = { summary: brief, sources: ["two-report"], impact: "safety" };
  const events = [stage("wire", "closure", "13", closure.title), detour, closure];
  const edition = {
    live: true, managed: false, route: null, defaultCountries: [],
    budget: { limit: 0, spent: 0, automatic: 0, prepared: 0 },
    sources: { outlets: ["one", "two", "wire", "print", "three"], muted: [] },
    events, social: [], schedule: null,
  };
  await page.route("**/auth/session", r => r.fulfill({ json: { enabled: false, user: null } }));
  await page.route("**/api/v1/**", r => {
    const path = new URL(r.request().url()).pathname;
    if (path.endsWith("/ask") || path.endsWith("/research")) errors.push("Started research while reading");
    return r.fulfill({ json: path.endsWith("/edition") ? edition : edition.budget });
  });
  const read = () => page.evaluate(() => Object.keys(
    JSON.parse(localStorage.getItem("riscontro.profile.1") ?? "{}").read ?? {},
  ).sort());
  try {
    await page.goto(home);
    const card = page.locator(".card[data-episode='bridge']");
    await card.waitFor();
    assert.equal(await page.locator(".card").count(), 1);
    assert.equal(await card.getAttribute("data-story"), "two");
    assert.ok((await card.innerText()).includes(brief));
    const badge = page.locator(".reader-list .verification summary");
    assert.match(await badge.innerText(), /Unrated/);
    await badge.click();
    assert.deepEqual(await read(), []);
    await badge.click();
    // The earlier development is part of the preview, even after a long brief.
    await page.addStyleTag({ content: ".desk-brief { min-height: 150vh; }" });
    await card.click();
    const sheet = page.locator("article .desk-brief");
    await sheet.waitFor();
    assert.deepEqual(await read(), []);
    assert.equal(await page.locator("article .dek").count(), 0);
    const previous = page.locator("article .previous-development");
    assert.equal(await previous.getByRole("button").innerText(), closure.title);
    assert.equal(await previous.locator("a").getAttribute("href"), closure.sources[0].url);
    assert.equal(Date.parse(await previous.locator("time").getAttribute("datetime")),
      Date.parse(closure.sources[0].published_at));
    await sheet.evaluate(el => new Promise(resolve => {
      el.scrollIntoView({ block: "end" });
      requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
    }));
    assert.deepEqual(await read(), []);
    await previous.evaluate(el => el.scrollIntoView({ block: "end" }));
    await page.locator(".read-state .read-check").waitFor();
    assert.deepEqual(await read(), ["one", "two", "wire"]);
    const graph = page.locator(".event-graph");
    assert.equal(await page.locator(".event-coverage").isVisible(), false);
    await graph.locator(":scope > summary").click();
    await graph.getByRole("button",{name:/All coverage/}).click();
    assert.equal(await graph.locator(".event-report").count(), 3);
    assert.equal(await graph.locator("li").count(), 2);
    assert.match(await graph.locator("li").first().innerText(), /Floods close/);
    assert.match(await graph.locator("li").last().innerText(), /Latest/);
    await previous.getByRole("button").click();
    await page.locator("#story-title:focus").waitFor();
    assert.equal(await page.locator("#story-title").innerText(),closure.title);
    assert.equal(await previous.count(),0);
    // A reprint must keep the event read. A new outcome must reopen it.
    events.unshift(stage("print", "closure", "15", closure.title));
    await page.goto(home);
    await page.locator(".card[data-finished=true]").waitFor();
    events.unshift(stage("three", "reopening", "16", "Bridge reopens to traffic"));
    await page.reload();
    await page.locator(".card[data-story='three'][data-finished=false]").waitFor();
    assert.equal(await page.locator(".card").count(), 1);
    // A cached summary of the original incident cannot conceal the new outcome
    // when the reader switches from Today to chronological order.
    for (const event of events.filter(s => s.episode.step === "closure")) {
      event.insight.brief = { summary: "The bridge is closed.", sources: [event.sources[0].id], impact: "safety" };
    }
    await page.evaluate(() => {
      const key = "riscontro.profile.1";
      const profile = JSON.parse(localStorage.getItem(key));
      localStorage.setItem(key, JSON.stringify({ ...profile, chronological: true }));
    });
    await page.reload();
    await page.locator(".card[data-story='three'][data-finished=false]").waitFor();
    assert.match(await card.innerText(), /Bridge reopens to traffic/);
    assert.doesNotMatch(await card.innerText(), /The bridge is closed/);
    await card.click();
    await graph.locator(":scope > summary").click();
    await page.locator(".read-state .read-check").waitFor();
    assert.match(await graph.locator("li").last().innerText(), /New since your last visit/);
    assert.deepEqual(await read(), ["one", "print", "three", "two", "wire"]);
    await page.goto(home);
    await page.locator(".card[data-story='three'][data-finished=true]").waitFor();
    assert.match(await card.innerText(), /Bridge reopens to traffic/);
    assert.doesNotMatch(await card.innerText(), /The bridge is closed/);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
    await page.setViewportSize({width:1280, height:900});
    // A shared summary can cite a report outside the active search or Saved.
    events[0].insight.brief = { summary: "Traffic has resumed.", sources: ["one-report"], impact: "safety" };
    await page.evaluate(id => {
      const key = "riscontro.profile.1";
      localStorage.setItem(key, JSON.stringify({ ...JSON.parse(localStorage.getItem(key)), saved:[id] }));
    }, events[0].id);
    await page.reload();
    const citation = page.locator("article .desk-brief a[href='https://example.org/one']");
    await page.locator("#story-search input").fill("reopens");
    await page.locator(".card[data-story='three']").waitFor();
    await citation.waitFor();
    await page.locator(".scope-picker select").selectOption("saved");
    await page.locator(".card[data-story='three']").waitFor();
    await citation.waitFor();
    await page.getByRole("button", {name:"Open story", exact:true}).click();
    await page.locator("#story-title:focus").waitFor();
    assert.equal(await page.locator("#story-title").innerText(), events[0].title);
    assert.deepEqual(errors, []);
    // A quieter Today still exposes source checks and keeps the full text one tap away.
    const short = stage("walk", "opening", "07", "A riverside footpath opens");
    short.episode.key = "footpath";
    short.summary = "The path covers three miles.";
    short.insight.check.status = "correction";
    events.push(short);
    await page.setViewportSize({width:320,height:760});
    await page.goto(home);
    const secondary = page.locator(".card[data-story='walk']");
    await secondary.waitFor();
    assert.equal(await secondary.locator(".card-excerpt").count(),0);
    const evidence = page.locator("li").filter({has:secondary}).locator(".verification summary");
    assert.match(await evidence.innerText(),/Check the correction/);
    await evidence.locator("small").click();
    await page.locator(".reader-list .verification[open]").waitFor();
    assert.ok(!(await read()).includes("walk"));
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await secondary.click();
    assert.equal(await page.locator("article .dek").innerText(),short.summary);
    assert.deepEqual(errors, []);
    console.log("passed event timeline, summary, reprint, secondary cards and source checks at 360 and 320");
  } finally {
    await page.close();
  }
}
