import { strict as assert } from "node:assert";

// Replay an evolving publication without a provider, site account or system clock wait.
export async function checkQuestions(browser, home) {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, locale: "en", hasTouch: true });
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.setDefaultTimeout(7500);
  const date = new Date().toISOString().slice(0,10);
  const shot = async name => {
    if (process.env.SHOTS) await page.screenshot({path:process.env.SHOTS+"/questions-"+name+".png"});
  };
  function stage(id,step,hour,title,text,kind) {
    return {
      id,title,version:1,date,topic:"Transport",country:"IT",summary:text,timeline:[],claims:[],
      episode:{key:"rail-pass",step,rank:step==="launch"?2:1},
      sources:[{id,outlet:"Rail Gazette",lang:"en",date,title,text,social:false,origin:"Rail Gazette",
        published_at:date+"T"+hour+":00:00Z",url:"https://example.org/"+id}],
      insight:{impact:"policy",check:{revision:2,status:"unknown",fact:title,checked_at:date,proofs:[]},
        answers:kind?[{kind,source:id,quote:text}]:[]},
    };
  }
  const first=stage("pass","launch","08","Italy announces a regional rail pass","A price has yet to be announced.");
  const events=[first];
  const edition={live:true,managed:false,route:null,defaultCountries:[],social:[],schedule:null,
    budget:{limit:0,spent:0,automatic:0,prepared:0},sources:{outlets:["Rail Gazette"],muted:[]},events};
  await page.route("**/auth/session",r=>r.fulfill({json:{enabled:false,user:null}}));
  await page.route("**/api/v1/**",r=>{
    const path=new URL(r.request().url()).pathname;
    if (path.endsWith("/ask") || path.includes("prepare")) errors.push("model called "+path);
    return r.fulfill({json:path.endsWith("/edition")?edition:edition.budget});
  });
  const read=()=>page.evaluate(()=>Object.keys(JSON.parse(localStorage.getItem("riscontro.profile.1")??"{}").read??{}).sort());
  try {
    await page.goto(home);
    await page.locator(".card").click();
    const tools=page.locator("article .question-list");
    await tools.locator("summary").click();
    await tools.getByRole("button",{name:/How much/}).click();
    await page.locator(".read-state .read-check").waitFor();
    assert.deepEqual(await read(),["pass"]);
    events.unshift(stage("wire","launch","14",first.title,first.summary));
    await page.goto(home);
    const mine=page.locator("aside .question-list");
    await mine.locator("summary").click();
    assert.match(await mine.innerText(),/Waiting for a source/);
    assert.equal(await page.locator(".quiet-entry").count(),0);
    events.unshift(stage("sale","sale","10","Stations announce the sale date","Sales start at ticket offices on 4 January."));
    events.unshift(stage("price","price","12","Italy sets the price of the rail pass","The monthly pass costs €29.","price"));
    await page.reload();
    await mine.locator("summary").click();
    assert.equal(await page.getByRole("button",{name:/Since you last read|Quiet reading/}).count(),0);
    assert.match(await mine.innerText(),/Answered/);
    assert.equal(await mine.locator("blockquote").innerText(),events[0].summary);
    assert.equal(await mine.locator("a").getAttribute("href"),"https://example.org/price");
    assert.deepEqual(await read(),["pass"]);
    await shot("answered");
    // Read the cited development, then return to the exact question, not another card.
    const storyLink = mine.getByRole("button",{name:events[0].title,exact:true});
    await storyLink.click();
    await page.getByRole("heading",{name:events[0].title,level:1}).waitFor();
    await page.locator(".reading-bar .back").click();
    await mine.locator(".question-story:focus").waitFor();
    assert.equal(await storyLink.innerText(),events[0].title);
    events[0].sources[0].text="The quotation was withdrawn.";
    await page.reload();
    await mine.locator("summary").click();
    assert.match(await mine.innerText(),/Waiting for a source/);
    assert.equal(await mine.locator("blockquote").count(),0);
    await mine.getByRole("button",{name:/Remove.*How much/}).click();
    await page.locator("#collection-picker:focus").waitFor();
    await page.reload();
    await page.locator(".card").waitFor();
    assert.equal(await mine.count(),0);
    assert.deepEqual(errors,[]);
    console.log("passed question follow, sourced answer and withdrawal");
  } finally {await page.close();}
}
