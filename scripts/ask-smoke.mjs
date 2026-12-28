// Run from the repository root with a disposable DB. The only model endpoint
// is a loopback stub that checks the set of events submitted as evidence.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { createServer } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";

const { DATABASE_URL, RISCONTRO_TEST_PASSWORD } = process.env;
assert.ok(
  DATABASE_URL && RISCONTRO_TEST_PASSWORD,
  "Set disposable database and test owner password",
);
const secret = () => randomBytes(24).toString("hex");
const token = secret();
const question = "What happened with rent controls?";
const ids = ["rent-proposal", "rent-vote"];
const replies = [
  [
    "El porcentaje sigue abierto.",
    "The proposal did not specify a percentage.",
  ],
  ["Con 178 votos a favor", "The bill received 178 votes in favor."],
];
let calls = 0;
const model = createServer(async (req, res) => {
  calls++;
  try {
    assert.equal(req.url, "/v1/chat/completions");
    assert.ok(req.headers.authorization === "Bearer " + token);
    let text = "";
    for await (const chunk of req) text += chunk;
    assert.ok(!text.includes(token));
    const input = JSON.parse(JSON.parse(text).messages[1].content);
    if (input.article) {
      const schema = JSON.parse(text).response_format.json_schema.schema;
      assert.deepEqual(schema.required, ["claims","extras"]);
      assert.ok(schema.properties.extras);
      if (calls === 3) {
        const paragraphs=input.reports[0].passages;
        const id=paragraphs.find(p=>p.text.includes("porcentaje")).id;
        const claims=[{kind:"overview",text:"Spain proposes rent controls.", evidence:[paragraphs[0].id]}];
        const extras=[
          {kind:"question",question:"Has a percentage been set?",text:"The percentage is undecided.",evidence:[id]},
          {kind:"figures",question:"",text:"Unsupported cost 800.",evidence:[id]},
          {kind:"context",question:"",text:"Fabricated reference.",evidence:["P999999"]},
        ];
        res.setHeader("Content-Type","application/json");
        res.end(JSON.stringify({choices:[{finish_reason:"stop",message:{content:JSON.stringify({claims,extras})}}]}));
        return;
      }
      // Well-formed model output with a fabricated passage ID must never reach the reader.
      const claims = [{
        kind: "overview", text: "Rejected model prose",
        evidence: ["P999999"],
      }];
      res.setHeader("Content-Type", "application/json");
      res.end(JSON.stringify({ choices: [{
        finish_reason: "stop", message: { content: JSON.stringify({ claims }) },
      }] }));
      return;
    }
    const comparing=input.question.startsWith("Compare two sets of reporting");
    if(!comparing)assert.equal(input.question, question);
    assert.deepEqual(
      new Set(input.reports.map((r) => r.event)),
      new Set(["E1", "E2"]),
    );
    const claims = (comparing?replies.slice(1):replies).map(([quote, text]) => ({
      kind: "emphasis",
      text,
      evidence: [
        { source: input.reports.find((r) => r.text.includes(quote)).id, quote },
      ],
    }));
    res.setHeader("Content-Type", "application/json");
    res.end(
      JSON.stringify({
        choices: [
          {
            finish_reason: "stop",
            message: { content: JSON.stringify({ claims }) },
          },
        ],
      }),
    );
  } catch {
    res.writeHead(400).end();
  }
});

async function listen(server) {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return "127.0.0.1:" + server.address().port;
}
const probe = createServer();
const bind = await listen(probe);
const origin = "http://" + bind;
const mock = await listen(model);
await new Promise((resolve) => probe.close(resolve));
const child = spawn("./target/debug/riscontro", [], {
  env: {
    BIND: bind,
    PUBLIC_ORIGIN: origin,
    DATABASE_URL,
    LOCAL_SIGNUP: "true",
    OWNER_PASSWORD: RISCONTRO_TEST_PASSWORD,
    RISCONTRO_MODE: "demo",
    SVINCOLO_BASE: "http://" + mock + "/v1",
    SVINCOLO_ROUTE: "mock",
  },
  stdio: ["ignore", "ignore", "inherit"],
});
const closed = new Promise((resolve) => child.once("close", resolve));
let startupError;
child.once("error", (error) => {
  startupError = error;
});
async function send(path, headers, body, expected) {
  const response = await fetch(origin + path, {
    method: body===undefined ? "GET" : path.startsWith("/api/v1/me/") ? "PUT" : "POST",
    headers: { Origin: origin, "Content-Type": "application/json", ...headers },
    body: JSON.stringify(body),
    redirect: "manual",
    signal: AbortSignal.timeout(10000),
  });
  assert.equal(
    response.status,
    expected,
    path + " returned " + response.status,
  );
  return response;
}
async function reader(limit) {
  const response = await send(
    "/auth/register",
    {},
    {
      username: "reader" + secret().slice(0, 14),
      password: secret(),
    },
    200,
  );
  const headers = {
    Cookie: response.headers
      .getSetCookie()
      .map((c) => c.split(";")[0])
      .join("; "),
    "X-Riscontro-Session": (await response.json()).user.session,
  };
  await (
    await send("/api/v1/me/budget", headers, { limit, automatic: 0 }, 200)
  ).json();
  return headers;
}
try {
  const deadline = Date.now() + 30000;
  while (true) {
    if (startupError) throw startupError;
    assert.ok(
      child.pid && child.exitCode === null && Date.now() < deadline,
      "Server unavailable",
    );
    const ready = await fetch(origin + "/healthz", {
      signal: AbortSignal.timeout(1000),
    }).catch(() => null);
    await ready?.body?.cancel();
    if (ready?.ok) break;
    await sleep(100);
  }
  const a = await reader(1),
    b = await reader(0);
  const ask = async (client, args, status = 200) =>
    (
      await send(
        "/api/v1/ask",
        client,
        { lang: "en", question, ids, ...args },
        status,
      )
    ).json();
  const empty = await ask(a, { token, question: "zzzyyyxxx", ids: undefined });
  assert.deepEqual(empty.events, []);
  assert.equal(empty.budget.spent, 0);
  assert.equal(calls, 0);
  const answer = await ask(a, { token });
  assert.equal(answer.budget.spent, 1);
  assert.deepEqual(
    answer.events.map((e) => e.id),
    ids,
  );
  assert.deepEqual(
    answer.claims.map((c) => c.sources),
    [["es6"], ["es1"]],
  );
  for (const [i, event] of answer.events.entries()) {
    assert.ok(event.sources.some((s) => s.id === answer.claims[i].sources[0]));
    assert.deepEqual(event.claims, []);
  }
  // An exact hit may reuse the answer even after the caller drops the BYOT key.
  assert.deepEqual(await ask(a, {}), answer);
  await ask(a, { token, question: "What about the bill?" }, 429);
  await ask(a, { token, ids: ["rent-vote"] }, 429);
  await ask(b, { token }, 429);
  assert.equal(calls, 1);
  const c = await reader(1);
  const story = answer.events[0];
  const path = "/api/v1/events/" + story.id + "/ask";
  const article = {
    lang: "en", version: story.version, token, question: "Read the story",
    reading: { article: { style: "news", depth: "short" }, web: true },
  };
  const thin=structuredClone(article);
  thin.reading.article.sources=["es6"];
  const preview=await (await send(path,c,thin,200)).json();
  assert.equal(preview.insufficient,true);
  assert.equal(preview.budget.spent,0);
  assert.equal(preview.coverage,"limited");
  assert.deepEqual(preview.claims,[]);
  assert.equal(calls,1);
  const fallback = await (await send(path, c, article, 200)).json();
  assert.equal(fallback.reading_fallback, true);
  assert.ok(fallback.source_reading.length > 0);
  for (const item of fallback.source_reading) {
    const source = story.sources.find(s => s.id === item.id);
    assert.ok(source && !source.local_only && !source.social);
    assert.equal(item.text, (item.headline ? source.title : source.text).trim());
  }
  assert.deepEqual(fallback.claims, []);
  assert.equal(fallback.version, story.version);
  assert.equal(fallback.budget.spent, 1);
  assert.ok(!JSON.stringify(fallback).includes("Rejected model prose"));
  await send(path, c, article, 429);
  assert.equal(calls, 2);
  console.log("Rejected article discarded with one charged attempt and no retry");
  const d=await reader(1);
  const bundle=await (await send(path,d,article,200)).json();
  assert.equal(bundle.budget.spent,1);
  assert.equal(bundle.sections.length,1);
  assert.equal(bundle.sections[0].title,"Has a percentage been set?");
  assert.equal(bundle.claims.length,1);
  assert.equal(bundle.claims[0].passages[0].source,"es6");
  assert.match(bundle.sections[0].claims[0].passages[0].text,/porcentaje/);
  assert.doesNotMatch(JSON.stringify(bundle),/Unsupported cost|Fabricated reference/);
  assert.equal(bundle.claims[0].verification.status, "unknown");
  assert.equal(bundle.claims[0].verification.level, undefined);
  assert.ok(Date.parse(bundle.claims[0].verification.checked_at));
  // Cross a UTC second boundary to catch rechecking on cache hits.
  await new Promise(resolve => setTimeout(resolve, 1050));
  assert.deepEqual(await (await send(path,d,article,200)).json(),bundle);
  assert.equal(calls,3);
  const profile="/api/v1/me/profile";
  const get=async (path,client)=> (await send(path,client,undefined,200)).json();
  const saved=path.replace(/ask$/, "saved?lang=en&version="+story.version);
  assert.ok(bundle.receipt);
  assert.deepEqual(await get(saved,d),bundle);
  assert.equal(await get(saved,c),null);
  assert.equal(await get(saved.replace("lang=en","lang=it"),d),null);
  assert.equal(await get(saved.replace(/version=.*/,"version=99999"),d),null);
  const old=await get(profile,d);
  assert.equal(old.profile?._library,undefined);
  const now=Date.now();
  const put=async (rev,p)=> (await send(profile,d,{revision:rev.revision,profile:p},200)).json();
  const prefs={language:"en",retention:7,places:{[story.id]:{at:now,version:story.version,paragraph:2,receipt:bundle.receipt}}};
  const started=await put(old,prefs);
  assert.deepEqual((await get(profile,d)).profile,prefs);
  assert.deepEqual(await get(saved,d),bundle);
  const read=Object.fromEntries(answer.events.map(event=>[event.id,{at:now,version:event.read_version??event.version,date:event.date,ids:event.sources.map(s=>s.id)}]));
  const done=await put(started,{language:"en",retention:7,read});
  assert.deepEqual(await get(profile,d),done);
  await ask(d,{history_days:7},400);
  const history={ids:undefined,history_days:7,token};
  await ask(d,{...history,history_days:2},400);
  assert.deepEqual((await ask(c,history)).events,[]);
  await send("/api/v1/me/budget",d,{limit:2,automatic:0},200);
  const response=await ask(d,history);
  assert.equal(response.claims.length,2);
  assert.equal(response.events.length,2);
  assert.ok(response.events.every(e=>e.date&&read[e.id]));
  const paused=await put(done,{...done.profile,paused:true});
  assert.equal(await get(saved,d),null);
  assert.deepEqual((await ask(d,history)).events,[]);
  await put(paused,{read:{},clearAt:Date.now()});
  assert.equal(await get(saved,d),null);
  assert.deepEqual((await ask(d,history)).events,[]);
  assert.equal(calls,4);
  const vote=answer.events[1];
  const changes="/api/v1/events/"+vote.id+"/changes";
  const delta=async (ids,status=200)=> (await send(changes,d,{lang:"en",version:vote.version,ids,token},status)).json();
  assert.deepEqual((await delta(vote.sources.map(s=>s.id))).claims,[]);
  assert.equal(calls,4);
  await send("/api/v1/me/budget",d,{limit:3,automatic:0},200);
  const update=await delta(["it1"]);
  assert.deepEqual(update.claims.map(c=>c.sources),[["es1"]]);
  assert.equal(update.budget.spent,3);
  assert.deepEqual(await delta(["it1"]),update);
  assert.equal(calls,5);
  console.log("Scoped history, account-bound resume, pause, clearing and exact replay passed");
  console.log("Insufficient preview free, article + validated sections served from one cached call");
  console.log(
    "Cross-story citations, reader isolation, budget and cache passed",
  );
} finally {
  if (child.pid && child.exitCode === null) child.kill();
  await closed;
  model.close();
  model.closeAllConnections();
}
