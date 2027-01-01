import { chromium } from "playwright";
import { checkExplore } from "./check-explore.mjs";
import { checkQuietReader } from "./check-quiet-reader.mjs";
import { checkEventReader } from "./check-event-reader.mjs";
import { preview } from "vite";
import { readFile } from "node:fs/promises";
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
  await checkEventReader(browser, server.resolvedUrls.local[0]);
  await checkExplore(browser, server.resolvedUrls.local[0]);
  await checkQuietReader(browser, server.resolvedUrls.local[0]);
  for (const [width, lang] of [
    [1280, "it"],
    [390, "en"],
    [320, "es"],
  ]) {
    const page = await browser.newPage({ viewport: { width, height: 830 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(4000);
    const day = (offset) => {
      const d = new Date();
      d.setDate(d.getDate() + offset);
      return [d.getFullYear(), d.getMonth() + 1, d.getDate()]
        .map((n) => String(n).padStart(2, "0"))
        .join("-");
    };
    const events = ["IT", "WORLD", "ES", "WORLD", "EU", "IT", "ES"].map(
      (country, i) => ({
        id: String(i),
        country,
        date: day(i === 0 ? -1 : 0),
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
    for (const [index, sector] of [[5, "Commodities"], [6, "Personal finance"]]) {
      Object.assign(events[index], {topic_key: "Markets", topic: "Mercati",
        tag_keys: ["Markets", sector, "Economy"],
        tags: ["Mercati", index === 5 ? "Materie prime" : "Finanza personale", "Economia"]});
    }
    events[1].timeline = ["0"];
    events[1].display_lang = lang;
    events[0].directory = "camera";
    events[0].links = [{ id: "1", kind: "follow-up", reason: "budget" }];
    events[1].links = [{ id: "0", kind: "background", reason: "budget" }];
    const institution = {
      it: "Fonte istituzionale",
      es: "Fuente institucional",
      en: "Institutional source",
    }[lang];
    events[0].sources.push({
      ...events[0].sources[0],
      id: "ref0-b",
      outlet: "Congreso",
      origin: "Congreso",
      primary: true,
      lang: "es",
      title: "Límite al alquiler",
    });
    if (process.env.SEARCH_BENCH==="1") {
      page.setDefaultTimeout(30000);
      for (let i=events.length;i<5000;i++) {
        const marker=i===4999?" qzxtest":i===4998?" qzxother":"";
        events.push({...events[5],id:String(i),title:"Parlamento "+i+marker,
          sources:[{...events[5].sources[0],id:"ref"+i}]});
      }
    }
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
      sources: {
        outlets: ["Il Quotidiano", "Il Giornale", "@example.org"],
        muted: [],
      },
      defaultCountries: ["IT", "ES"],
      usage: {
        cacheHits: 3,
        feeds: [
          {
            outlet: "Il Quotidiano",
            lang: "it",
            today: 7,
            status: "ok",
            accepted: 7,
            capped: false,
            snapshotAt: new Date().toISOString(),
          },
        ],
      },
      budget,
      events,
      social: [{...events[0].sources[0],id:"p",social:true,outlet:"@nature.com",title:"Solar eclipse",
        url:"https://bsky.app/profile/nature.com/post/test",related:["absent","1"]},
        {...events[0].sources[0],id:"orphan",social:true,outlet:"@esa.int",title:"Solar energy news",
        keywords:"solar energy",lang:"en",url:"https://bsky.app/profile/esa.int/post/test",related:[]}],
      schedule: null,
    };
    const writes = [];
    let pendingReply;
    let unverified = false, longArticle = false;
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
    let publicLookups = 0;
    await page.route("**/api/v1/**", async (route) => {
      const path = new URL(route.request().url()).pathname.split("/").pop();
      const body = route.request().postDataJSON();
      if (path === "research" && body.event) {
        assert.deepEqual(body,{lang,event:"restricted"});
        if (++publicLookups === 1) return route.fulfill({contentType:"application/json",body:"null"});
        return route.fulfill({json:{...events[0],id:"research-public",summary_kind:"excerpt",insufficient:publicLookups===2}});
      }
      if (path === "research") {
        if (body.terms === "no match") return route.fulfill({contentType:"application/json",body:"null"});
        assert.deepEqual(body,{lang,language:"en",terms:"solar energy"});
        const sources = Array.from({length:9},(_,i)=>({...events[0].sources[0],id:"ref"+i,lang:"es"}));
        return route.fulfill({json:{...events[0],id:"research-test",sources,
          source_reading:[{id:"ref1",text:"A public excerpt",headline:false,translated:true}]}});
      }
      if (route.request().url().includes("/reading-preview/")) {
        assert.equal(path, writes.filter(w=>w.path==="ask").at(-1).body.progress);
        return route.fulfill({json:{retrying:true,article:{version:1,coverage:"single",
          claims:[{kind:"answer", text:"Prima lettura", sources:["web-1"]}],
          background:[{...events[0].sources[0],id:"web-1"}],budget}}});
      }
      if (body) writes.push({ path, body });
      if (path === "prepare-article") {
        assert.deepEqual(body.reading,{web:true,article:{style:"news",depth:"short"}});
        assert.equal(body.version,1);
        return route.fulfill({json:{version:1,budget:{...budget,prepared:1,spent:1},
          claims:[{kind:"answer", text:"Articolo preparato", sources:["ready1"]}]}});
      }
      if (path === "ask" && pendingReply) await pendingReply;
      if (path === "schedule") edition.schedule = body;
      if (path === "sources") {
        assert.equal(route.request().method(), "PUT");
        edition.sources.muted = body.muted;
        return route.fulfill({ json: edition.sources });
      }
      // Reading history can change the feed order. Cite the opened event.
      const askedId = new URL(route.request().url()).pathname.match(/\/events\/([^/]+)\/ask$/)?.[1];
      const reference = events.find(event => event.id === askedId)?.sources[0]?.id ?? "ref1";
      const reply =
        body?.question === "???"
          ? { events: [], budget, claims: [], status: "insufficient_query" }
          : body?.question === "zzyyxx"
            ? { events: [], budget, claims: [] }
            : {
                events,
                budget,
                claims: [
                  { kind: "answer", text: "Approvato", sources: [reference] },
                ],
              };
      if (body?.reading?.web) {
        reply.background = [{...events[0].sources[0], id:"web-1", outlet:"Wikipedia",
          title:"Storia degli affitti", url:"https://it.wikipedia.org/?curid=12"}];
        if (body.reading.article && !unverified) {
          reply.coverage = "multiple";
          reply.sections = [{kind:"impact", title:"Cosa cambia", claims:[
            {kind:"answer", text:"Il contesto", sources:["web-1"],
             passages:[{source:"web-1",text:reply.background[0].title,translation:"Rental history"}]}]}];
        }
        if (unverified && body.reading.article) {
          reply.claims = [];
          reply.reading_fallback = true;
          if (route.request().url().includes("research-test")) delete reply.background;
        } else reply.claims[0].sources.push("web-1");
      }
      if (longArticle && body?.reading?.article) {
        reply.claims = Array.from({length:15}, (_,i)=>({
          kind:"answer", text:"Paragrafo " + i + ". " + "Un resoconto della votazione in aula. ".repeat(6), sources:[reference]
        }));
      }
      await route.fulfill({
        json: path === "budget" ? budget : path === "ask" ? reply : edition,
      });
    });
    await page.addInitScript(() => {
      const voices = [
        { lang: "it-IT", localService: false, voiceURI: "remote" },
        { lang: "it-IT", localService: true, voiceURI: "local", name: "One" },
        { lang: "it-IT", localService: true, voiceURI: "second", name: "Two" },
      ];
      Object.defineProperty(window, "speechSynthesis", {
        value: Object.assign(new EventTarget(), {
          getVoices: () => voices,
          cancel: () => {},
          speak: (item) => {
            window.voiceUsed = item.voice.voiceURI;
            window.spoken = [...(window.spoken || []), item];
          },
        }),
      });
      Object.defineProperty(window, "SpeechSynthesisUtterance", {
        value: class { constructor(text) { this.text = text; } },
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
    const collection = async scope => {
      await page.locator(".scope-picker select").selectOption(scope);
    };
    const field = page.locator(".find input");
    const openSearch = async () => {
      if (!await field.isVisible()) await page.locator(".open-search").click();
    };
    if (process.env.SEARCH_BENCH==="1") {
      await openSearch();
      await field.fill("qzx");
      const second = page.locator(".card[data-story='4998']");
      await second.waitFor();
      await page.evaluate(()=>document.addEventListener("keydown",event=>{
        const start=performance.now();
        const restore=event.key==="Backspace";
        window.paint=new Promise(resolve=>{
          const observer=new MutationObserver(()=>{
            if (!!document.querySelector(".card[data-story='4998']")!==restore) return;
            observer.disconnect();
            requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(performance.now()-start)));
          });
          observer.observe(document.body,{subtree:true,childList:true});
        });
      },true));
      const samples=[];
      for(let i=0;i<40;i++){
        await field.press(i%2?"Backspace":"t");
        await second.waitFor({state:i%2?"visible":"detached"});
        await page.locator(".card[data-story='4999']").waitFor();
        samples.push(await page.evaluate(()=>window.paint));
      }
      assert.equal(errors.length,0);
      assert.ok(samples.every(Number.isFinite));
      samples.sort((a,b)=>a-b);
      console.log(JSON.stringify({stories:events.length,width,lang,p95_ms:samples[37],samples}));
      await page.close();
      continue;
    }
    const refineToggle = page.locator('[aria-controls="filter-panel"]');
    const more = page.locator(".open-more");
    assert.ok((await page.locator(".card").first().boundingBox()).y < 200);
    assert.ok(!await page.locator(".social-desk").isVisible());
    await refineToggle.press("Enter");
    await page.locator(".regions button").first().press("End");
    assert.ok(await page.locator(".regions button").last().evaluate(e => e === document.activeElement));
    await page.keyboard.press("Alt+Slash");
    await page.locator(".find input:focus").waitFor();
    await field.fill("impossibleword");
    await page.locator(".recovery button").click();
    await page.locator("#collection-title:focus").waitFor();
    assert.equal(await field.inputValue(), "");
    await field.fill("Parlamento");
    await field.press("Enter");
    await page.locator(".card:focus").waitFor();
    await field.press("Escape");
    assert.equal(await field.inputValue(), "");
    const refinements = page.locator(".edition-filters");
    await refineToggle.press("Enter");
    const pickers = refinements.locator("select");
    assert.equal(await pickers.count(), 3);
    await pickers.first().selectOption("Markets");
    assert.equal(await page.locator(".card").count(), 2);
    await pickers.nth(1).selectOption("Personal finance");
    assert.equal(await page.locator(".card").getAttribute("data-story"), "6");
    assert.equal(await pickers.first().inputValue(), "Markets");
    await fits();
    await pickers.nth(1).selectOption("Markets");
    assert.equal(await page.locator(".card").count(), 2);
    await pickers.first().selectOption("");
    assert.equal(await pickers.count(), 3);
    await refinements.locator("select").nth(2).selectOption("newest");
    assert.equal(await page.locator(".card").last().getAttribute("data-story"), "0");
    await refinements.locator("select").nth(0).selectOption("Politica");
    await refinements.locator("select").nth(1).selectOption("es");
    assert.equal(await page.locator(".card").count(), 1);
    assert.equal(await page.locator(".card").getAttribute("data-story"), "0");
    assert.equal(await page.locator(".card-status").count(),0);
    await page.locator(".card .signal").waitFor();
    await fits();
    await refinements.locator("[aria-pressed]").nth(1).click();
    assert.equal(await page.locator(".card").count(), 0);
    await refineToggle.click();
    assert.match(await refinements.locator("small").last().innerText(), /4/);
    await fits();
    await refinements.locator("button").last().click();
    assert.equal(await page.locator(".card").count(), 7);
    await openSearch();
    await page.locator(".find input").fill("Parlamento 0");
    await fits();
    await page.locator(".find label + button").click();
    assert.equal(await page.locator(".find input").inputValue(), "");
    assert.equal(await page.locator(".find input:focus").count(), 1);
    await more.click();
    await page.locator(".social-desk > summary").click();
    const search=page.locator(".social-desk > input");
    await search.fill("missing");
    assert.equal(await page.locator(".social-list section").count(),0);
    await search.fill("nature solar");
    assert.equal(await page.locator(".social-list section").count(),1);
    assert.match(await page.locator(".social-list section > button").first().innerText(),/Parlamento 1/);
    await page.locator(".social-list section > button").last().click();
    await page.locator(".social-list section > input").fill("Parlamento 0");
    assert.equal(await page.locator(".social-list section > button").count(),3);
    await fits();
    await search.fill("esa energy");
    const panel=page.locator(".social-desk .discovery");
    await panel.locator("> summary").click();
    assert.equal(await panel.locator("input").inputValue(),"solar energy");
    await panel.locator("form button").click();
    await panel.locator(".source-reading p").waitFor();
    assert.equal(writes.length,0);
    assert.equal(await panel.locator(".context-links .compact-report").count(),9);
    assert.equal(await panel.locator(".sources-drawer[open]").count(),0);
    assert.ok(await panel.locator(".research-switch input").isChecked());
    assert.equal(await panel.locator(".studio-angle").count(),0);
    unverified = true;
    await panel.locator(".read-article").click();
    await panel.locator(".submitted-question").waitFor();
    unverified = false;
    assert.equal(await panel.locator(".source-reading p").innerText(), "A public excerpt");
    assert.equal(await panel.locator(".result-list").count(),0);
    assert.equal(writes.length,1);
    assert.deepEqual(writes.pop().body.reading.article,{style:"news",depth:"short"});
    await fits();
    await panel.locator("a:visible").first().waitFor();
    await fits();
    await search.fill("nature solar");
    await page.locator(".social-desk > summary").click();
    await fits();
    await refineToggle.click();
    await page.locator(".origin-filter button").last().click();
    assert.equal(
      await page.locator(".card").count(),
      0,
      "Institutional sources are not independent newsrooms",
    );
    await page.locator(".origin-filter button").first().click();
    assert.equal(await page.locator(".card").count(), 7);
    await page.locator(".daily-coverage summary").click();
    assert.match(
      await page.locator(".daily-coverage ul").innerText(),
      /Il Quotidiano/,
    );
    await page.locator(".origin-filter button").last().click();
    assert.equal(
      await page.locator(".card").count(),
      0,
      "Institutional sources are not independent newsrooms",
    );
    await page.locator(".origin-filter button").first().click();
    assert.equal(await page.locator(".card").count(), 7);
    await page.locator(".daily-coverage summary").click();
    assert.equal(writes.length, 0);
    await collection("briefing");
    assert.ok((await page.locator(".front-grid button").count()) <= 5);
    await page.locator(".front-grid button").first().waitFor();
    assert.equal(await page.locator(".front-grid [data-story='0']").count(), 0);
    const listen = page.locator(".listen");
    const toggle = listen.locator(":scope > button").first();
    await listen.locator(":scope > select").selectOption("1.5");
    await listen.locator(":scope > details > summary").click();
    const voices = listen.locator(".voice-choice select");
    assert.equal(await voices.locator("option").count(), 2);
    await voices.selectOption("second");
    await toggle.click();
    assert.equal(await page.evaluate(() => window.voiceUsed), "second");
    const seek = listen.locator(".passage-controls button");
    const chunks = listen.locator("li details[open] .voice-passage");
    assert.ok(await seek.nth(1).isDisabled());
    await toggle.click();
    assert.ok(await listen.locator(":scope > select").isEnabled());
    await seek.last().click();
    assert.equal(await chunks.nth(1).getAttribute("aria-current"), "step");
    assert.equal(await page.evaluate(() => window.spoken.length), 1);
    await toggle.click();
    assert.equal(await page.evaluate(() => window.spoken[1].text), await chunks.nth(1).locator("span[lang]").textContent());
    await seek.nth(1).click();
    const track=listen.locator(".follow-voice");
    await track.click();
    assert.equal(await track.getAttribute("aria-pressed"),"true");
    await listen.locator(".voice-queue").dispatchEvent("wheel",{deltaY:40});
    await listen.locator(".follow-voice[aria-pressed=false]").waitFor();
    await chunks.last().click();
    assert.equal(await track.getAttribute("aria-pressed"),"false");
    await track.click();
    assert.equal(await track.getAttribute("aria-pressed"),"true");
    assert.ok(await seek.last().isDisabled());
    await page.evaluate(() => {
      window.spoken[2].onend();
      window.spoken[2].onerror();
      window.spoken[0].onstart();
    });
    assert.equal(await page.evaluate(() => window.spoken.length), 4);
    await fits();
    await page.evaluate(() => {
      const synth = window.speechSynthesis;
      const reduced = synth.getVoices().filter((v) => v.voiceURI !== "second");
      synth.getVoices = () => reduced;
      synth.dispatchEvent(new Event("voiceschanged"));
    });
    await seek.first().waitFor({ state: "detached" });
    await toggle.click();
    assert.equal(await page.evaluate(() => window.voiceUsed), "local");
    assert.equal(await page.evaluate(() => window.spoken.at(-1).rate), 1.5);
    await seek.last().click();
    assert.equal(await listen.locator("progress").getAttribute("value"), "2");
    await seek.first().click();
    assert.equal(await listen.locator("progress").getAttribute("value"), "1");
    const sleep = listen.locator('select:has(option[value="60"])');
    await sleep.selectOption("5");
    const beforeSleep = await page.evaluate(()=>window.spoken.length);
    await page.evaluate(()=>{
      const now=Date.now;
      try {
        Date.now=()=>now()+301000;
        window.spoken.at(-1).onend();
      } finally { Date.now=now; }
    });
    await listen.locator('.voice-passage[aria-current="step"]').waitFor();
    await page.waitForFunction(()=>document.querySelector('.listen select:has(option[value="60"])')?.value==="0");
    assert.equal(await sleep.inputValue(),"0");
    assert.equal(await page.evaluate(()=>window.spoken.length),beforeSleep);
    assert.equal(await chunks.nth(1).getAttribute("aria-current"),"step");
    await toggle.click();
    assert.equal(await page.evaluate(()=>window.spoken.length),beforeSleep+1);
    await listen.locator(":scope > button").last().click();
    await page.evaluate(() => window.spoken.at(-1).onend());
    assert.equal(await listen.locator("progress").count(), 0, "stale callback after stop");
    await page.evaluate(() => {
      const synth = window.speechSynthesis;
      const remote = synth.getVoices().filter((v) => !v.localService);
      synth.getVoices = () => remote;
      synth.dispatchEvent(new Event("voiceschanged"));
    });
    await page.locator(".listen-note").waitFor();
    assert.equal(await page.locator(".listen > button").count(), 0);
    await page.locator(".front [data-window=blind]").click();
    assert.equal(await page.locator(".front-grid button").count(), 0);
    await page.locator(".front [data-window=today]").click();
    await page.getByRole("button", { name: "10 min", exact: true }).click();
    await fits();
    await collection("all");
    await more.click();
    await page.locator(".source-settings").click();
    const outlets = page.locator(".outlets input[type=checkbox]");
    await outlets.nth(1).uncheck();
    await outlets.first().uncheck();
    assert.equal(await page.locator(".outlets .primary").isDisabled(), true);
    await outlets.first().check();
    await page.locator(".outlets .primary").click();
    await page.locator(".outlets").waitFor({ state: "detached" });
    await page.locator(".card").first().waitFor();
    assert.deepEqual(edition.sources.muted, ["Il Giornale"]);
    await openSearch();
    await page.locator(".find input").fill("Parlamento 0");
    await page.locator(".card").click();
    await fits();
    await page.locator(".actions button").nth(0).click();
    await page.locator(".actions button").nth(1).click();
    assert.match(page.url(), /story=0/);
    const actions = page.locator(".passage-actions");
    const selectionDraft = page.locator("#story-question");
    const selectText = async target => {
      await target.evaluate(node => {
        const range = document.createRange();
        range.selectNodeContents(node.firstChild);
        const selection = document.getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
      });
      await actions.waitFor();
    };
    await page.locator(".ask-question > summary").click();
    await selectionDraft.fill("Do not lose this");
    await page.locator(".ask-question > summary").click();
    await selectText(page.locator("article .dek"));
    assert.equal(await actions.locator("button").count(),4);
    await fits();
    await actions.locator("button").nth(1).click();
    await page.locator("#story-question:focus").waitFor();
    assert.match(await selectionDraft.inputValue(),/«Il testo passa al Senato\.»/);
    await page.locator(".ask-question form > button.prep").click();
    assert.equal(await selectionDraft.inputValue(),"Do not lose this");
    await selectionDraft.fill("");
    await page.locator(".ask-question > summary").click();
    assert.equal(writes.filter(w => w.path === "ask").length,0);
    const storyMore = page.locator(".story-more");
    assert.equal(await page.locator(".byline a[rel~=noreferrer]").getAttribute("href"), "https://example.org/report");
    await storyMore.click();
    await page.locator("details:has(.follow-controls) summary").click();
    await page.locator(".follow-controls input[type=checkbox]").check();
    await page.locator(".follow-controls input[type=date]").fill("2099-12-24");
    await fits();
    await page.locator(".follow-controls input[type=checkbox]").uncheck();
    await page.locator("article .sources-drawer > summary").click();
    await page.locator(".signal-note summary").click();
    await page.locator(".signal-note p").waitFor();
    await page.locator(".headlines summary").click();
    await page.locator("article").evaluate(el=>el.scrollIntoView({block:"start"}));
    await page.evaluate(()=>new Promise(r => requestAnimationFrame(()=>requestAnimationFrame(r))));
    await page.evaluate(() => window.scrollBy(0, 170));
    await page.locator(".reading-bar[data-away]").waitFor({state:"attached"});
    await page.evaluate(() => window.scrollBy(0, -90));
    await page.locator(".reading-bar:not([data-away])").waitFor();

    assert.equal(await page.locator(".headlines button").count(), 2);
    await fits();
    await page.locator(".headlines button").last().click();
    assert.ok(
      (await page.locator("#evidence").innerText()).includes(institution),
    );
    assert.ok(
      (await page.locator("#evidence").innerText()).includes(
        "Límite al alquiler",
      ),
    );
    assert.equal(await page.locator('article a[href*="camera.it"]').count(), 1);
    const compact = page.locator(".compact-report").first();
    assert.equal(await compact.locator("a").count(), 1);
    assert.ok(!(await compact.innerText()).includes("Una nuova legge"));
    await compact.locator("summary").click();
    assert.match(await compact.innerText(), /Una nuova legge/);
    await compact.locator("summary").click();
    const reports = page.locator(".report-tools");
    await reports.locator("summary").click();
    await reports.locator("select").selectOption("it");
    assert.match(await reports.locator("summary").innerText(), /1 \/ 2/);
    assert.match(await page.locator("#evidence").innerText(), /Límite al alquiler/);
    await reports.locator("input[type=search]").fill("not-a-publisher");
    assert.equal(await page.locator(".compact-report").count(), 0);
    assert.equal(await page.locator("#evidence").count(), 1);
    await fits();
    await reports.locator("button").click();
    assert.match(await reports.locator("summary").innerText(), /2 \/ 2/);
    await reports.locator("summary").click();
    await page.locator(".other-papers summary").click();
    assert.equal(
      await page.locator('.other-papers a[rel~="noreferrer"]').count(),
      2,
    );
    for (const url of await page
      .locator(".other-papers a")
      .evaluateAll((links) => links.map((a) => a.href)))
      assert.equal(new URL(url).pathname + new URL(url).search, "/");
    await fits();
    await page.locator(".tabs button").first().click();
    await page.locator(".why summary").click();
    await page.locator(".why button").first().click();
    await page.locator(".why [role=status]").waitFor();
    assert.equal(await page.locator(".read-article").count(),1);
    assert.ok(await page.locator(".research-switch input").isChecked());
    if (process.env.READING_CAPTURE) await page.locator(".ask").screenshot({path:process.env.READING_CAPTURE+"/reading"+width+".png"});
    await page.locator(".explore > summary").click();
    const articleSources=page.locator(".source-picker");
    for (const box of await articleSources.locator("input").all()) await box.uncheck();
    assert.ok(await page.locator(".read-article").isDisabled());
    for (const box of await articleSources.locator("input").all()) await box.check();
    await page.locator(".explore .studio-row button").last().click();
    let finishSearch;
    pendingReply = new Promise(done=>{finishSearch=done;});
    await page.locator(".read-article").press("Enter");
    const early = page.locator(".studio").getByText("Prima lettura",{exact:false}).first();
    await early.waitFor();
    assert.equal(await page.locator(".ask-question").count(),0);
    await fits();
    finishSearch();
    pendingReply = undefined;
    const update=page.locator(".ask [role=status] button.prep").first();
    await update.waitFor();
    assert.ok(await early.isVisible());
    assert.equal(await page.locator("#story-answer").getAttribute("data-latest"),"false");
    await update.click();
    await early.waitFor({state:"detached"});
    assert.equal(await page.locator("#story-answer").getAttribute("data-latest"),"true");
    await page.locator("#story-answer:focus").waitFor();
    assert.equal(await page.locator("#story-answer").getAttribute("data-article"), "true");
    assert.doesNotMatch(await page.locator("#story-answer").innerText(), /\d/);
    assert.equal(await page.locator("article > .dek:visible").count(),0);
    if (process.env.READING_CAPTURE) await page.locator(".ask").screenshot({path:process.env.READING_CAPTURE+"/article"+width+".png"});
    const tools=page.locator(".studio-tools");
    const articleBody=page.locator(".studio");
    await selectText(articleBody.locator('[data-passage="cited"]').first());
    assert.equal(await actions.locator("button").count(),3);
    await page.keyboard.press("Alt+Enter");
    await actions.locator("button:focus").press("Enter");
    assert.match(await selectionDraft.inputValue(),/«Approvato»/);
    await selectionDraft.fill("");
    await page.locator(".ask-question > summary").click();
    assert.equal(await articleBody.locator(".claim-preview").count(),0);
    await page.locator("article .sources-drawer > summary").press("Enter");
    await tools.locator("> summary").press("Enter");
    await articleBody.locator(".claim-preview").waitFor();
    await tools.locator('input[type="search"]').fill("absent");
    assert.equal(await articleBody.locator("> [data-claim]").count(),0);
    await tools.locator('input[type="search"]').fill("approvato");
    await articleBody.locator("[data-claim] .studio-row button").first().click();
    await tools.locator(".studio-row").first().locator("button").last().click();
    await tools.locator(".studio-row").nth(1).locator("button").nth(2).click();
    assert.equal(await articleBody.locator("progress").count(),1);
    await fits();
    await page.locator("article .sources-drawer > summary").press("Enter");
    assert.deepEqual(writes.filter(w => w.path === "ask").at(-1).body.reading, {
      article: {style: "news", depth: "medium"}, web:true,
    });
    await fits();
    const section = page.locator(".reading-section");
    assert.equal(await section.locator(".ref").isVisible(), false);
    await section.locator("summary").press("Enter");
    await section.locator(".ref").press("Enter");
    await page.locator("#context-web-1:focus").waitFor();
    const quote = page.locator("#context-web-1 .cited-passage");
    assert.equal(await quote.locator("blockquote:visible").innerText(), "Rental history");
    await quote.locator("summary").press("Enter");
    assert.equal(await quote.locator(".paired-sentences blockquote").last().innerText(),"Rental history");
    assert.equal(await quote.locator("details blockquote[data-passage=original]").innerText(), "Storia degli affitti");
    await fits();
    if (process.env.READING_CAPTURE) await page.locator("#context-web-1").screenshot({path:process.env.READING_CAPTURE+"/citation"+width+".png"});
    await page.locator("#context-web-1 .return-reading").press("Enter");
    await section.locator(".ref:focus").waitFor();
    await section.locator("summary").press("Enter");
    assert.equal(await section.locator(".ref").isVisible(), false);
    await articleBody.locator("> section .ref").last().click();
    assert.equal((await articleBody.locator("> section .ref").last().innerText()).trim().split(/\s/)[0],
      await page.locator("#context-web-1 .report-number").last().innerText());
    assert.equal(await page.locator("#context-web-1 a").getAttribute("href"),"https://it.wikipedia.org/?curid=12");
    await page.locator("#context-web-1:focus").waitFor();
    const sheet = page.locator("dialog.citation-sheet[open]");
    assert.equal(await sheet.count(),1);
    assert.equal(await sheet.locator(".studio-tools, .report-tools, .tabs").count(),0);
    await page.keyboard.press("Escape");
    const trigger = articleBody.locator("> section .ref").last();
    await sheet.waitFor({state:"detached"});
    assert.equal(await trigger.evaluate(el=>el === document.activeElement),true);
    await page.goForward();
    await page.locator("#context-web-1:focus").waitFor();
    await page.goBack();
    await sheet.waitFor({state:"detached"});
    assert.equal(await trigger.evaluate(el=>el === document.activeElement),true);
    await page.locator(".ask-question > summary").click();
    await page.locator(".research-switch input").uncheck();
    await page.locator(".question-shortcuts button").first().click();
    assert.match(await page.locator(".ask textarea").inputValue(), /Approvato/);
    assert.equal(writes.filter(w => w.path === "ask").length, 1);
    await page.locator(".ask textarea").fill("What happened?");
    await page.locator(".ask .primary").click();
    await page.locator(".ask .claim-outline button").nth(1).waitFor();
    await page.locator("#story-answer:focus").waitFor();
    await page.waitForFunction(() => {
      const rect = document.querySelector("#story-answer").getBoundingClientRect();
      return rect.top >= (document.querySelector(".reading-bar")?.getBoundingClientRect().bottom ?? 0) - 1 &&
        rect.bottom <= innerHeight;
    });
    assert.equal(writes.filter(w => w.path === "ask").at(-1).body.reading.history[0].answer, "Approvato");
    assert.equal(await page.locator(".context-links").count(), 0);
    await page.locator(".ref").first().click();
    await page.locator("#evidence").waitFor();
    assert.equal(
      await page.locator("#evidence a").getAttribute("href"),
      "https://example.org/report",
    );
    await page.locator(".tools .budget-open").click();
    assert.equal(await page.locator(".usage dd").last().innerText(), "3");
    await page.locator("[name=hour]").selectOption("7");
    await page.locator("dialog .primary").click();
    await page.locator("dialog").waitFor({ state: "hidden" });
    assert.deepEqual(edition.schedule, { lang, hour: 7 });
    // Inject the second bookmark before the new reader mounts. Writing while
    // the previous page is active races its pending profile persistence.
    await page.evaluate(() => sessionStorage.setItem("fixture:add-bookmark", "2"));
    await page.addInitScript(() => {
      if (window !== window.top) return;
      const id = sessionStorage.getItem("fixture:add-bookmark");
      if (!id) return;
      sessionStorage.removeItem("fixture:add-bookmark");
      const key = "riscontro.profile.1";
      const profile = JSON.parse(localStorage.getItem(key));
      if (!profile.saved.includes(id)) profile.saved.push(id);
      localStorage.setItem(key, JSON.stringify(profile));
    });
    await page.reload();
    await page.locator(".actions button").first().waitFor();
    assert.equal(await page.locator(".actions :is([aria-pressed=true], [data-saved=true])").count(), 2);
    await collection("saved");
    const picker = page.locator(".export-picker");
    await picker.locator(":scope > summary").click();
    const manifest=picker.locator('a[download$="-changes.json"]');
    const changes=JSON.parse(decodeURIComponent((await manifest.getAttribute("href")).split(",")[1]));
    assert.equal(changes.added.length,2);
    assert.deepEqual(changes.removed,[]);
    const searchSaved = picker.locator("input[type=search]");
    const choices = picker.locator(".choices input");
    const bulk = picker.locator(".bulk button");
    assert.equal(await choices.count(), 2);
    await bulk.nth(1).click();
    assert.ok(await page.locator(".download-saved").isDisabled());
    await searchSaved.fill("congreso");
    assert.equal(await choices.count(), 1);
    await bulk.first().click();
    await searchSaved.clear();
    const options = page.locator(".export-saved details").last();
    await options.locator("summary").click();
    const noLinks = options.locator("input[name=noUrls]");
    await noLinks.check();
    await openSearch();
    await field.fill("noresultfortesting");
    await page.locator(".recovery").waitFor();
    await field.press("Escape");
    assert.ok(await noLinks.isChecked());
    assert.equal(await picker.locator(".choices input:checked").count(), 1);
    await fits();
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.locator(".download-saved").click(),
    ]);
    const html = await readFile(await download.path(), "utf8");
    const verify = page.locator(".verify-file input");
    assert.equal(await page.locator(".verify-file [data-result]").count(),0);
    await verify.setInputFiles({name:"different.html",mimeType:"text/html",buffer:Buffer.from("other")});
    await page.locator(".verify-file [data-result=mismatch]").waitFor();
    await verify.setInputFiles({name:"saved.html",mimeType:"text/html",buffer:Buffer.from(html)});
    await page.locator(".verify-file [data-result=match]").waitFor();
    await fits();
    assert.ok(html.includes("Tetto agli affitti in Parlamento 0"));
    assert.ok(html.includes(institution));
    assert.ok(!html.includes("What happened?"));
    assert.ok(!html.includes("https://example.org/report"));
    assert.ok(!html.includes("Parlamento 2"));
    const offline=await browser.newContext({viewport:{width:320,height:640},offline:true});
    try{
      const paper=await offline.newPage();
      await paper.setContent(html);
      const links=paper.locator('a[href^="#"]');
      assert.ok(await links.count()>0);
      assert.ok(await links.evaluateAll(nodes=>nodes.every(a=>document.getElementById(a.hash.slice(1)))));
      await links.first().click();
      assert.ok(await paper.locator(":target").count());
      await paper.emulateMedia({media:"print"});
      await paper.locator("h1").evaluate(h=>h.textContent="Donaudampfschifffahrt".repeat(40));
      assert.ok(await paper.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    }finally{await offline.close()}
    await download.delete();
    await bulk.last().click();
    assert.equal(await picker.locator(".choices input:checked").count(), 1);
    assert.match(await picker.locator("label:has(input:checked)").innerText(), /Parlamento 2/);
    assert.equal(await page.locator(".export-saved [role=status] a").count(), 0);
    await collection("updates");
    await page.locator(".card[data-story='1']").click();
    // A short sheet can already be at its end on the first frame.
    await page.locator(".read-state .read-check").waitFor();
    await storyMore.click();
    await page.locator(".thread-links button").first().click();
    assert.match(page.url(), /story=0/);
    await collection("updates");
    // The completed sheet should no longer be offered as a pending update.
    await page.locator(".card[data-story='1']").waitFor({state:"detached"});
    await fits();
    await collection("following");
    await page.locator(".watch-settings input").fill("Politica");
    await page.locator(".watch-settings .primary").click();
    const conceal = page.locator(".watch-settings > button[aria-pressed]");
    await conceal.click();
    await page.locator(".card").first().click();
    await page.locator("#story-title").waitFor();
    assert.equal(await page.locator(".watch-match").count(), 0);
    await page.goBack();
    assert.equal(await conceal.getAttribute("aria-pressed"), "true");
    await conceal.click();
    await page.locator(".watch-tags button").click();
    assert.equal(await page.locator(".watch-tags button").count(), 0);
    await collection("all");
    await more.click();
    await page.locator(".edition-question summary").click();
    await page.locator(".edition-question input[type=checkbox]").check();
    await page
      .locator(".edition-entry input")
      .fill("Which reports mention Parliament?");
    await page.locator(".edition-entry .primary").click();
    await page.locator(".edition-answer .ref").click();
    assert.equal(
      await page.locator(".edition-evidence a").getAttribute("href"),
      "https://example.org/report",
    );
    assert.equal(writes.at(-1).body.ids.length, 7);
    await page.locator(".matched-stories summary").click();
    assert.equal(await page.locator(".matched-stories button").count(), 7);
    await page.locator(".matched-stories button").first().click();
    await page.locator("#story-title").waitFor();
    await page.goBack();
    await page
      .locator(".edition-answer > h2")
      .filter({ hasText: "Which reports mention Parliament?" })
      .waitFor();
    await page.locator(".edition-question input[type=checkbox]").uncheck();
    await page.locator(".edition-entry input").fill("???");
    await page.locator(".edition-entry .primary").click();
    await page
      .locator(".edition-answer h2")
      .filter({ hasText: "???" })
      .waitFor();
    assert.equal(
      await page.locator(".edition-entry input").inputValue(),
      "???",
    );
    await page.locator(".edition-entry input").fill("zzyyxx");
    await page.locator(".edition-entry .primary").click();
    await page
      .locator(".edition-answer h2")
      .filter({ hasText: "zzyyxx" })
      .waitFor();
    assert.equal(writes.at(-1).body.ids, undefined);
    assert.equal(await page.locator(".edition-answer .ref").count(), 0);
    assert.equal(await page.locator(".edition-evidence").count(), 0);
    await fits();
    // A cited, ephemeral reply must not outlive its conversation.
    await openSearch();
    await field.fill("Parlamento 0");
    await page.locator(".card").click();
    await page.locator(".ask-question > summary").click();
    await page.locator(".ask textarea").fill("Which report?");
    await page.locator(".ask .primary").click();
    await page.locator(".ask .ref").first().click();
    await page.locator(".selected-claim").waitFor();
    await storyMore.click();
    await page.locator(".thread-links button").first().click();
    await selectText(page.locator('#story-title[data-passage="translated"]'));
    assert.equal(await actions.locator("button").count(),3);
    await page.keyboard.press("Escape");
    await actions.waitFor({state:"hidden"});
    await page.goBack();
    await page.locator("#evidence").waitFor();
    assert.equal(await page.locator(".selected-claim, .citation-return").count(), 0);
    await page.goBack();
    // Start from a fresh history. Extend the layout so the end stays below
    // the viewport when testing interrupted reading and keyboard navigation.
    await page.evaluate(()=>{
      const key="riscontro.profile.1";
      const p=JSON.parse(localStorage.getItem(key));
      localStorage.setItem(key,JSON.stringify({...p,read:{},positions:{}}));
    });
    await page.reload();
    const belowFold = await page.addStyleTag({content:"article .dek { min-height: 150vh; }"});
    await refineToggle.click();
    await page.locator(".edition-filters [aria-pressed]").first().click();
    await page.locator(".apply-filters").click();
    const unread = await page.locator(".card").evaluateAll(nodes => nodes.map(n => n.dataset.story));
    assert.ok(unread.length >= 3);
    await page.locator(".card").first().click();
    const footer = page.locator(".story-footer button");
    for (const id of unread.slice(1,3)) {
      // Trigger navigation without scrolling past the end to reach the footer.
      await footer.last().evaluate(button=>button.click());
      await page.waitForURL(u=>u.searchParams.get("story")===id);
      assert.equal(new URL(page.url()).searchParams.get("story"),id);
    }
    await footer.nth(1).evaluate(button=>button.click());
    await page.waitForURL(u=>u.searchParams.get("story")===unread[1]);
    assert.equal(new URL(page.url()).searchParams.get("story"),unread[1]);
    await page.locator(".back").click();
    await page.waitForURL(u => !u.searchParams.has("story"));
    assert.equal(await page.locator(".card").count(), unread.length);
    await page.bringToFront();
    await page.locator(".card[data-story='6']").click();
    await page.locator("article .dek").evaluate(node=>node.scrollIntoView({block:"start"}));
    const savedProgress = key => JSON.parse(localStorage.getItem("riscontro.profile.1"))?.[key]?.["6"];
    await page.waitForFunction(savedProgress,"positions",{timeout:8000});
    const capture=async (state)=>{
      if(process.env.READING_CAPTURE) await page.screenshot({path:process.env.READING_CAPTURE+"/"+state+width+".png"});
    };
    assert.equal(await page.locator(".read-state .read-check").count(),0);
    await capture("partial");
    await page.locator("article .dek").evaluate(node=>node.scrollIntoView({block:"end"}));
    await page.waitForFunction(savedProgress,"read",{timeout:2000});
    await belowFold.evaluate(node=>node.remove());
    await page.locator(".read-state .read-check").waitFor();
    await capture("completed");
    await page.locator(".back").click();
    await page.waitForURL(u => !u.searchParams.has("story"));
    assert.equal(await page.locator(".card").count(), unread.length - 1);
    await page.locator(".card").first().click();
    await refineToggle.click();
    await page.locator(".apply-filters").click();
    assert.equal(new URL(page.url()).searchParams.has("story"),false);
    await page.locator(".card").first().waitFor();
    // An answer finishing on another story stays available without spending again.
    await page.reload();
    const finishedCard = page.locator(".card[data-story='6']");
    await finishedCard.locator(".kicker .read-check").waitFor();
    assert.equal(await finishedCard.locator(".read-check").count(), 1);
    assert.equal(await page.locator(".card[data-finished=false] .read-check").count(), 0);
    assert.ok(await finishedCard.evaluate(card => {
      const badge=card.querySelector(".read-check");
      const heading=card.querySelector("strong");
      return card.getAttribute("aria-describedby").split(" ").includes(badge.parentElement.id) &&
        badge.getBoundingClientRect().bottom <= heading.getBoundingClientRect().top;
    }));
    await page.locator(".card[data-story='6']").scrollIntoViewIfNeeded();
    await capture("feed");
    await page.locator(".card").first().click();
    let release;
    pendingReply = new Promise(done => { release = done; });
    const previousAsks = writes.filter(w => w.path === "ask").length;
    const sent = page.waitForRequest(req => req.url().endsWith("/ask"));
    await page.locator(".read-article").click();
    await sent;
    await footer.last().click();
    release();
    pendingReply = undefined;
    await page.locator(".read-article:enabled").waitFor();
    assert.equal(await page.locator("#story-answer").count(), 0);
    await page.goBack();
    await page.locator("#story-answer").waitFor();
    assert.equal(writes.filter(w => w.path === "ask").length,previousAsks+1);
    await page.locator(".ask-question > summary").click();
    const question = page.locator("#story-question");
    await page.locator(".research-switch input").uncheck();
    await question.fill("Local sources");
    pendingReply = new Promise(done => { release = done; });
    const localSent = page.waitForRequest(req => req.url().endsWith("/ask"));
    await page.locator(".ask .primary").click();
    assert.equal((await localSent).postDataJSON().reading.web, undefined);
    await footer.last().click();
    await page.goBack();
    await page.locator("#story-answer").waitFor();
    release();
    pendingReply = undefined;
    await page.locator(".ask .claim-outline button").nth(1).waitFor();
    await page.locator(".ask-question > summary").click();
    assert.equal(await page.locator(".research-switch input").isChecked(),false);
    await page.locator(".research-switch input").check();
    await question.fill("Draft");
    await page.locator(".question-shortcuts button").first().click();
    const reset = page.locator(".clear-conversation");
    page.once("dialog", dialog => dialog.dismiss());
    await reset.click();
    assert.match(await question.inputValue(),/Approvato/);
    await page.locator(".ask .ref").first().click();
    await page.locator(".selected-claim").waitFor();
    page.once("dialog", dialog => dialog.accept());
    await reset.click();
    assert.equal(await page.locator("#story-answer").count(),0);
    assert.equal(await page.locator(".selected-claim, .citation-return").count(), 0);
    await page.locator("#evidence").waitFor();
    assert.equal(await question.inputValue(),"");
    unverified = true;
    const beforeFallback = writes.filter(w => w.path === "ask").length;
    await page.locator(".read-article").click();
    await page.locator(".ask [role=status]").filter({hasText:/conteggiata|counted toward|contabilizado/}).waitFor();
    await page.locator(".ask details[open]").getByText("Storia degli affitti").first().waitFor();
    assert.equal(writes.filter(w => w.path === "ask").length, beforeFallback + 1);
    assert.equal(await page.locator(".ask .studio").count(),0);
    unverified = false;
    await page.locator(".ask-question > summary").click();
    await question.fill("New conversation");
    budget.spent = budget.limit;
    const freshReply = page.waitForRequest(req => req.url().endsWith("/ask"));
    await page.locator(".ask .primary").click();
    assert.deepEqual((await freshReply).postDataJSON().reading.history,[]);
    // The fallback heading survives while the new answer is in flight.
    // Wait for its replacement before opening the newly mounted controls.
    await page.locator(".studio [data-claim]").first().waitFor();
    await page.locator("article .sources-drawer > summary").click();
    await page.locator(".sources-drawer[open] .studio-tools > summary").click();
    await page.locator(".studio [data-claim] .studio-row button").waitFor();
    assert.equal(await page.locator(".ask-question").count(),0);
    assert.equal(await page.locator(".studio [data-claim] .studio-row button").count(),1);
    page.once("dialog", dialog => dialog.accept());
    await reset.click();
    assert.equal(await page.locator("#story-answer").count(),0);
    budget.spent = 0;
    await page.goto(server.resolvedUrls.local[0]);
    // Personal stories only send the story ID. Free sources stay readable without a model.
    edition.events = [{...events[0],sources:[{...events[0].sources[0], local_only:true},events[0].sources[1]]}];
    await page.reload();
    await page.locator(".card").first().click();
    assert.equal(await page.locator("article .dek[data-passage], #story-title[data-passage]").count(), 0);
    await page.goto(server.resolvedUrls.local[0]);
    const route = edition.route;
    edition.route = null;
    edition.events=[{...events[0],id:"restricted",title:"Restricted",sources:[{...events[0].sources[0],local_only:true}]}];
    await page.reload();
    await page.locator(".card").first().click();
    const info = page.locator(".story-lookup .search-info");
    assert.equal(await info.locator("small").isVisible(), false);
    await info.locator("summary").click();
    assert.match(await info.innerText(),/Google News.*Europe PMC/);
    await info.locator("summary").click();
    await page.locator("article .sources-drawer > summary").click();
    await page.locator("article .tabs").waitFor();
    await page.locator("article .sources-drawer > summary").click();
    assert.equal(publicLookups,0);
    await page.locator(".one-fallback > summary").click();
    await page.locator(".one-fallback > button.prep").waitFor();
    assert.equal(await page.locator(".story-lookup .refine-reading input").isVisible(),false);
    await page.locator(".story-lookup .refine-reading > summary").click();
    await page.locator(".story-lookup .refine-reading input").waitFor();
    await page.locator(".one-fallback > button.prep").click();
    await page.locator(".coverage-preview").waitFor();
    await page.locator("article .sources-drawer > summary").click();
    await page.locator(".story-lookup .compact-report").first().waitFor();
    assert.equal(await page.locator(".coverage-preview p").innerText(),events[0].summary);
    assert.equal(await page.locator(".story-lookup .refine-reading input").isVisible(),false);
    assert.equal(publicLookups,2);
    await page.locator(".story-lookup .refine-reading > summary").click();
    await page.locator(".story-lookup .refine-reading input").fill("no match");
    await page.locator(".story-lookup .refine-reading form button").click();
    await page.locator(".story-lookup .refine-reading input:enabled").waitFor();
    assert.equal(await page.locator(".coverage-preview, .story-lookup .compact-report").count(),0);
    assert.equal(await page.locator(".read-article").count(),0);
    await fits();
    await page.locator(".back").click();
    edition.route = route;
    await page.reload();
    await page.locator(".card").first().click();
    await page.locator(".one-fallback > summary").click();
    await page.locator(".coverage-preview").waitFor();
    await page.locator(".read-article").click();
    await page.locator(".submitted-question[data-article=true]").waitFor();
    assert.equal(await page.locator(".dek:visible, .coverage-preview").count(),0);
    assert.equal(await page.locator("article .sources-drawer").count(),1);
    assert.equal(await page.locator("article .ask-question").count(),1);
    await fits();
    await page.locator(".back").click();
    // A prepared article is available immediately, with no second generation.
    edition.events=[{...events[2],id:"ready",date:day(0),sources:["Uno","Due"].map((origin,i)=>({
      ...events[2].sources[0],id:"ready"+i,outlet:origin,origin,title:"Testo sulla casa "+i,
    }))}];
    await page.reload();
    await more.click();
    await page.locator(".prepare-reading summary").click();
    await fits();
    const prepButton=page.locator(".prep-tools details button.prep");
    await prepButton.click();
    await prepButton.waitFor({state:"detached"});
    await more.click();
    const countAsks=writes.filter(w=>w.path==="ask").length;
    await page.locator(".card").first().click();
    await page.locator(".studio").getByText("Articolo preparato",{exact:false}).first().waitFor();
    assert.equal(writes.filter(w=>w.path==="ask").length,countAsks);
    await page.locator(".back").click();
    await page.reload();
    await page.locator(".card").first().click();
    await page.locator(".explore > summary").click();
    await page.locator(".explore .studio-row button").first().click();
    await page.locator(".explore > label input").first().check();
    const quickRequest=page.waitForRequest(req=>req.url().endsWith("/ask"));
    await page.locator(".read-article").click();
    assert.deepEqual((await quickRequest).postDataJSON().reading,{web:true,quick:true,article:{style:"brief",depth:"flash"}});
    await page.locator("#story-answer").waitFor();
    await page.locator(".back").click();
    // A real revision offers linked evidence before the unchanged, opt-in reading.
    const beforeUpdate = writes.filter(w=>w.path==="ask").length;
    edition.events = [{...events[6],version:2,sources:[...events[6].sources,events[1].sources[0]]}];
    await page.reload();
    await page.addStyleTag({content:".return-news { min-height: 150vh; }"});
    await page.locator(".card").first().click();
    await page.locator(".return-news button").first().waitFor();
    assert.equal(await page.locator(".card[data-story='6'] .read-check").count(),0);
    assert.equal(await page.locator(".read-state .read-check").count(),0);
    await capture("revised");
    assert.match(await page.locator(".return-news").innerText(),/Il Quotidiano/);
    await fits();
    // Finish the revision before inspecting its source. Its optional long
    // article has an independent checkpoint, even on a completed event.
    assert.equal((await page.evaluate(savedProgress,"read")).version,1);
    await page.locator(".return-news").evaluate(node=>node.scrollIntoView({block:"end"}));
    await page.locator(".read-state .read-check").waitFor();
    assert.equal((await page.evaluate(savedProgress,"read")).version,2);
    await page.locator(".return-news button").first().press("Enter");
    await page.locator("#evidence").waitFor();
    assert.equal(writes.filter(w=>w.path==="ask").length,beforeUpdate);
    await page.locator(".back").click();
    if (width === 390) {
      longArticle = true;
      await page.locator(".card").first().click();
      await page.locator(".read-article").click();
      const anchor = page.locator("#answer-ref-text-9");
      await anchor.waitFor();
      await anchor.evaluate(node=>node.scrollIntoView({block:"start"}));
      await page.waitForFunction(()=>JSON.parse(localStorage.getItem("riscontro.profile.1"))
        ?.positions?.["6"]?.paragraph>3,undefined,{timeout:8500});
      const visible=await page.evaluate(savedProgress,"positions");
      assert.equal((await page.evaluate(savedProgress,"read")).version,2);
      await page.locator(".back").click();
      await page.waitForURL(u => !u.searchParams.has("story"));
      // Revealing Back can scroll the sticky bar into view. Reopen at the
      // final saved paragraph and ensure leaving didn't lose our place.
      const checkpoint=await page.evaluate(savedProgress,"positions");
      assert.equal(checkpoint.article,true);
      assert.equal(checkpoint.version,2);
      assert.ok(Math.abs(checkpoint.paragraph-visible.paragraph)<=1);
      await page.locator(".card").first().click();
      await page.locator("#answer-ref-text-"+checkpoint.paragraph+":focus").waitFor();
      assert.equal(writes.filter(w=>w.path==="ask").length,beforeUpdate+1);
      await page.locator(".back").click();
      longArticle = false;
    }
    // Large editions keep the full query scope, even when only a batch is mounted.
    edition.events = Array.from({length: 95}, (_, i) => ({
      ...events[2], id: "batch" + i, title: "Batch edition " + i,
      sources: [{...events[2].sources[0], id: "batch-report-" + i}],
    }));
    await page.reload();
    await page.locator(".batch").waitFor();
    assert.equal(await page.locator(".card").count(), 40);
    await page.locator(".batch button").first().click();
    await page.locator("#card-40:focus").waitFor();
    assert.equal(await page.locator(".card").count(), 80);
    await openSearch();
    await field.fill("Batch 94");
    assert.equal(await page.locator(".card").count(), 1);
    await field.press("Escape");
    await page.locator(".card").first().click();
    await page.locator(".story-footer button").last().click();
    assert.match(await page.locator(".story-footer small").innerText(), /2 \/ 95/);
    await page.locator(".back").click();
    await page.locator(".card:focus").waitFor();
    await fits();
    assert.deepEqual(errors, []);
    console.log("passed live reader", width, lang);
    await page.close();
  }
  // Requests, follows and saves that outlive the story they belong to.
  for (const width of [1280, 390]) {
    const context = await browser.newContext({ viewport: { width, height: 830 }, locale: "es-ES" });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(4000);
    const today = new Date();
    const local = (offset) => {
      const d = new Date(today);
      d.setDate(d.getDate() + offset);
      return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
    };
    const report = (id, title) => ({ id, origin: id, outlet: "Diario", lang: "es", title, date: local(0),
      text: "El Parlamento aprueba la ley del alquiler tras un largo debate en la cámara.", url: "https://example.org/" + id });
    const events = ["uno", "dos", "tres"].map((id) => ({
      id, country: "ES", date: local(0), version: 1, title: "Noticia " + id, summary: "Un resumen de la votación.",
      topic: "Política", timeline: [], claims: [], sources: [report(id + "-a", "Votación " + id), report(id + "-b", "Debate " + id)],
    }));
    const budget = { limit: 15, spent: 0, prepared: 0, automatic: 60, reset: "2026-12-22T00:00:00Z" };
    const edition = { live: true, route: "middle", managed: true, defaultCountries: ["ES"], budget, events, social: [],
      sources: { outlets: ["Diario"], muted: [] }, schedule: null };
    let answer, failure, editions = 0, offline = false;
    await page.route("**/auth/session", (route) =>
      route.fulfill({ json: { enabled: false, user: null, oidc: false, local: false, signup: false } }));
    await page.route("**/api/v1/**", async (route) => {
      const path = new URL(route.request().url()).pathname.split("/").pop();
      if (path === "edition") {
        editions++;
        return offline ? route.abort() : route.fulfill({ json: edition });
      }
      if (path !== "ask") return route.fulfill({ contentType: "application/json", body: "null" });
      await answer;
      if (failure) return route.fulfill({ status: failure === "exhausted" ? 429 : 409, json: { error: failure } });
      return route.fulfill({ json: { budget, version: 1, claims: [{ kind: "answer", text: "Una respuesta con fuente.", sources: ["uno-a"] }] } });
    });
    await page.addInitScript(([yesterday, day]) => {
      if (window !== window.top || localStorage.getItem("riscontro.profile.1")) return;
      localStorage.setItem("riscontro.profile.1", JSON.stringify({
        saved: ["gone-1", "gone-2", "gone-3"], savedDays: { "gone-1": "2026-12-20" }, savedVersions: { "gone-1": 2 },
        following: ["dos", "tres", "old-1", "old-2"], rules: { dos: { until: yesterday }, "old-1": { confirm: true } },
        read: { tres: { at: 1, version: 0, date: day, ids: ["tres-a"] }, "old-1": { at: 1, version: 1, date: "2026-12-20", ids: [] } },
        watch: [], pins: [], signals: {}, paused: false, chronological: false, initialized: true,
      }));
    }, [local(-1), local(0)]);
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".card").first().waitFor();
    // A first visit starts in the browser language.
    assert.equal(await page.locator("html").getAttribute("lang"), "es");
    const profile = () => page.evaluate(() => JSON.parse(localStorage.getItem("riscontro.profile.1")));
    const show = async (scope) => {
      const picker = page.locator(".scope-picker select");
      await picker.focus();
      await picker.selectOption(scope);
    };
    const alerts = page.locator("[role=alert]");
    const status = page.locator(".story-request");
    const inView = (locator) => locator.evaluate((e) => {
      const box = e.getBoundingClientRect();
      return box.top >= 0 && box.bottom <= innerHeight;
    });
    const hold = () => { let done; answer = new Promise((resolve) => { done = resolve; }); return done; };

    // An answer that arrives while another story is open.
    let release = hold();
    await page.locator(".card[data-story='uno']").click();
    await page.locator(".read-article").click();
    await page.getByRole("progressbar", { name: "Preparando lectura" }).waitFor();
    assert.equal((await status.innerText()).trim(), "");
    await page.locator(".story-footer button").last().click();
    await page.waitForURL((url) => url.searchParams.get("story") !== "uno");
    assert.match(await status.innerText(), /Preparando · Noticia uno/);
    assert.ok(await inView(status));
    await status.locator("button").click();
    await page.waitForURL("**/?story=uno");
    assert.equal((await status.innerText()).trim(), "");
    await page.getByRole("progressbar", { name: "Preparando lectura" }).waitFor();
    await page.locator(".story-footer button").last().click();
    await page.waitForURL((url) => url.searchParams.get("story") !== "uno");
    release();
    await status.getByText("Listo · Noticia uno").waitFor();
    assert.ok(await page.locator(".read-article").isEnabled());

    // The logo keeps the answer and asks for no new edition.
    const before = editions;
    await page.locator(".brand").click();
    await page.locator("#collection-title:focus").waitFor();
    assert.equal(new URL(page.url()).search, "");
    await page.locator(".card[data-story='uno']").click();
    await page.getByText("Una respuesta con fuente.").first().waitFor();
    assert.equal(editions, before);
    assert.equal((await status.innerText()).trim(), "");

    // A failure appears once, beside the control that was used.
    failure = "exhausted";
    answer = undefined;
    const composer = page.locator(".ask-question");
    if (!await composer.evaluate((e) => e.open)) await composer.locator("> summary").click();
    await page.locator(".ask textarea").fill("¿Qué cambia?");
    await page.locator(".ask form .primary").scrollIntoViewIfNeeded();
    await page.locator(".ask form .primary").click();
    await alerts.waitFor();
    assert.equal(await alerts.count(), 1);
    assert.ok(await inView(alerts));
    assert.ok(await page.locator(".ask [role=alert]").isVisible());
    // The allowance really is spent: the question form goes, the reason stays.
    budget.spent = 15;
    await page.locator(".ask form .primary").click();
    await page.locator(".ask-question").waitFor({ state: "detached" });
    assert.equal(await alerts.count(), 1);
    assert.ok(await inView(alerts));
    budget.spent = 0;
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".card[data-story='tres']").click();
    failure = "stale";
    offline = true;
    await page.locator(".read-article").click();
    await alerts.waitFor();
    assert.doesNotMatch(await alerts.innerText(), /Recarga/);
    offline = false;
    failure = undefined;
    await alerts.getByRole("button", { name: "Actualizar" }).click();
    await alerts.waitFor({ state: "detached" });

    // An ended follow says so and one tap starts it again.
    await page.locator(".brand").click();
    assert.match(await page.locator(".card[data-story='dos'] .card-status").innerText(), /Seguida hasta el \d/);
    await page.locator(".card[data-story='dos']").click();
    const follow = page.locator(".actions button[aria-pressed]");
    assert.equal(await follow.getAttribute("aria-pressed"), "false");
    await page.locator("#follow-ended").waitFor();
    await follow.click();
    assert.equal(await follow.getAttribute("aria-pressed"), "true");
    assert.equal((await profile()).rules.dos, undefined);

    // The originals of one outlet have dates in the reading language.
    await page.locator(".sources-drawer > summary").click();
    await page.locator(".tabs button").filter({ hasText: "Fuentes" }).click();
    const compare = page.locator(".compare-originals");
    await compare.locator("summary").click();
    await compare.locator("select").first().selectOption("dos-a");
    await compare.locator("select").last().selectOption("dos-b");
    assert.doesNotMatch(await compare.locator("section").first().locator("small").first().innerText(), /\d{4}-\d{2}/);
    const names = await compare.locator("a").evaluateAll((links) => links.map((a) => a.textContent));
    assert.equal(new Set(names).size, 2);
    assert.ok(names.every((name) => name.includes("Se abre en una pestaña nueva")));

    // The short sheet for tres has already been read. Give Updates a
    // real later development to describe to screen readers.
    events[2].version++;
    events[2].sources.push(report("tres-c", "El Senado ratifica el texto"));
    await page.goto(server.resolvedUrls.local[0]);
    await page.locator(".card[data-story='tres']").waitFor();
    const described = (card) => card.evaluate((e) => e.getAttribute("aria-describedby").split(" ")
      .map((id) => document.getElementById(id).textContent).join(" "));
    await show("updates");
    const update = page.locator(".card[data-story='tres']");
    assert.ok((await described(update)).startsWith(await update.locator("b").first().textContent()));
    await show("all");
    if (!await page.locator(".find input").isVisible()) await page.locator(".open-search").click();
    const field = page.locator(".find input");
    await field.fill("cámara");
    await page.locator(".card mark").first().waitFor();
    assert.match(await described(page.locator(".card").first()), /cámara/);

    // Search help: copying says so or selects the text, suggestions show the list.
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.locator(".search-tips").click();
    const copy = page.locator(".search-help code + button");
    await copy.click();
    await copy.filter({ hasText: "Copiado" }).waitFor();
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", { value: undefined, configurable: true }));
    await copy.click();
    assert.deepEqual(await field.evaluate((e) => [e === document.activeElement, e.selectionStart, e.selectionEnd]), [true, 0, 6]);
    await field.fill('origin:"tres');
    assert.equal(await page.locator(".search-help button").filter({ hasText: "tres-a" }).count(), 1);
    await field.fill("origin:tres-a");
    await page.locator(".card").click();
    await field.focus();
    const suggestion = page.locator(".search-help button").filter({ hasText: "tres-a" });
    await suggestion.click();
    await page.locator(".card[data-story='tres']").waitFor();
    assert.equal(await page.locator(".card").count(), 1);
    assert.equal(await field.inputValue(), 'origin:"tres-a"');
    await field.press("Escape");

    // Stories that left the edition can be unfollowed and removed.
    const absent = page.locator(".absent-stories");
    page.on("dialog", (dialog) => dialog.accept());
    await show("following");
    assert.match(await absent.locator("summary").innerText(), /· 2$/);
    await absent.locator("summary").click();
    assert.match(await absent.locator("li").first().innerText(), /20 dic 2026/);
    await absent.locator("> button").click();
    await absent.waitFor({ state: "detached" });
    await page.locator("#collection-title:focus").waitFor();
    assert.deepEqual((await profile()).following.sort(), ["dos", "tres"]);
    assert.equal((await profile()).rules, undefined);
    await show("saved");
    assert.match(await absent.locator("summary").innerText(), /· 3$/);
    assert.equal(await page.getByText("Guarda una noticia para").count(), 0);
    await absent.locator("summary").click();
    assert.match(await absent.locator("li").first().innerText(), /20 dic 2026 · #2/);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await absent.locator("li button").first().click();
    assert.match(await absent.locator("summary").innerText(), /· 2$/);
    assert.equal((await profile()).savedDays["gone-1"], undefined);
    await absent.locator("> button").click();
    await page.getByText("Guarda una noticia para").waitFor();
    assert.deepEqual((await profile()).saved, []);

    // Watched phrases: saving, undoing and mistakes explain themselves in place.
    await show("following");
    const watch = page.locator(".watch-settings");
    const phrase = watch.locator("form input").first();
    for (const word of ["alquiler", "debate", "senado"]) {
      await phrase.fill(word);
      await phrase.press("Enter");
    }
    const rows = watch.locator(".watch-row"), spoken = watch.locator("> [role=status]").last();
    await rows.nth(1).locator("summary").click();
    const options = rows.nth(1).locator(".watch-options");
    const aliases = options.locator("input").last(), save = options.locator("button");
    for (const [text, cause] of [["a1; b1; c1; d1; e1; f1", /cinco alias/], ["Senado; senado", /repetido/], ["x", /2 a 64/]]) {
      await aliases.fill(text);
      assert.match(await options.locator("[role=status]").innerText(), cause);
      assert.equal(await aliases.getAttribute("aria-describedby"), await options.locator("[role=status]").getAttribute("id"));
      assert.ok(await save.isDisabled());
    }
    await aliases.fill("coloquio");
    assert.equal(await options.locator("[role=status]").innerText(), "");
    await options.locator("select").selectOption("EU");
    await save.click();
    await options.locator("button:focus").waitFor();
    assert.equal(await spoken.innerText(), "Opciones guardadas · debate");
    assert.deepEqual((await profile()).watchRules.debate, { aliases: ["coloquio"], country: "EU" });
    await rows.nth(1).locator(".watch-tags button").click();
    const undo = watch.locator(".watch-row + button.prep:focus");
    await undo.waitFor();
    assert.equal(await spoken.innerText(), "Quitado · debate");
    assert.equal(await undo.evaluate((e) => e.nextElementSibling.className), "watch-row");
    await undo.click();
    await rows.nth(1).locator("summary:focus").waitFor();
    assert.deepEqual((await profile()).watch, ["alquiler", "debate", "senado"]);
    assert.deepEqual((await profile()).watchRules.debate, { aliases: ["coloquio"], country: "EU" });
    await rows.nth(2).locator(".watch-tags button").click();
    await watch.locator("button.prep:focus").waitFor();
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
    console.log("passed requests and lists", width);
    await context.close();
  }
  // Coming back, losing the network, and lists that change while reading.
  for (const width of [1280, 390]) {
    const context = await browser.newContext({ viewport: { width, height: 830 }, locale: "en-US" });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.setDefaultTimeout(4000);
    const now = new Date();
    const today = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
    const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
    // The first story of the list is the newest.
    const names = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    const story = (id, i) => ({
      id, country: i === 2 ? "ES" : "IT", date: today, version: 1, title: "Budget vote number " + id, summary: "Parliament votes.",
      topic: i === 2 ? "Culture" : "Politics", topic_key: i === 2 ? "Culture" : "Politics", timeline: [], claims: [], display_lang: "en",
      sources: [{ id: id + "-a", origin: "Desk", outlet: "Desk", lang: "en", title: "Report " + id, date: today, url: "https://example.org/" + id,
        text: "The chamber approves the budget.", published_at: new Date(midnight + (names.length - i) * 1000).toISOString() }],
    });
    const budget = { limit: 15, spent: 0, prepared: 0, automatic: 60, reset: "2026-12-22T00:00:00Z" };
    const edition = { live: true, route: "middle", managed: true, defaultCountries: [], budget, events: names.map(story), social: [],
      sources: { outlets: ["Desk", "Other"], muted: [] }, schedule: null };
    let editions = 0, drop = 0, ask;
    await context.route("**/auth/session", (route) =>
      route.fulfill({ json: { enabled: false, user: null, oidc: false, local: false, signup: false } }));
    await context.route("**/api/v1/**", async (route) => {
      const path = new URL(route.request().url()).pathname.split("/").pop();
      if (path === "edition") {
        editions++;
        return drop-- > 0 ? route.abort() : route.fulfill({ json: edition });
      }
      if (path === "ask") return route.fulfill(ask);
      return route.fulfill({ json: path === "sources" ? edition.sources : null });
    });
    await context.addInitScript(() => {
      const real = Date.now;
      Date.now = () => real() + (window.skipped ?? 0);
    });
    const home = server.resolvedUrls.local[0];
    const card = (id) => page.locator(`.card[data-story='${id}']`);
    const alerts = page.locator("[role=alert]");
    const focused = (locator) => locator.evaluate((e) => e === document.activeElement);
    const profile = () => page.evaluate(() => JSON.parse(localStorage.getItem("riscontro.profile.1")));
    const order = () => page.locator(".card").evaluateAll((nodes) => nodes.map((n) => n.dataset.story));
    const show = (scope) => page.locator(".scope-picker select").selectOption(scope);
    const field = page.locator(".find input");
    const more = page.locator(".open-more");
    const filters = page.locator('.filter > [aria-controls="filter-panel"]');

    // Without a network at the start, the list arrives when the network does.
    drop = 2;
    await page.goto(home);
    await alerts.filter({ hasText: "No connection" }).waitFor();
    assert.equal(editions, 2);
    await page.evaluate(() => window.dispatchEvent(new Event("online")));
    await card("one").waitFor();
    assert.equal(editions, 3);

    // A dropped first request is tried again without a word.
    editions = 0;
    drop = 1;
    await page.goto(home);
    await card("one").waitFor();
    assert.equal(editions, 2);
    assert.equal(await alerts.count(), 0);
    // Today's cards tell the hour. The date is the exact instant.
    const time = card("one").locator("time");
    assert.match(await time.innerText(), /^\d{2}:\d{2} (AM|PM)$/);
    assert.equal(await time.getAttribute("datetime"), edition.events[0].sources[0].published_at);

    // Without a network the message says so, after one more try.
    await more.click();
    const refresh = page.locator(".feed-tools button").last();
    drop = 2;
    await refresh.click();
    await alerts.filter({ hasText: "No connection" }).waitFor();
    assert.equal(editions, 4);
    await refresh.click();
    await alerts.waitFor({ state: "detached" });
    assert.equal(editions, 5);

    // One label, and a pressed state that matches the list.
    const clock = page.getByRole("button", { name: "Chronological order" });
    assert.equal(await clock.getAttribute("aria-pressed"), "false");
    await filters.click();
    await page.locator(".edition-filters select").last().selectOption("newest");
    await more.click();
    assert.equal(await clock.getAttribute("aria-pressed"), "true");
    await clock.click();
    assert.equal(await clock.getAttribute("aria-pressed"), "false");
    assert.equal(await page.getByRole("button", { name: "Edition order" }).count(), 0);

    // Escape closes the open panel and returns to its button.
    for (const toggle of [more, filters]) {
      if (await toggle.getAttribute("aria-expanded") !== "true") await toggle.click();
      await page.keyboard.press("Escape");
      assert.equal(await toggle.getAttribute("aria-expanded"), "false");
      assert.ok(await focused(toggle));
    }
    // The slash is Shift+7 on an Italian keyboard.
    const slash = (target) => target.evaluate((e) => e.dispatchEvent(new KeyboardEvent("keydown",
      { key: "/", code: "Digit7", shiftKey: true, bubbles: true, cancelable: true })));
    await slash(page.locator("body"));
    await page.locator(".find input:focus").waitFor();
    await field.fill("number two");
    await field.press("Escape");
    assert.equal(await field.inputValue(), "");
    const openSearch = page.locator(".open-search");
    assert.equal(await openSearch.getAttribute("aria-expanded"), "true");
    await page.keyboard.press("Escape");
    assert.equal(await openSearch.getAttribute("aria-expanded"), "false");
    assert.ok(await focused(width === 390 ? openSearch : field));

    // An old list is refreshed on return, but never under an open story.
    const comeBack = (minutes) => page.evaluate((m) => {
      window.skipped = m * 60000;
      document.dispatchEvent(new Event("visibilitychange"));
      window.dispatchEvent(new Event("focus"));
    }, minutes);
    let asked = editions;
    await comeBack(5);
    await page.waitForTimeout(100);
    assert.equal(editions, asked);
    // A briefing that is being read aloud is not cut off.
    await page.evaluate(() => Object.defineProperty(speechSynthesis, "speaking", { value: true, configurable: true }));
    await comeBack(20);
    await page.waitForTimeout(100);
    assert.equal(editions, asked);
    await page.evaluate(() => { delete speechSynthesis.speaking; });
    let sent = page.waitForRequest("**/api/v1/edition?**");
    await comeBack(20);
    await sent;
    await page.waitForTimeout(100);
    assert.equal(editions, ++asked);
    await page.evaluate(() => { window.skipped = 0; });
    await card("one").click();
    await comeBack(40);
    await page.waitForTimeout(100);
    assert.equal(editions, asked);
    sent = page.waitForRequest("**/api/v1/edition?**");
    await page.locator(".back").click();
    await sent;
    await page.evaluate(() => { window.skipped = 0; });
    assert.equal(editions, ++asked);

    // A question survives a new version of its story, not another story.
    await card("two").click();
    const question = page.locator("#story-question");
    await page.locator(".ask-question > summary").click();
    await question.fill("What changes / for renters?");
    await slash(question);
    assert.ok(!await focused(field));
    ask = { status: 409, json: { error: "stale" } };
    edition.events[1] = { ...edition.events[1], version: 2 };
    await page.locator(".ask form .primary").click();
    await alerts.waitFor();
    assert.ok(await question.isVisible());
    assert.equal(await question.inputValue(), "What changes / for renters?");
    ask = { status: 503, json: { error: "model_rate_limited" } };
    await page.locator(".ask form .primary").click();
    await alerts.filter({ hasText: "Too many requests" }).waitFor();
    await page.locator(".story-footer button").last().click();
    await page.goBack();
    await page.locator(".ask-question > summary").click();
    assert.equal(await question.inputValue(), "");

    // A saved story offers "Unsave", without a contradictory pressed state.
    await page.locator(".actions button").first().click();
    const unsave = page.getByRole("button", { name: "Unsave" });
    assert.equal(await unsave.getAttribute("aria-pressed"), null);
    // Follow dates are saved once, when they are complete and not past.
    await page.locator(".actions button").nth(1).click();
    await page.locator(".story-more").click();
    await page.locator("details:has(.follow-controls) summary").click();
    const until = page.locator(".follow-controls input[type=date]");
    await until.fill("2099-01-02");
    assert.equal((await profile()).rules.two.until, "2099-01-02");
    await until.fill("2020-01-01");
    await until.blur();
    await alerts.filter({ hasText: "today or a later date" }).waitFor();
    assert.ok(await until.evaluate((e) => document.getElementById(e.getAttribute("aria-describedby")).textContent));
    assert.equal((await profile()).rules.two.until, "2099-01-02");
    await until.fill("");
    await until.blur();
    assert.equal(await until.getAttribute("aria-invalid"), "false");
    assert.equal((await profile()).rules, undefined);
    await page.locator(".actions button").nth(1).click();
    await page.locator(".back").click();

    // Empty lists explain themselves and offer the way out.
    const empty = page.locator(".recovery");
    await show("following");
    assert.match(await empty.innerText(), /Follow a story/);
    await page.locator(".watch-settings input").fill("zebra crossing");
    await page.locator(".watch-settings .primary").click();
    assert.match(await empty.innerText(), /No current story matches what you follow/);
    await page.locator(".watch-tags button").click();
    await show("saved");
    if (!await field.isVisible()) await openSearch.click();
    await field.fill("number three");
    await empty.getByRole("button", { name: "Top stories · 1" }).click();
    // Let the scheduled focus move finish before returning to the search field.
    await page.locator("#collection-title:focus").waitFor();
    assert.deepEqual(await order(), ["three"]);
    assert.equal(await field.inputValue(), "number three");
    await field.press("Escape");
    assert.equal(await field.inputValue(), "");
    await filters.click();
    await page.locator(".edition-filters select").first().selectOption("Politics");
    await page.locator(".regions button").nth(2).click();
    await empty.getByRole("button", { name: "× Spain · 9" }).click();
    assert.equal(await page.locator(".card").count(), 9);
    await page.locator(".edition-filters select").first().selectOption("");

    // Previous navigation completed short stories. Start the focus test
    // with an entirely unread list, retaining the saved stories and follows.
    await page.evaluate(()=>{
      const key="riscontro.profile.1";
      const p=JSON.parse(localStorage.getItem(key));
      localStorage.setItem(key,JSON.stringify({...p,read:{},positions:{}}));
    });
    await page.goto(home);
    await card("one").waitFor();
    await filters.click();

    // Going back lands on the next story when the one just read is gone.
    const read = (id, version = 1) => page.evaluate(([id, version, date]) => {
      const key = "riscontro.profile.1";
      const profile = JSON.parse(localStorage.getItem(key));
      profile.read[id] = { at: Date.now(), version, date, ids: [] };
      const value = JSON.stringify(profile);
      localStorage.setItem(key, value);
      window.dispatchEvent(new StorageEvent("storage", { key, newValue: value }));
    }, [id, version, today]);
    await page.locator(".edition-filters [aria-pressed]").first().click();
    await filters.click();
    const before = await order();
    assert.equal(before.length, 10);
    await card(before[5]).click();
    await read(before[5], before[5] === "two" ? 2 : 1);
    await page.locator(".back").click();
    await page.waitForURL((url) => !url.searchParams.has("story"));
    await page.waitForFunction((id) => document.activeElement?.dataset.story === id, before[6]);
    assert.equal(await card(before[5]).count(), 0);

    // Erasing the history also forgets it in the current order.
    await page.goto(home);
    await card(before[5]).waitFor();
    assert.equal((await order()).at(-1), before[5]);
    await page.locator(".budget-open").click();
    page.once("dialog", (dialog) => dialog.accept());
    await page.locator(".settings-menu button").filter({ hasText: "Privacy" }).click();
    await page.getByRole("button", { name: "Clear history" }).click();
    await page.keyboard.press("Escape");
    await page.waitForFunction((id) => [...document.querySelectorAll(".card")].at(-1).dataset.story !== id, before[5]);

    // The members of an event replace each other in the list.
    const events = edition.events;
    const member = (i, step, rank) => ({ ...story(names[i], i), id: "vote-" + step, title: "The vote enters its phase " + step,
      episode: { key: "vote", step, rank } });
    edition.events = [...events.slice(0, 4), member(4, "opening", 1), member(5, "result", 2), ...events.slice(6)];
    await page.reload();
    const event = page.locator("[data-episode=vote]");
    await event.waitFor();
    const lead = await event.getAttribute("data-story");
    const revised = edition.events.find((e) => e.id === (lead === "vote-result" ? "vote-opening" : "vote-result"));
    await event.click();
    await page.locator(".read-state .read-check").waitFor();
    assert.equal((await profile()).read[revised.id]?.version, revised.version);
    await read(revised.id, 0);
    await page.locator(".back").click();
    await page.waitForFunction((id) => document.activeElement?.dataset.story === id, revised.id);
    edition.events = events;

    // Long compounds break at syllables, inside the page.
    edition.events = [{ ...events[0], display_lang: "de", title: "Bundesverfassungsgerichtspräsident spricht über Verfassungsgerichtsbarkeit" }];
    await page.setViewportSize({ width: 360, height: 830 });
    await page.goto(home);
    await page.locator(".card").click();
    const title = page.locator("#story-title");
    assert.equal(await title.evaluate((e) => getComputedStyle(e).hyphens), "auto");
    assert.ok(await title.evaluate((e) => e.scrollWidth <= e.clientWidth && document.documentElement.scrollWidth <= innerWidth));
    edition.events = events;
    await page.setViewportSize({ width, height: 830 });

    // Muting an outlet reloads the list, with the usual second try.
    await page.goto(home);
    await more.click();
    await page.locator(".source-settings").click();
    await page.locator(".outlets input[type=checkbox]").last().uncheck();
    asked = editions;
    drop = 1;
    await page.locator(".outlets .primary").click();
    await page.locator(".outlets").waitFor({ state: "detached" });
    await card("one").waitFor();
    assert.equal(editions, asked + 2);

    // Two tabs without an account keep what the other one saved.
    await page.goto(home);
    const second = await context.newPage();
    second.setDefaultTimeout(4000);
    await second.goto(home);
    await second.locator(".card[data-story='four']").click();
    await page.bringToFront();
    await card("three").click();
    await page.locator(".actions button").first().click();
    await second.locator(".actions button").first().click();
    assert.deepEqual((await profile()).saved.sort(), ["four", "three", "two"]);
    await page.locator(".actions button").first().click();
    await second.locator(".actions button").nth(1).click();
    assert.deepEqual((await profile()).saved.sort(), ["four", "two"]);
    assert.deepEqual((await profile()).following, ["four"]);
    await second.close();

    // A browser that cannot store anything says so, until it can.
    const notice = page.getByText("cannot store your saves");
    assert.equal(await notice.count(), 0);
    await page.evaluate(() => {
      window.write = Storage.prototype.setItem;
      Storage.prototype.setItem = () => { throw new DOMException("full", "QuotaExceededError"); };
    });
    await page.locator(".actions button").first().click();
    await notice.waitFor();
    assert.equal(await notice.count(), 1);
    await page.evaluate(() => { Storage.prototype.setItem = window.write; });
    await page.locator(".actions button").first().click();
    await notice.waitFor({ state: "detached" });
    assert.deepEqual(errors, []);

    // A record that cannot be drawn leaves a way back.
    edition.events = [{ ...events[0], sources: null }];
    await page.goto(home + "?story=one");
    await page.getByText("This page could not be shown").waitFor();
    assert.ok(await page.getByRole("button", { name: "Refresh" }).isVisible());
    edition.events = events;
    await page.getByRole("link", { name: "Back to stories" }).click();
    await card("one").waitFor();
    assert.equal(new URL(page.url()).search, "");
    console.log("passed returning readers", width);
    await context.close();
  }
  // Listening: the queue, its times, and what a device remembers.
  // The second pass has a browser whose default text size is 24 pixels.
  for (const size of [16, 24]) {
    const large = await chromium.launch({
      channel: process.env.CHROME_CHANNEL || "chrome",
      args: ["--blink-settings=defaultFontSize=" + size],
    });
    try {
      const page = await large.newPage({ viewport: { width: 390, height: 830 }, locale: "en-US" });
      const errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      page.setDefaultTimeout(4000);
      const day = new Date().toISOString().slice(0, 10);
      const long = (id, i, words = 20) => ({
        id, country: "IT", date: day, version: 1, title: "Budget vote number " + id, topic: "Politics", topic_key: "Politics",
        summary: ["First", "Second", "Third"].map((n) => n + " part of " + id + " " + "word ".repeat(words).trim() + ".").join(" "),
        timeline: [], claims: [], display_lang: "en",
        sources: [{ id: id + "-a", origin: "Desk", outlet: "Desk", lang: "en", title: "Report " + id, text: "", date: day,
          url: "https://example.org/" + id, published_at: new Date(Date.now() - (i + 1) * 60000).toISOString() }],
      });
      const budget = { limit: 15, spent: 0, prepared: 0, automatic: 60, reset: "2026-12-22T00:00:00Z" };
      const edition = { live: true, route: "middle", managed: true, defaultCountries: [], budget, social: [], schedule: null,
        sources: { outlets: ["Desk"], muted: [] }, events: ["one", "two", "three"].map((id, i) => long(id, i)) };
      await page.route("**/auth/session", (route) =>
        route.fulfill({ json: { enabled: false, user: null, oidc: false, local: false, signup: false } }));
      await page.route("**/api/v1/**", (route) =>
        route.fulfill({ json: route.request().url().includes("/edition") ? edition : null }));
      await page.addInitScript(() => {
        const real = Date.now;
        Date.now = () => real() + (window.skipped ?? 0);
        const voices = ["a", "b"].map((voiceURI) => ({ lang: "en-US", localService: true, voiceURI, name: voiceURI }));
        window.spoken = [];
        Object.defineProperty(window, "speechSynthesis", { value: Object.assign(new EventTarget(), {
          getVoices: () => voices, cancel: () => {}, speak: (item) => window.spoken.push(item) }) });
        Object.defineProperty(window, "SpeechSynthesisUtterance", { value: class { constructor(text) { this.text = text; } } });
      });
      const listen = page.locator(".listen");
      const toggle = listen.locator(":scope > button").first();
      const stop = listen.locator(":scope > button").last();
      const speed = listen.locator(":scope > select");
      const limit = listen.locator('select:has(option[value="0"]):not(:has(option[value="60"]))');
      const sleep = listen.locator('select:has(option[value="60"])');
      const at = (title, part) => page.waitForFunction(([title, part]) =>
        document.querySelector(".listen li[aria-current=step] summary span")?.textContent === title &&
        document.querySelector(".listen progress").value === part, [title, part]);
      const spoken = () => page.evaluate(() => window.spoken.length);
      const finish = async () => {
        const before = await spoken();
        await page.evaluate(() => window.spoken.at(-1).onend());
        await page.waitForFunction((n) => window.spoken.length > n, before);
      };
      const seconds = (text) => { const [, m, s] = /≈? ?(\d+):(\d\d)/.exec(text); return m * 60 + +s; };
      const open = async () => {
        await page.goto(server.resolvedUrls.local[0]);
        await page.locator(".card").first().waitFor();
        await page.locator(".scope-picker select").selectOption("briefing");
        await page.getByRole("button", { name: "20 min", exact: true }).click();
        await toggle.waitFor();
        await listen.locator(":scope > details > summary").click();
      };
      const fits = async () => assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "overflow at " + size);
      await open();
      assert.equal(await page.locator("small").first().evaluate((e) => getComputedStyle(e).fontSize), size * .75 + "px");
      await fits();

      // The total is the sum of the stories that are left.
      const rows = await listen.locator("li summary small").allInnerTexts();
      const total = listen.locator(":scope > small").filter({ hasText: "≈" });
      assert.equal(seconds(await total.innerText()), rows.reduce((sum, row) => sum + seconds(row), 0));

      // Stopping in the second story and listening again goes on from there.
      await listen.locator("li").nth(1).locator("summary").click();
      await listen.locator("li").nth(1).locator("button").first().click();
      const title = await listen.locator("li[aria-current=step] summary span").innerText();
      await finish();
      await finish();
      await at(title, 3);
      await stop.click();
      await toggle.click();
      await at(title, 3);

      // Another speed keeps the place, even when more stories fit the limit.
      await stop.click();
      edition.events = [0, 1, 2].map((i) => long("n" + i, i, 100));
      await open();
      await limit.selectOption("5");
      assert.equal(await listen.locator("li").count(), 2);
      await listen.locator("li").nth(1).locator("summary").click();
      await listen.locator("li").nth(1).locator("button").first().click();
      await finish();
      await at("Budget vote number n1", 2);
      await toggle.click();
      await speed.selectOption("2");
      await page.waitForFunction(() => document.querySelector(".listen > select").value === "2");
      await page.waitForTimeout(100);
      await at("Budget vote number n1", 2);
      assert.equal(await listen.locator("li").count(), 2);
      await toggle.click();
      assert.equal(await page.evaluate(() => window.spoken.at(-1).rate), 2);
      await at("Budget vote number n1", 2);
      await stop.click();
      await page.waitForFunction(() => document.querySelectorAll(".voice-queue > li").length === 3);

      // A sleep timer that ran out while nothing played does not end the next listening.
      await sleep.selectOption("5");
      await toggle.click();
      await stop.click();
      await page.evaluate(() => { window.skipped = 6 * 60000; });
      await toggle.click();
      assert.equal(await sleep.inputValue(), "0");
      await finish();
      await sleep.selectOption("5");
      const heard = await spoken();
      await page.evaluate(() => { window.skipped = 12 * 60000; window.spoken.at(-1).onend(); });
      await page.waitForFunction(() => document.querySelector('.listen select:has(option[value="60"])').value === "0");
      assert.equal(await spoken(), heard);
      await stop.click();

      // Voice and speed survive a story and a reload. Damaged values do not matter.
      await listen.locator(".voice-choice select").selectOption("b");
      await page.locator(".front-grid button").first().click();
      await page.locator(".back").click();
      await toggle.waitFor();
      assert.equal(await speed.inputValue(), "2");
      await open();
      assert.equal(await listen.locator(".voice-choice select").inputValue(), "b");
      assert.equal(await speed.inputValue(), "2");
      await page.evaluate(() => localStorage.setItem("riscontro.listen.options.1", "{"));

      // A first story above the limit is not a missing voice.
      edition.events = [long("n0", 0, 400)];
      await open();
      assert.equal(await speed.inputValue(), "1");
      await limit.selectOption("5");
      await listen.getByText("No complete story fits this limit.").waitFor();
      await stop.click();
      assert.equal(await listen.locator("li").count(), 1);
      await fits();
      await page.locator(".front-grid button").first().click();
      await page.locator("#story-title").waitFor();
      await fits();
      assert.deepEqual(errors, []);
      console.log("passed listening with text at", size);
    } finally {
      await large.close();
    }
  }
} finally {
  await browser?.close();
  server.httpServer.close();
}
