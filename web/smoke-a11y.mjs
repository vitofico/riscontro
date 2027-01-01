// Keyboard, recovery and consent checks on synthetic reports and credentials.
import { chromium, webkit } from "playwright";
import { preview } from "vite";
import { checkExplore } from "./check-explore.mjs";
import assert from "node:assert/strict";

const server = await preview({
  root: import.meta.dirname,
  preview: { host: "127.0.0.1", port: 0 },
});
let browser;
try {
  browser = process.env.RISCONTRO_WEBKIT === '1' ? await webkit.launch() : await chromium.launch({
    channel: process.env.CHROME_CHANNEL || "chrome",
  });
  // Chromium runs this journey in smoke-live. WebKit handles pointer
  // focus differently when the menu or reliability sheet is dismissed.
  if (process.env.RISCONTRO_WEBKIT === "1") {
    await checkExplore(browser, server.resolvedUrls.local[0]);
    console.log("passed WebKit edition and Explore navigation");
  }
  for (const [width, lang, notice] of [
    [320, "it", "frasi monitorate"],
    [390, "es", "frases seguidas"],
    [1280, "en", "watched phrases"],
    [320, "fr", "expressions"],
    [320, "de", "Suchbegriffe"],
    [640, "en", "watched phrases"],
  ]) {
    const page = await browser.newPage({
      viewport: { width, height: width===640?300:800 },
      serviceWorkers: "block",
      reducedMotion: width===640||lang==="fr"?"no-preference":"reduce",
    });
    page.setDefaultTimeout(4500);
    const errors = [];
    page.on("pageerror", (err) => errors.push(err.message));
    const session = {
      enabled: true,
      local: true,
      oidc: true,
      signup: true,
      user: null,
    };
    const events = [0, 1].map((n) => ({
      id: String(n),
      date: "2026-12-0" + (n + 1),
      title: "City trains " + n,
      topic: "Transport",
      summary: "A new rail service",
      country: "IT",
      version: 1,
      timeline: [String(1 - n)],
      claims: [
        {
          kind: "emphasis",
          text: "A new service",
          sources: ["a" + n, "b" + n],
        },
      ],
      sources: ["a", "b"].map((id, i) => ({
        id: id + n,
        outlet: "Gazette",
        origin: "Gazette",
        title: "Report " + i,
        text: "New service",
        lang: "en",
        social: false,
        date: "2026-12-01",
        url: "https://example.org/" + id,
      })),
    }));
    const edition = {
      live: false,
      route: "mock",
      managed: false,
      events,
      social: [],
      budget: {
        limit: 0,
        spent: 0,
        prepared: 0,
        automatic: 0,
        reset: "2027-01-01T00:00:00Z",
      },
    };
    let snapshot = {
      revision: 0,
      profile: {
        language: lang,
        following: ["0"],
        rules: { 0: { confirm: true } },
        initialized: true,
      },
    };
    const writes = [];
    await page.route(/\/(auth|api)\//, async (route) => {
      const req = route.request(),
        path = new URL(req.url()).pathname;
      const json = (data) => route.fulfill({ json: data });
      if (req.method() !== "GET") writes.push(path);
      if (path === "/auth/session") return json(session);
      if (path === "/auth/login") {
        session.user = {
          id: "owner",
          session: "one",
          name: "Guest",
          owner: true,
          hasPassword: true,
        };
        return json(session);
      }
      if (path === "/auth/sessions") return json({ sessions: [] });
      if (path === "/api/v1/me/profile") {
        if (req.method() === "PUT")
          snapshot = {
            revision: snapshot.revision + 1,
            profile: req.postDataJSON().profile,
          };
        return json(snapshot);
      }
      if (path === "/api/v1/edition") return json(edition);
      return route.fulfill({ status: 404, json: { error: "invalid" } });
    });
    await page.addInitScript(() =>
      localStorage.setItem(
        "riscontro.profile.1",
        JSON.stringify({ watch: ["trains"] }),
      ),
    );
    await page.goto(server.resolvedUrls.local[0]);
    const q = (s) => page.locator(s);
    const focused = async (selector) =>
      page.waitForFunction((s) => document.activeElement.matches(s), selector);
    await q(".signin select").selectOption(lang);
    await q(".signin [name=username]").fill("owner");
    await q(".signin .switch").click();
    await focused(".sheet h2");
    assert.equal(await q("[name=username]").inputValue(), "owner");
    await q("[name=password]").fill("fixture only here");
    await q("[name=confirm]").fill("wrong");
    await q(".signin .primary").click();
    await focused("[name=confirm][aria-invalid=true]");
    await q(".signin .switch").click();
    await focused(".sheet h2");
    assert.equal(await q("[name=password]").inputValue(), "");
    assert.equal(writes.length, 0);
    await q("[name=password]").fill("fixture only here");
    await q(".signin .primary").click();
    await q(".card").first().waitFor();
    await page.keyboard.press(process.env.RISCONTRO_WEBKIT && process.platform==="darwin" ? "Alt+Tab" : "Tab");
    await focused(".skip-reader");
    await page.keyboard.press("Enter");
    await focused("#collection-title");
    if(width===640)await page.addStyleTag({content:"html {font-size:150%!important}"});
    const nav=q(".regions");
    if(await nav.isVisible()){
      const buttons=nav.locator(":scope > button:enabled:visible");
      const total=await buttons.count();
      assert.ok(total>2);
      await buttons.first().focus();
      for(let i=1;i<=total;i++){
        await page.keyboard.press("ArrowRight");
        assert.ok(await buttons.nth(i%total).evaluate(b=>b===document.activeElement));
      }
      await nav.evaluate(n=>{
        n.dir="rtl";
        n.querySelectorAll("button")[1].style.visibility="hidden";
      });
      await page.keyboard.press("ArrowLeft");
      assert.ok(await nav.evaluate(n=>document.activeElement===n.querySelectorAll("button")[2]));
      await nav.evaluate(n=>{
        n.removeAttribute("dir");
        n.querySelectorAll("button")[1].style.visibility="";
        n.setAttribute("aria-orientation","vertical");
      });
      await page.keyboard.press("ArrowUp");
      assert.ok(await buttons.nth(1).evaluate(b=>b===document.activeElement));
      await nav.evaluate(n=>n.removeAttribute("aria-orientation"));
      await q("#collection-title").focus();
    }
    await q(".account-open").press("Enter");
    const sheet = q(".account-sheet");
    await sheet.locator("summary").last().click();
    assert.ok((await sheet.innerText()).includes(notice));
    await page.keyboard.press("Escape");
    await focused(".account-open");
    assert.deepEqual(snapshot.profile.watch ?? [], []);
    await q(".account-open").click();
    await focused(".account-sheet h2");
    const importControl = sheet.locator("details").last().locator("button");
    if (!(await importControl.isVisible()))
      await sheet.locator("summary").last().click();
    await Promise.all([
      page.waitForResponse(
        (r) =>
          r.url().endsWith("/me/profile") && r.request().method() === "PUT",
      ),
      importControl.click(),
    ]);
    await focused(".account-sheet h2");
    assert.deepEqual(snapshot.profile.watch, ["trains"]);
    assert.equal(snapshot.profile.rules["0"].confirm, true);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Alt+Slash");
    await focused(".find input");
    await page.evaluate(()=>{
      const node=document.querySelector('[role=status][aria-atomic=true]');
      window.changedResults=[];
      new MutationObserver(()=>window.changedResults.push(node.textContent)).observe(node,{subtree:true,characterData:true,childList:true});
    });
    await q(".find input").fill("noresult");
    await page.waitForFunction(() =>
      document.querySelector("[role=status]").textContent.endsWith(" 0"),
    );
    assert.equal(await page.evaluate(()=>window.changedResults.filter(x=>x.includes("noresult")).length),1);
    await q(".find input").fill("City");
    await q(".card").first().press("Enter");
    await focused("#story-title");
    assert.ok((await page.title()).includes("City trains 0"));
    await q("article .sources-drawer > summary").press("Enter");
    const ref = page.getByRole("button", { name: /^2.*Gazette.*Report 1/ });
    const box = await ref.boundingBox();
    assert.ok(box.width >= 24 && box.height >= 24);
    await ref.press("Enter");
    await focused("#evidence");
    await q(".tabs button").nth(1).press("Enter");
    assert.equal(await q("#evidence").count(), 1);
    await q(".citation-return").press("Enter");
    await focused("#claim-ref-0-1");
    await q(".ask-question > summary").press("Enter");
    await q(".question-shortcuts button").first().press("Enter");
    await focused("#story-question");
    await q(".ask .primary").press("Enter");
    await focused("[name=token]");
    await page.keyboard.press("Escape");
    await q(".tabs button").last().press("Enter");
    await q(".event:enabled").press("Enter");
    await page.goBack();
    await q(".event[aria-current=step]").waitFor();
    assert.ok(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await page.goBack();
    await focused(".card");
    assert.equal(await q(".find input").inputValue(), "City");
    await q(".find input").press("Escape");
    await focused(".find input");
    assert.equal(await q(".find input").inputValue(),"");
    assert.deepEqual(errors, []);
    console.log("passed accessibility", width, lang);
    await page.close();
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
