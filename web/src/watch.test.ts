import { it, expect } from "vitest";
import type { Story } from "./data";
import { watched, matchWatch, matchWatches } from "./watch";
import { empty, record, search, followsThread } from "./profile";
import { merge, preferences } from "./sync";
import { narration } from "./speech";

const story: Story = {
  id: "1",
  version: 1,
  country: "ES",
  title: "Pedro Sánchez",
  topic: "Política",
  summary: "Madrid",
  claims: [],
  sources: [
    {
      id: "s1",
      lang: "es",
      social: false,
      origin: "X",
      outlet: "X",
      url: "",
      title: "El Gobierno",
      text: "Los nuevos acuerdos",
      date: "2026-03-01",
    },
  ],
  timeline: [],
  date: "2026-03-01",
};
it("matches whole phrases within individual fields, including excerpts", () => {
  expect(matchWatch(["PEDRO-sanchez"], story)).toBe("PEDRO-sanchez");
  expect(
    matchWatch(["Sánch", "Sánchez Madrid", "Madrid El"], story),
  ).toBeUndefined();
  expect(matchWatch(["nuevos acuerdos"], story)).toBe("nuevos acuerdos");
});
it("sanitizes watches by Unicode character count and normalized spelling", () => {
  const phrase = "𐐀".repeat(64);
  expect(
    watched([null, 1, "𐐀", "  Sánchez ", "sanchez", phrase, phrase + "a"]),
  ).toEqual(["Sánchez", phrase]);
  expect(
    watched(Array.from({ length: 35 }, (_, i) => "topic " + i)),
  ).toHaveLength(30);
});
it("marks matched updates without changing thread follows", () => {
  const p = { ...empty, watch: ["politica"] };
  expect(followsThread(p, story)).toBe(false);
  expect(search([story], "updates", "", p, new Set())).toEqual([story]);
  const read = record(p, story);
  expect(search([story], "updates", "", read, new Set())).toEqual([]);
  expect(
    search([{ ...story, version: 2 }], "updates", "", read, new Set()),
  ).toHaveLength(1);
});
it("keeps remote additions when one device replaces a watch", () => {
  const before = preferences({ watch: ["Madrid"] }, "es");
  const result = merge(
    before,
    { ...before, watch: ["Roma"] },
    { ...before, watch: ["Madrid", "Lisboa"] },
  );
  expect(result.watch).toEqual(["Lisboa", "Roma"]);
  expect(preferences({}, "it").watch).toEqual([]);
});
it("uses local voices only, falling back from an overview to the original language", () => {
  const remote = { lang: "it-IT", localService: false };
  const es = { lang: "es-ES", localService: true };
  const it = { lang: "it-IT", localService: true };
  const translated: Story = {
    ...story,
    claims: [{ kind: "overview", text: "Sintesi", sources: ["s1"] }],
  };
  expect(narration([translated], "it", [remote])).toEqual([]);
  expect(narration([translated], "it", [remote, es])[0]).toMatchObject({
    voice: es,
    text: expect.stringContaining("El Gobierno"),
  });
  expect(narration([translated], "it", [remote, es, it])[0]).toMatchObject({
    voice: it,
    text: expect.stringContaining("Sintesi"),
  });
});

it("explains all eligible phrase matches in watch order without repetitions", () => {
  const watch = ["Madrid", "Sanchez", "Sánchez", "Sánchez Madrid", "Política"];
  const matches = matchWatches(watch, story);
  expect(matches).toEqual(["Madrid", "Sanchez", "Política"]);
  expect(matchWatch(watch, story)).toBe(matches[0]);
  expect(matchWatches(watch, { ...story, title: "", summary: "" })).toEqual(["Política"]);
});

it("keeps social leads and invalid patterns out of watch results", () => {
  const social = { ...story.sources[0], social: true };
  const event = { ...story, places: ["Torino"], regions: ["Piemonte"], sources: [social] };
  expect(matchWatches(["Torino", "Piemonte", "El Gobierno", "acuerdos"], event))
    .toEqual(["Torino", "Piemonte"]);
  expect(watched(["a\u202eb", "a\u2066b", "b\u2069a", "ȧ", "𐐀𐐀"])).toEqual(["𐐀𐐀"]);
  expect(matchWatches(["!!!", "M", "Madrid"], event)).toEqual(["Madrid"]);
});

it("retains cross-device pins, late rules and newer remote reads", () => {
  const following = Array.from({length: 501}, (_, i) => String(i));
  const remote = preferences({
    following, rules: {500: {confirm: true}}, pins: ["WORLD", "EU"],
  }, "it");
  expect(remote.rules?.["500"]?.confirm).toBe(true);
  expect(remote.pins).toEqual(["WORLD", "EU"]);
  const before = {...remote, read: record(empty, story, 100).read};
  const reread = {...remote, read: record(empty, story, 200).read};
  expect(merge(before, remote, reread).read).toEqual(reread.read);
});

it("reports concurrent watch overflow instead of acknowledging a dropped phrase", () => {
  const watch = Array.from({length: 29}, (_, i) => "topic" + i);
  const base = preferences({watch}, "it");
  expect(() => merge(base, {...base, watch: [...watch, "cats"]},
    {...base, watch: [...watch, "dogs"]})).toThrow("watch_limit");
});

it("lets readers resolve watch overflow while retaining unrelated edits",()=>{
  const base=preferences({watch:[]},"it");
  const phrases=Array.from({length:60},(_,i)=>"word"+i);
  const mine={...base,watch:phrases.slice(0,30),saved:["local"]};
  const remote={...base,watch:phrases.slice(30),following:["remote"]};
  const chosen=phrases.filter((_,i)=>i%2===0);
  const result=merge(base,mine,remote,chosen);
  expect(new Set(result.watch)).toEqual(new Set(chosen));
  expect(result.saved).toEqual(["local"]);
  expect(result.following).toEqual(["remote"]);
  expect(()=>merge(base,mine,remote,phrases)).toThrow("watch_limit");
});

it("keeps literal scoped aliases together through profile sync",()=>{
  const rules={Sanchez:{accents:true,titles:true,country:"ES",aliases:["Senado"]}};
  const p=preferences({watch:["Sanchez"],watchRules:rules},"es");
  const hit=(s:Story)=>matchWatch(p.watch,s,p.watchRules);
  expect(hit(story)).toBeUndefined();
  expect(hit({...story,title:"Senado"})).toBe("Sanchez");
  expect(hit({...story,title:"Senado",country:"IT"})).toBeUndefined();
  expect(hit({...story,summary:"Senado"})).toBeUndefined();
  expect(matchWatch(["Pedro"],story,{Pedro:{resume:"2999-01-01"}})).toBeUndefined();
});

it("reads a story once for each kind of rule and never mixes the kinds",()=>{
  let reads=0;
  const event={...story,get sources(){reads++;return story.sources}};
  const check=()=>[
    matchWatches(["sanchez","gobierno","madrid"],event),
    matchWatches(["sanchez","gobierno","madrid"],event,{sanchez:{accents:true},gobierno:{titles:true},madrid:{titles:true}}),
  ];
  const expected=[["sanchez","gobierno","madrid"],["gobierno"]];
  expect(check()).toEqual(expected);
  const first=reads;
  expect(check()).toEqual(expected);
  expect(reads).toBe(first);
});
