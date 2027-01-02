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
      summary: "Reporting from the city desk.", country: "IT", timeline: [], claims: [],
      insight: { impact: "policy", check: {
        revision: 2, status: "unknown", fact: title, checked_at: date, proofs: [],
      } },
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
    if (path.endsWith("/ask") || path.endsWith("/research") || path.endsWith("/search")) errors.push("Explore made an AI request");
    return r.fulfill({ json: path.endsWith("/edition") ? edition : edition.budget });
  });
  try {
    await page.goto(home);
    await page.locator(".card").first().waitFor();
    const cards = page.locator(".card");
    assert.equal(await cards.count(), 5);
    assert.equal(await page.locator("article").count(), 0);
    const selection = await cards.evaluateAll(rows => rows.map(row => row.dataset.story));
    assert.equal(await page.getByRole("button",{name:/Read the edition|Quiet reading/}).count(),0);
    // Finish the five stories with the ordinary reader.
    await cards.first().click();
    for (const [i,id] of selection.entries()) {
      await page.locator("#story-title:focus").waitFor();
      await page.waitForFunction(id=>JSON.parse(localStorage.getItem("riscontro.profile.1")??"{}").read?.[id], id);
      if (i < selection.length-1) await page.locator(".story-footer .next-story").click();
    }
    await page.locator(".reading-bar .back").click();
    await page.getByText("You’re caught up", {exact:true}).waitFor();
    assert.deepEqual(await cards.evaluateAll(rows => rows.map(row => row.dataset.story)), selection);
    assert.equal(await page.locator(".card[data-finished=true]").count(), 5);
    await page.getByRole("button", {name: /All stories/}).click();
    await page.locator("#card-5:focus").waitFor();
    assert.equal(await cards.count(), 6);
    await cards.last().click();
    await page.locator(".reading-bar .back").click();
    await page.locator("#card-5:focus").waitFor();
    await page.locator("[data-section=all]").click();
    assert.equal(await cards.count(), 5);
    await page.locator("[data-section=explore]").click();
    const tree = page.locator(".network");
    await tree.waitFor();
    assert.equal(await tree.locator(".network-news button").count(),1);
    await page.getByRole("button",{name:"Next event"}).click();
    const selected = await page.locator("#map-event").inputValue();
    const step = tree.locator("#network-center");
    const id = await step.getAttribute("data-story");
    await tree.locator(".network-news button").click();
    assert.equal(await tree.locator("#network-proof a").getAttribute("href"),"https://example.org/"+id);
    await step.press("Enter");
    await page.locator("#story-title:focus").waitFor();
    await page.locator(".reading-bar .back").click();
    await tree.locator("#network-center:focus").waitFor();
    assert.equal(await page.locator("#map-event").inputValue(),selected);
    await page.getByRole("button",{name:"Browse by topic"}).click();
    const nodes = page.locator(".map-node"), stories = page.locator(".map-story,.map-results .folio-headline");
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
    assert.equal(await page.locator(".map-header select").count(),0);
    assert.equal(await stories.count(), 1);
    await page.getByRole("button", { name: "Back to Economy" }).click();
    assert.equal(await stories.count(), 5);
    await nodes.filter({ hasText: "Energy" }).click();
    await page.locator(".map-caption button").click();
    assert.equal(await stories.count(), 2);
    await page.locator("#map-topic").selectOption("");
    const days=page.locator(".map-day");
    assert.deepEqual(await days.evaluateAll(rows=>rows.map(r=>r.dateTime)),[today,prior]);
    assert.match(await page.locator(".map-group").last().innerText(),/Water/);
    // Let the picker finish restoring keyboard focus before simulating a scroll.
    await page.locator("#map-topic:focus").waitFor();
    await page.setViewportSize({width:360,height:320});
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
    await stories.nth(2).evaluate(row=>row.scrollIntoView({block:"start",behavior:"instant"}));
    assert.ok(Math.abs((await days.first().boundingBox()).y)<1);
    await page.setViewportSize({width:360,height:800});
    // The automatic edition opens its own visible connections. A detour
    // through related reading must preserve the pair and keyboard focus.
    edition.editorial = {
      day: today,
      items: events.slice(0, 3).map(({ id }, i) => ({
        lead: id, members: [id],
        ...(i === 2 ? { related: { from: id, to: events[3].id, topic: "School transport", explanation: "Schools share <bus> routes." } } : {}),
      })),
      connections: [{ from: events[0].id, to: events[1].id, topic: "City budget", from_source:"report-0", to_source:"report-1", explanation: "Two proposals for city spending." }],
    };
    // A second report belongs inside its event. Inspecting it must not
    // start a reading session or expand the separate topic connection.
    events[0].insight.check.gap = "partial";
    events[0].sources.push({...events[0].sources[0], id:"other-report", outlet:"Town Post",
      title:"A second account", url:"https://example.org/other"});
    // Both preferences predate the short edition and can persist on upgrades.
    // Today must still match Explore without deleting either preference.
    for (const chronological of [true, false]) {
      await page.evaluate(chronological => {
        localStorage.setItem("riscontro.profile.1", JSON.stringify({chronological, initialized: true}));
        localStorage.setItem("riscontro.multiple.first", chronological ? "off" : "on");
      }, chronological);
      await page.reload();
      await page.locator(".front-page .edition-date").waitFor();
      const ids = () => cards.evaluateAll(rows => rows.map(row => row.dataset.story));
      const leads = edition.editorial.items.map(item => item.lead);
      assert.deepEqual(await ids(), leads);
      const reports = page.locator(".folio-reports");
      const progress = await page.locator(".edition-progress").first().innerText();
      await reports.locator("summary").focus();
      await page.keyboard.press("Enter");
      assert.equal(await reports.locator("a:visible").count(),2);
      assert.equal(await reports.getByText("A second account").isVisible(),true);
      assert.equal(await page.locator(".folio-bridge, #story-title:visible").count(),0);
      assert.equal(await page.locator(".edition-progress").first().innerText(),progress);
      await page.keyboard.press("Space");
      assert.equal(await reports.locator("a:visible").count(),0);
      const menuTrigger = page.locator(".folio-nav button[aria-haspopup=dialog]");
      const scroll = await page.evaluate(()=>window.scrollY);
      await menuTrigger.click();
      const menu = page.getByRole("dialog",{name:"More"});
      await menu.getByRole("button",{name:"Settings"}).waitFor();
      assert.equal(await menu.getByRole("button",{name:/Read the edition|Quiet reading/}).count(),0);
      assert.equal(await menu.locator(".destinations,.scope-picker,.folio-nav").count(),0);
      await page.keyboard.press("Escape");
      await page.locator(".folio-nav button[aria-haspopup=dialog]:focus").waitFor();
      assert.equal(await page.evaluate(()=>window.scrollY),scroll);
      await menuTrigger.click();
      await menu.getByRole("button",{name:"Close",exact:true}).click();
      assert.ok(await menuTrigger.evaluate(b=>document.activeElement===b));
      assert.equal(await page.evaluate(()=>window.scrollY),scroll);
      assert.equal(await page.locator(".folio-shield").count(), 3);
      await page.locator(".folio-shield").first().click();
      const sheet=page.getByRole("dialog",{name:/Reliability · Partial evidence/});
      await sheet.getByText(/Source reports/).waitFor();
      assert.match(await sheet.innerText(),/With excerpts · 1/);
      assert.match(await sheet.innerText(),/Reporting origins · 1/);
      assert.equal(await sheet.evaluate(el=>el.scrollWidth<=el.clientWidth),true);
      await page.keyboard.press("Escape");
      await page.locator(".folio-shield:focus").waitFor();
      const shield=page.locator(".folio-shield").first();
      await shield.click();
      const atStory=await page.evaluate(()=>window.scrollY);
      await sheet.getByRole("button",{name:"Close",exact:true}).click();
      assert.ok(await shield.evaluate(b=>document.activeElement===b));
      assert.equal(await page.evaluate(()=>window.scrollY),atStory);
      const joint=page.getByRole("button",{name:/What connects these stories · City budget/});
      await joint.press("Enter");
      await page.locator("#collection-title:focus").waitFor();
      assert.equal(await page.locator("#network-center").getAttribute("data-story"),leads[0]);
      assert.equal(await page.locator("#network-proof a").count(),2);
      await page.goBack();
      await page.locator(".folio-joint:focus").waitFor();
      assert.equal(await page.locator(".edition-progress").first().innerText(),progress);
      assert.deepEqual(await ids(), leads);
      await page.getByRole("button", {name: /All stories/}).click();
      await page.locator("#card-0:focus").waitFor();
      assert.equal(await cards.count(), events.length);
      assert.equal(await page.locator(".folio-headline").count(),events.length);
      assert.equal(await page.locator(".folio-day time").count(),2);
      assert.equal(await page.locator(".folio-day time").last().getAttribute("datetime"),prior);
      assert.equal(await page.locator("article:visible,.reader-list:visible,.destinations:visible").count(),0);
      await cards.last().click();
      await page.locator(".folio-detail #story-title:focus").waitFor();
      await page.locator(".reading-bar .back").click();
      await page.locator(".folio-headline:focus").waitFor();
      await menuTrigger.click();
      await menu.getByRole("button",{name:"Edition tools"}).click();
      const clock = page.getByRole("button", {name:"Chronological order"});
      assert.equal(await clock.getAttribute("aria-pressed"), String(chronological));
      await page.locator("[data-section=all]").click();
      assert.deepEqual(await ids(), leads);
      assert.equal(await page.evaluate(() => localStorage.getItem("riscontro.multiple.first")), chronological ? "off" : "on");
    }
    await cards.first().click();
    await page.locator("#story-title:focus").waitFor();
    const sources = page.locator(".folio-info .sources-drawer > summary");
    assert.equal(await page.locator(".sources-drawer").count(), 1);
    assert.equal(await sources.innerText(), "Sources · 2");
    await sources.press("Enter");
    await page.locator("#story-panel").getByText("A second account", {exact:true}).first().waitFor();
    assert.equal(await page.locator("#story-panel .compact-report").count(), 2);
    await sources.press("Space");
    assert.equal(await page.locator(".sources-drawer[open]").count(), 0);
    assert.equal(await page.locator(".one-fallback > summary:visible").count(), 1);
    assert.equal(await page.locator(".question-list:visible").count(), 0);
    await page.locator(".story-more").press("Enter");
    await page.locator("#story-tools .question-list").waitFor();
    assert.equal(await page.getByRole("button",{name:"Quiet reading"}).count(),0);
    // An empty search must not expand the originals above its own result.
    await page.route("**/api/v1/research", route => route.fulfill({ json: null }));
    await page.locator(".one-fallback > summary").press("Enter");
    await page.locator(".one-fallback [role=status]").filter({hasText:"No matching public coverage"}).waitFor();
    assert.equal(await page.locator(".sources-drawer[open]").count(), 0);
    await page.route("**/api/v1/research", route => route.fulfill({ json: {
      ...events[1],id:"research-public",insufficient:true,
    } }));
    await page.locator(".one-fallback > button.prep").press("Enter");
    await page.locator(".back-research:focus").waitFor();
    await page.keyboard.press("Enter");
    await page.locator("#story-title:focus").waitFor();
    await page.locator(".folio-references .sources-drawer").waitFor();
    assert.equal(await page.locator(".coverage-preview").count(),0);
    await page.goto(home);
    await page.locator("[data-section=explore]").click();
    const proof=tree.locator("#network-proof");
    const relation=tree.locator(".network-edge");
    await relation.waitFor();
    assert.ok(await proof.isHidden());
    const pin=await tree.locator("#network-center").boundingBox();
    await page.mouse.move(pin.x+pin.width/2,pin.y+15);
    await page.mouse.down();
    await page.mouse.move(pin.x+pin.width/2+55,pin.y+15,{steps:5});
    await page.mouse.up();
    await tree.locator(".network-reset").click();
    await tree.locator("#network-center:focus").waitFor();
    await relation.press("Enter");
    await proof.waitFor();
    await page.keyboard.press("Escape");
    assert.ok(await proof.isHidden());
    assert.ok(await relation.evaluate(el=>document.activeElement===el));
    await relation.click();
    assert.deepEqual(await proof.locator("a").evaluateAll(all=>all.map(a=>a.href)),["https://example.org/report-0","https://example.org/report-1"]);
    await tree.locator(".network-news button").last().press("Enter");
    assert.equal(await proof.locator("a").getAttribute("href"),"https://example.org/other");
    await tree.locator(".network-edge").click();
    assert.match(await proof.innerText(),/Two proposals for city spending/);
    await tree.locator(".network-event").press("Enter");
    await tree.locator("#network-center:focus").waitFor();
    assert.equal(await page.locator("#map-event").inputValue(),"s:report-1");
    assert.deepEqual(await proof.locator("a").evaluateAll(all=>all.map(a=>a.href)),["https://example.org/report-1","https://example.org/report-0"]);
    await tree.locator(".network-return").click();
    assert.equal(await page.locator("#map-event").inputValue(),"s:report-0");
    await page.locator("#map-event").selectOption("s:report-2");
    await tree.locator(".network-edge").first().click();
    assert.match(await proof.innerText(),/Schools share <bus> routes/);
    assert.equal(await proof.locator("bus").count(),0);
    await page.setViewportSize({width:320,height:780});
    assert.ok(await tree.evaluate(el=>el.scrollWidth<=el.clientWidth));
    await page.setViewportSize({width:360,height:800});
    await page.getByRole("button",{name:"Connections",exact:true}).click();
    await page.locator(".map-pager").waitFor();
    assert.equal(await nodes.count(),0);
    assert.match(await page.locator("#map-results-title").innerText(),/City budget/);
    assert.match(await proof.innerText(),/Two proposals for city spending/);
    assert.equal(await page.locator(".map-pager span").textContent(),"1 / 2");
    assert.equal(await tree.locator("#network-center").getAttribute("data-story"),"report-0");
    assert.equal(await page.locator(".map-day").getAttribute("datetime"), today);
    const next=page.getByRole("button",{name:"Next connection"});
    await next.press("Enter");
    await page.locator(".map-pager button:focus").waitFor();
    assert.equal(await page.locator(".map-pager span").textContent(),"2 / 2");
    assert.match(await proof.innerText(),/Schools share <bus> routes/);
    assert.equal(await proof.locator("bus").count(),0);
    assert.equal(await proof.locator("a").count(),2);
    await tree.locator("#network-center").click();
    await page.locator("#story-title:focus").waitFor();
    assert.equal(await page.locator("#story-title").textContent(), events[2].title);
    assert.equal(await page.locator(".story-footer .next-story").count(),0);
    assert.match(await page.locator(".topic-links").innerText(),/Local news on Transport/);
    await page.locator(".reading-bar .back").click();
    await page.locator("#network-center:focus").waitFor();
    assert.match(await page.locator("#map-results-title").innerText(), /School transport/);
    assert.equal(await page.locator("#network-center").getAttribute("data-story"),"report-2");
    await page.getByRole("button",{name:"Previous connection"}).press("Space");
    assert.equal(await page.locator(".map-pager span").textContent(),"1 / 2");
    await page.locator("#map-topic").selectOption("");
    assert.equal(await stories.count(), events.length);
    // A linked item outside the edition has the same one-step entry.
    await page.locator("[data-section=all]").click();
    const extra = page.getByRole("button",{name:"Related · School transport"});
    await extra.press("Enter");
    await page.locator("#collection-title:focus").waitFor();
    assert.equal(await page.locator("#network-center").getAttribute("data-story"),"report-2");
    await page.goBack();
    await page.locator(".folio-joint:focus").waitFor();
    assert.ok(await extra.evaluate(button=>document.activeElement===button));
    // A single topic leads directly to its stories with no inert node.
    delete edition.editorial.items[2].related;
    await page.goto(home);
    await page.locator("[data-section=explore]").click();
    await page.getByRole("button",{name:"Connections",exact:true}).click();
    await page.locator(".map-caption #map-topic").waitFor();
    assert.equal(await nodes.count(),0);
    assert.equal(await proof.locator("a").count(),2);
    assert.match(await page.locator("#map-results-title").innerText(),/City budget/);
    await page.locator("#map-topic").selectOption("");
    assert.equal(await stories.count(),events.length);
    // A cached connection without evidence must not displace the
    // comparison of original headlines or add an orange link.
    delete edition.editorial.connections[0].explanation;
    await page.goto(home);
    await page.locator(".folio-headline").first().waitFor();
    assert.equal(await page.locator(".folio-joint").count(),0);
    await page.locator("[data-section=explore]").click();
    await page.getByRole("button",{name:"Connections",exact:true}).click();
    await page.locator(".map-unlinked").waitFor();
    assert.deepEqual(await stories.evaluateAll(items=>items.map(s=>s.dataset.story)),["report-0"]);
    edition.editorial.connections=[];
    await page.goto(home);
    await page.locator("[data-section=explore]").click();
    await page.getByRole("button",{name:"Connections",exact:true}).click();
    await page.locator(".map-unlinked").waitFor();
    assert.equal(await page.locator(".map-node,.map-pager,.map-explanation").count(),0);
    assert.deepEqual(await stories.evaluateAll(items=>items.map(s=>s.dataset.story)),["report-0"]);
    assert.deepEqual(await stories.locator(".map-coverage small").allTextContents(),["City Times","Town Post"]);
    const second = events[0].sources.pop();
    await page.goto(home);
    await page.locator("[data-section=explore]").click();
    await page.getByRole("button",{name:"Connections",exact:true}).click();
    await page.locator(".map-unlinked").waitFor();
    assert.equal(await stories.count(),0);
    await page.getByRole("button",{name:"Browse by topic"}).press("Enter");
    await page.locator("#map-topic").selectOption("@edition");
    await page.locator("#collection-title:focus").waitFor();
    await page.getByRole("button",{name:"Browse by topic"}).press("Enter");
    await page.locator("#map-topic:focus").waitFor();
    events[0].sources.push(second);
    await page.locator("#map-topic:focus").waitFor();
    assert.equal(await stories.count(),events.length);
    // The second bridge shares a label with the first. Its endpoints,
    // explanation and return focus must survive the round trip.
    edition.editorial.items.push({lead:"report-3",members:["report-3"]});
    edition.editorial.items[2].members.push("report-5");
    Object.assign(events[5].sources[0], {origin:"Another desk",outlet:"Town Post"});
    edition.editorial.connections=[
      {from:"report-0",to:"report-1",topic:"City budget",explanation:"Two proposals for city spending."},
      {from:"report-2",to:"report-3",topic:"City budget",explanation:"Bus funding for schools."},
    ];
    await page.evaluate(()=>localStorage.setItem("riscontro.profile.1",JSON.stringify({paused:true,initialized:true})));
    await page.goto(home);
    await page.locator(".folio-entry").filter({has:page.locator('[data-story="report-2"]')})
      .locator(".folio-joint").press("Enter");
    assert.equal(await page.locator(".folio-bridge button").count(),0);
    await page.locator("#collection-title:focus").waitFor();
    assert.match(await page.locator("#network-proof").innerText(),/Bus funding for schools/);
    await page.locator("#network-center").press("Enter");
    await page.locator("#story-title:focus").waitFor();
    // A one-source lead is not a one-source event. Keep its claim evidence separate.
    assert.equal(await page.locator(".byline .signal").count(),0);
    assert.equal(await page.locator(".folio-info .sources-drawer > summary").innerText(),"Sources · 2");
    await page.goBack();
    await page.locator("#network-center:focus").waitFor();
    assert.match(await page.locator("#network-proof").innerText(),/Bus funding for schools/);
    // A previous day can cross a loading boundary. Keep a single divider,
    // the same reader and the position in the archive when switching tabs.
    const extraRows=Array.from({length:48},(_,i)=>{
      const id="older-"+i;
      return {...events[4],id,title:"Water update "+i,sources:[{...events[4].sources[0],id}]};
    });
    events.push(...extraRows);
    await page.goto(home);
    await page.getByRole("button",{name:/All stories/}).click();
    const pinnedDay = () => page.locator(".folio-day").evaluateAll(headings =>
      headings.filter(h=>Math.abs(h.getBoundingClientRect().top)<1).map(h=>h.querySelector("time").dateTime));
    await page.locator("#card-2").evaluate(el=>el.scrollIntoView({block:"start",behavior:"instant"}));
    assert.deepEqual(await pinnedDay(), [today]);
    await page.locator("#card-39").scrollIntoViewIfNeeded();
    await page.locator("#card-52").waitFor();
    assert.equal(await page.locator(".folio-day").count(),2);
    assert.deepEqual(await pinnedDay(), [prior]);
    await page.locator("#card-51").click();
    await page.locator(".folio-detail #story-title:focus").waitFor();
    await page.locator(".reading-bar .back").click();
    await page.locator("#card-51:focus").waitFor();
    assert.deepEqual(await pinnedDay(), [prior]);
    await page.locator("[data-section=explore]").click();
    await page.locator("#network-center").waitFor();
    await page.locator("[data-section=all]").click();
    await page.waitForFunction(()=> {
      const row=document.getElementById("card-51")?.getBoundingClientRect();
      return row && row.bottom>0 && row.top<innerHeight;
    });
    assert.deepEqual(await pinnedDay(), [prior]);
    await page.locator("#card-2").evaluate(el=>el.scrollIntoView({block:"start",behavior:"instant"}));
    assert.deepEqual(await pinnedDay(), [today]);
    await page.locator("[data-section=all]").click();
    await page.locator(".edition-end").waitFor();

    // Finishing the short selection needs no extra tap and never marks the archive read.
    edition.editorial = {day:today,items:events.slice(0,2).map(({id})=>({lead:id,members:[id]})),connections:[]};
    await page.evaluate(()=>localStorage.setItem("riscontro.profile.1",JSON.stringify({initialized:true})));
    await page.goto(home);
    await page.locator("#card-0").click();
    await page.locator(".folio-next").waitFor();
    await page.locator('.edition-progress').first().waitFor({state:"hidden"});
    await page.waitForFunction(()=>Object.keys(JSON.parse(localStorage.getItem("riscontro.profile.1")).read??{}).length===1);
    await page.locator(".reading-bar .back").click();
    await page.locator(".edition-progress").getByText("1 of 2 read").waitFor();
    assert.equal(await page.locator("#edition-complete").count(),0);
    await page.locator('.folio-headline[data-finished="false"]').click();
    await page.locator(".folio-caught").waitFor();
    await page.locator(".reading-bar .back").click();
    const completion = page.locator("#edition-complete:focus");
    await completion.waitFor();
    assert.match(await completion.innerText(),/You’re caught up/);
    await page.getByRole("button",{name:"Back to the edition"}).click();
    await page.locator("#card-0:focus").waitFor();
    await page.locator("#card-0").click();
    await page.getByRole("button",{name:"Finish edition"}).click();
    await completion.waitFor();
    await page.getByRole("button",{name:/All stories/}).click();
    await page.locator("#card-0:focus").waitFor();
    assert.equal(await page.locator("#edition-complete").count(),0);
    assert.equal(await page.locator('.folio-headline[data-finished="true"]').count(),2);
    // A cited background story outside the selection is still reachable.
    const [lead,,earlier] = events;
    lead.timeline=[earlier.id];
    earlier.timeline=[lead.id];
    lead.links=[{id:earlier.id,source:lead.sources[0].id,reason:"coverage",kind:"background"}];
    earlier.links=[{id:lead.id,source:earlier.sources[0].id,reason:"coverage",kind:"follow-up"}];
    await page.evaluate(()=>localStorage.setItem("riscontro.profile.1",JSON.stringify({initialized:true})));
    await page.goto(home);
    const branch=page.locator('.folio-entry[data-linked=branch] .folio-joint');
    await branch.waitFor();
    assert.equal(await branch.innerText(),"Related coverage · 1");
    assert.equal(await page.locator(".folio-headline").count(),2);
    await branch.click();
    await page.locator("#network-proof:visible").waitFor();
    assert.deepEqual(await page.locator("#network-proof a").evaluateAll(all=>all.map(a=>a.href)),
      [lead.sources[0].url,earlier.sources[0].url]);
    await page.goBack();
    await page.locator(".folio-joint:focus").waitFor();
    await page.locator("#card-0").click();
    await page.locator(".reader-links > button").click();
    assert.equal(await page.locator(".reader-links .network-citation").count(),2);
    assert.match(await page.locator("#network-proof").innerText(),/City Times provides background for this story/);
    await page.getByRole("button",{name:/Back to reading/}).click();
    await page.locator(".reader-links > button:focus").waitFor();
    assert.equal(await page.locator(".reader-links .network").count(),0);
    await page.locator(".reader-links > button").click();
    await page.locator(".reader-links .network-event").click();
    assert.match(await page.locator("#network-proof").innerText(),/City Times reports a later development/);
    assert.equal(await page.locator("#network-center").getAttribute("data-story"),earlier.id);
    await page.locator("#network-center").click();
    await page.locator("#story-title:focus").waitFor();
    assert.equal(await page.locator("#story-title").textContent(),earlier.title);
    await page.locator(".reading-bar .back").click();
    await page.getByRole("heading",{name:lead.title,level:1}).waitFor();
    earlier.links[0].source="withdrawn";
    await page.goto(home);
    await page.locator("#card-0").waitFor();
    assert.equal(await branch.count(),0);
    assert.deepEqual(errors, []);
  } finally {
    await page.close();
  }
}
