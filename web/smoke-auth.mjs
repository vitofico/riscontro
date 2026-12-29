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
    let generated=0;
    const receipt="00000000-0000-4000-8000-000000000001";
    const day=new Date().toISOString().slice(0,10);
    const story={id:"park",version:1,date:day,title:"Parco",country:"IT",topic:"Natura",
      timeline:[],summary:"Il parco riapre.",claims:[],sources:[{id:"s1",outlet:"Rai",origin:"Rai",
        lang:"it",date:day,title:"Parco",text:"Il parco riapre.",url:"https://example.org/park"}]};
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
      if (path === "/api/v1/events/park/saved"){
        assert.equal(request.method(),"GET");
        return json({version:1,receipt,budget:edition.budget,claims:Array.from({length:15},(_,i)=>({
          text:"Tappa "+i+". "+"Il parco riapre al pubblico. ".repeat(6),kind:"overview",sources:["s1"]}))});
      }
      if(path==="/api/v1/ask"){
        assert.equal(request.postDataJSON().history_days,7);
        assert.equal(request.postDataJSON().ids,undefined);
        return json({events:[{...story,id:"archived"}],claims:[{text:"Risposta dal parco",kind:"emphasis",sources:["s1"]}],budget:edition.budget});
      }
      if(path.endsWith("/ask"))generated++;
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
    options.user={...user,owner:false};
    edition.route="fixture";
    edition.managed=true;
    edition.budget.limit=10;
    edition.events=[story];
    snapshot={revision:3,profile:{language:lang,initialized:true,places:{
      park:{at:Date.now(),version:1,paragraph:7,receipt}
    }}};
    await page.reload();
    await page.locator(".card[data-story='park']").click();
    await page.locator("#answer-ref-text-7:focus").waitFor();
    assert.equal(generated,0);
    await fits();
    // One paragraph at a time announces its position and keeps the focus.
    await page.locator("article .sources-drawer > summary").click();
    const tools = page.locator(".studio-tools"), body = page.locator(".studio");
    await tools.locator("> summary").click();
    await tools.locator(".studio-row").nth(1).locator("button").nth(2).click();
    const position = body.locator("> small[role=status]");
    assert.match(await position.innerText(), /1\/15$/);
    const next = body.locator("> .studio-row button").last();
    for (let i = 2; i <= 15; i++) {
      await next.press("Enter");
      assert.match(await position.innerText(), new RegExp(i + "/15$"));
    }
    assert.ok(await next.isDisabled());
    await body.locator("> .studio-row button:focus").waitFor();
    // A refused copy says so and selects the text.
    const refused = { it: /bloccato la copia/, es: /bloqueado la copia/, en: /blocked copying/ }[lang];
    const copied = { it: "Copiato", es: "Copiado", en: "Copied" }[lang];
    const clipboard = (allowed) => page.evaluate((allowed) => Object.defineProperty(navigator, "clipboard", { configurable: true,
      value: { writeText: async () => { if (!allowed) throw new Error("denied"); } } }), allowed);
    const copyButton = tools.locator(".studio-row").nth(1).locator("button").last();
    await clipboard(false);
    await copyButton.click();
    await tools.locator("textarea:focus").waitFor();
    assert.match(await tools.locator("> [role=status]").innerText(), refused);
    assert.match(await page.evaluate(() => String(getSelection())), /^Tappa 14/);
    await fits();
    await clipboard(true);
    await copyButton.click();
    await tools.locator("textarea").waitFor({ state: "detached" });
    assert.equal(await tools.locator("> [role=status]").textContent(), copied);
    await page.locator(".back").click();
    await page.locator(".open-more").click();
    await page.locator(".edition-question summary").click();
    await page.locator(".edition-question select").selectOption("7");
    await page.locator(".edition-entry input").fill("Parco?");
    await page.locator(".edition-question .primary").click();
    await page.locator(".edition-answer").getByText("Risposta dal parco",{exact:false}).first().waitFor();
    await fits();
    assert.deepEqual(stale, []);
    assert.deepEqual(errors, []);
    console.log("passed account flow", width, lang);
    await page.close();
  }
  // Another device changes the language while an AI request runs. The late
  // result belongs to the old edition and must not replace the new one.
  {
    const page = await browser.newPage({ viewport: { width: 1280, height: 890 }, serviceWorkers: "block" });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (err) => errors.push(err.message));
    const user = { id: "reader", name: "Reader", username: "reader", linked: false, hasPassword: true, owner: false, session: "current" };
    const now = new Date();
    const day = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
    const budget = { limit: 10, spent: 0, prepared: 0, automatic: 60, reset: "2027-01-01T00:00:00Z" };
    const titles = { it: "Il parco riapre", de: "Der Park öffnet wieder" };
    const edition = (lang, claims = []) => ({ live: true, managed: true, route: "fixture", social: [], schedule: null, budget,
      sources: { outlets: ["Uno", "Due", "Tre"], muted: [] },
      events: [{ id: "park", version: 1, date: day, title: titles[lang], country: "IT", topic: "Natura", timeline: [], summary: "", claims,
        display_lang: lang, sources: ["Uno", "Due"].map((outlet) => ({ id: outlet, outlet, origin: outlet, lang: "it", date: day,
          title: "Il parco riapre al pubblico", text: "Il parco riapre.", url: "https://example.org/" + outlet })) }] });
    const claim = { kind: "agreement", text: "Il parco riapre oggi.", sources: ["Uno", "Due"] };
    let snapshot = { revision: 1, profile: { language: "it", initialized: true } };
    let release, held;
    const hold = () => { held = new Promise((resolve) => { release = resolve; }); };
    await page.route(/\/(auth|api)\//, async (route) => {
      const url = new URL(route.request().url());
      const path = url.pathname.split("/").pop();
      if (path === "session") return route.fulfill({ json: { enabled: true, local: true, oidc: false, signup: false, user } });
      if (path === "profile") {
        if (route.request().method() === "PUT") {
          const body = route.request().postDataJSON();
          if (body.revision !== snapshot.revision) return route.fulfill({ status: 409, json: { error: "conflict" } });
          snapshot = { revision: body.revision + 1, profile: body.profile };
        }
        return route.fulfill({ json: snapshot });
      }
      if (path === "edition") return route.fulfill({ json: edition(url.searchParams.get("lang")) });
      if (path === "prepare" || path === "syntheses" || path === "sources") {
        await held;
        return route.fulfill({ json: path === "prepare" ? edition("it", [claim]) : { claims: [claim], budget } });
      }
      return route.fulfill({ contentType: "application/json", body: "null" });
    });
    const changeElsewhere = async (language) => {
      snapshot = { revision: snapshot.revision + 1, profile: { ...snapshot.profile, language } };
      await page.evaluate(() => window.dispatchEvent(new Event("focus")));
      await page.locator(".card").getByText(titles[language]).waitFor({ state: "attached" });
    };
    const late = async (language, path) => {
      const answered = page.waitForResponse((response) => response.url().endsWith(path));
      release();
      await answered;
      await page.waitForTimeout(100);
      assert.equal(await page.locator("html").getAttribute("lang"), language);
      assert.equal(await page.locator(".card strong").textContent(), titles[language]);
      assert.equal(await page.getByText(claim.text).count(), 0);
    };
    const tools = page.locator(".open-more");
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".card").waitFor();
    hold();
    await tools.click();
    await page.locator(".prep-tools > .prep").click();
    await changeElsewhere("de");
    await late("de", "/prepare");
    assert.equal(await page.locator(".notice").count(), 0);
    await page.locator(".prep-tools > .prep:enabled").waitFor();
    await tools.click();

    await changeElsewhere("it");
    await page.locator(".card").click();
    await page.locator("article .sources-drawer > summary").click();
    hold();
    await page.locator("#story-panel .primary").click();
    await changeElsewhere("de");
    await late("de", "/syntheses");
    await page.locator("#story-panel .primary:enabled").waitFor({ state: "attached" });
    await page.locator(".back").click();

    // Muting an outlet then reloads the list in the new language.
    await changeElsewhere("it");
    hold();
    await tools.click();
    await page.locator(".source-settings").click();
    await page.locator(".outlets input[type=checkbox]").last().uncheck();
    await page.locator(".outlets .primary").click();
    await changeElsewhere("de");
    await late("de", "/me/sources");
    await page.locator(".outlets").waitFor({ state: "detached" });
    await page.locator(".card").getByText(titles.de).waitFor();
    assert.deepEqual(errors, []);
    console.log("passed language change during requests");
    await page.close();
  }
  // A dropped connection keeps the page. Account forms keep what was typed.
  {
    const page = await browser.newPage({ viewport: { width: 320, height: 640 }, serviceWorkers: "block", locale: "en-US" });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (err) => errors.push(err.message));
    const user = { id: "reader", name: "Reader", username: "reader", linked: false, hasPassword: true, owner: false, session: "current" };
    const day = new Date().toISOString().slice(0, 10);
    const edition = { live: true, managed: false, route: null, social: [], schedule: null,
      budget: { limit: 0, spent: 0, prepared: 0, automatic: 0, reset: "2027-01-01T00:00:00Z" },
      events: [{ id: "park", version: 1, date: day, title: "The park opens", country: "IT", topic: "Nature", timeline: [], summary: "", claims: [],
        display_lang: "en", sources: [{ id: "s1", outlet: "Desk", origin: "Desk", lang: "en", date: day, title: "The park opens",
          text: "The park opens.", url: "https://example.org/park" }] }] };
    let signedIn = null, down = true, checks = 0, saving = true, revision = 0, profile = null;
    let login = { status: 401, json: { error: "credentials" } }, change = login, logouts = 0;
    await page.route(/\/(auth|api)\//, async (route) => {
      const request = route.request(), path = new URL(request.url()).pathname;
      if (path === "/auth/session") {
        checks++;
        if (down === "server") return route.fulfill({ status: 503, body: "<html>" });
        return down ? route.abort() : route.fulfill({ json: { enabled: true, local: true, oidc: true, signup: true, user: signedIn } });
      }
      if (path === "/auth/login" || path === "/auth/register") return route.fulfill(login);
      if (path === "/auth/password" || path === "/auth/link") return route.fulfill(change);
      if (path === "/auth/revoke") return route.fulfill({ status: 503, json: { error: "database" } });
      if (path === "/auth/logout") { logouts++; signedIn = null; return route.fulfill({ json: {} }); }
      if (path === "/auth/sessions") return route.fulfill({ json: { sessions: Array.from({ length: 6 }, (_, i) => ({
        id: i ? "other" + i : "current", method: "local", created: "2026-12-01T10:00:27Z", expires: "2027-01-01T00:00:27Z" })) } });
      if (path === "/api/v1/me/profile") {
        if (request.method() === "PUT") {
          if (!saving) return route.fulfill({ status: 503, json: { error: "database" } });
          profile = request.postDataJSON().profile;
          revision++;
        }
        return route.fulfill({ json: { revision, profile } });
      }
      return route.fulfill({ json: path === "/api/v1/edition" ? edition : null });
    });
    const wake = (name) => page.evaluate((name) => window.dispatchEvent(new Event(name)), name);
    const focus = () => page.evaluate(() => document.activeElement.getAttribute("name"));
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".signin [role=alert]").waitFor();
    down = false;
    await wake("online");
    const password = page.locator(".signin [name=password]");
    await password.waitFor();

    // A refused sign-in returns to the field to correct.
    await page.locator("[name=username]").fill("reader");
    await password.fill("wrong password");
    await page.locator(".signin .primary").click();
    await page.locator("#login-error").waitFor();
    assert.equal(await focus(), "password");
    assert.equal(await password.getAttribute("aria-invalid"), "true");
    assert.equal(await password.getAttribute("aria-describedby"), "login-error");
    assert.equal(await page.evaluate(() => String(getSelection())), "wrong password".replace(/./g, "•"));
    await page.locator(".signin .switch").click();
    login = { status: 409, json: { error: "taken" } };
    await page.locator("[name=password]").fill("a long password");
    await page.locator("[name=confirm]").fill("a long password");
    await page.locator(".signin .primary").click();
    await page.locator("#login-error").waitFor();
    assert.equal(await focus(), "username");
    await page.locator(".signin .switch").click();
    signedIn = user;
    login = { json: { enabled: true, local: true, oidc: true, signup: true, user } };
    await password.fill("a long password");
    await page.locator(".signin .primary").click();
    await page.locator(".card").click();
    const title = page.locator("#story-title");
    await title.waitFor();

    // An unreachable server says nothing about the session.
    for (const state of ["server", true]) {
      down = state;
      const before = checks;
      await wake("focus");
      while (checks === before) await page.waitForTimeout(20);
      await page.waitForTimeout(100);
      assert.ok(await title.isVisible());
    }
    down = false;

    const sheet = page.locator(".account-sheet");
    const inView = (locator) => locator.evaluate((e) => {
      const box = e.getBoundingClientRect(), frame = e.closest("dialog").getBoundingClientRect();
      return box.top >= frame.top && box.bottom <= frame.bottom && frame.bottom <= innerHeight;
    });
    await page.locator(".back").click();
    await page.locator(".account-open").click();
    // Only the six fixture sessions have a known timestamp. The sync clock
    // elsewhere on the sheet can legitimately show minute 27.
    const devices = sheet.locator(".device");
    await devices.nth(5).waitFor();
    assert.equal(await devices.count(), 6);
    for (const text of await devices.allInnerTexts()) assert.doesNotMatch(text, /:27/);
    await sheet.locator(".device button").first().click();
    assert.match(await sheet.locator("#account-error").innerText(), /request failed/);
    const submit = async (form, values) => {
      for (const [name, value] of Object.entries(values)) await form.locator(`[name=${name}]`).fill(value);
      await form.locator(".primary").click();
      await form.locator("[role=alert], [role=status]").waitFor();
    };
    const details = sheet.locator("details");
    for (const [i, name] of [[0, "password"], [1, "current"]]) {
      await details.nth(i).locator("summary").click();
      const form = details.nth(i).locator("form");
      const values = i ? { current: "wrong", password: "a new password", confirm: "a new password" } : { password: "wrong" };
      change = { status: 503, json: { error: "database" } };
      await submit(form, values);
      for (const key of Object.keys(values)) assert.equal(await form.locator(`[name=${key}]`).inputValue(), values[key]);
      change = { status: 401, json: { error: "credentials" } };
      await submit(form, values);
      await page.waitForFunction((name) => document.activeElement.getAttribute("name") === name, name);
      for (const key of Object.keys(values)) assert.equal(await form.locator(`[name=${key}]`).inputValue(), key === name ? "" : values[key]);
      assert.equal(await form.locator(`[name=${name}]`).getAttribute("aria-invalid"), "true");
      assert.ok(await inView(form.locator("#account-error")));
      assert.match(await form.locator("#account-error").innerText(), /current password is not correct/);
      assert.ok(await inView(form.locator(`[name=${name}]`)));
      assert.equal(await sheet.locator("#account-error").count(), 1);
    }
    const form = details.nth(1).locator("form");
    change = { json: {} };
    await submit(form, { current: "right" });
    await sheet.locator(".exit:enabled").waitFor();
    assert.ok(await inView(form.locator(".notice")));
    assert.deepEqual(await form.locator("input").evaluateAll((all) => all.map((e) => e.value)), ["", "", ""]);

    // Signing out asks only while a change has not reached the account.
    await sheet.locator("button").first().click();
    saving = false;
    await page.locator(".card").click();
    await page.locator("article .actions button").first().click();
    await page.locator("div.sync-warning").waitFor();
    await page.locator(".back").click();
    await page.locator(".account-open").click();
    const questions = [];
    page.on("dialog", (dialog) => { questions.push(dialog.message()); return dialog.dismiss(); });
    await sheet.locator(".exit:enabled").click();
    assert.match(questions[0], /not in your account yet/);
    assert.equal(logouts, 0);
    // Leaving the page asks too, until the change has reached the account.
    const asked = page.waitForEvent("dialog");
    await page.evaluate(() => { setTimeout(() => location.reload()); });
    assert.equal((await asked).type(), "beforeunload");
    saving = true;
    await sheet.locator(".sync-warning button").click();
    await sheet.locator(".sync-warning").waitFor({ state: "detached" });
    assert.deepEqual(profile.saved, ["park"]);
    await page.reload();
    await page.locator(".account-open").click();
    await sheet.locator(".exit:enabled").click();
    await password.waitFor();
    assert.equal(questions.length, 2);
    assert.equal(logouts, 1);
    assert.deepEqual(errors, []);
    console.log("passed dropped connections and account forms");
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
