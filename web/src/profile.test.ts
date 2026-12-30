import { nextStep, positions, titleOnlyPreview, unfinished } from "./progress";
import { merge, preferences } from "./sync";
import { returnReports } from "./ReturnNews";
import { refineEdition, initialRefinements } from "./editionFilter";

import { it, expect } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { CardStatus } from "./EditionFilters";
import { mergeGuest, followEnd, toggleFollow, withSaved, successors, linkedStory, empty, learn, rank, record, updated, search } from "./profile";
import { originLink, type Story } from "./data";
const fixtures = Array.from(
  { length: 20 },
  (_, i): Story => ({
    id: String(i),
    country: i === 19 ? "IT" : i === 18 ? "ES" : i >= 16 ? "WORLD" : "EU",
    topic: i === 10 ? "Politics" : i === 1 ? "Science" : "Energy",
    version: 1,
    date: "2026-01-" + String(i + 1).padStart(2, "0"),
    timeline: [],
    sources: [],
    title: "Año " + i,
    summary: "",
    claims: [],
  }),
);
it("reserves early places for both pins, world coverage and discovery without duplicating articles", () => {
  const { ordered, reasons } = rank(fixtures, { ...empty, pins: ["IT", "ES"] });
  expect(ordered.slice(0, 5).map((e) => e.country)).toEqual(
    expect.arrayContaining(["IT", "ES", "WORLD"]),
  );
  expect(
    ordered.slice(0, 5).some((e) => reasons.get(e.id) === "discover"),
  ).toBe(true);
  expect(ordered.filter((e) => reasons.get(e.id) === "discover")).toHaveLength(
    3,
  );
  expect(ordered.filter((e) => reasons.get(e.id) === "world")).toHaveLength(2);
  expect(new Set(ordered).size).toBe(20);
});
it("uses learned topic preferences, fades them over time and honours chronological mode", () => {
  const then = Date.UTC(2026, 1, 1);
  const p = learn(empty, fixtures[10], 9, then);
  const fresh = rank(fixtures, p, then);
  expect(fresh.ordered.indexOf(fixtures[10])).toBeLessThan(8);
  expect(
    rank(fixtures, p, then + 86400000 * 300).ordered.indexOf(fixtures[10]),
  ).toBeGreaterThan(8);
  expect(rank(fixtures, { ...p, chronological: true }).ordered[0]).toBe(
    fixtures.at(-1),
  );
});
it("pauses learning and keeps skips weak", () => {
  const paused = { ...empty, paused: true };
  expect(record(paused, fixtures[0])).toBe(paused);
  const ignored = Array.from({ length: 100 }).reduce<typeof empty>(
    (p) => learn(p, fixtures[0], -0.05, 100),
    empty,
  );
  expect(ignored.signals["topic:Energy"].score).toBe(-1);
});
it("includes unread follow-ups and changes only, and finds saved articles without accents", () => {
  const p = record(
    { ...empty, saved: ["10"], following: ["10"] },
    fixtures[10],
  );
  expect(updated(p, { ...fixtures[12], timeline: ["10"] })).toBe(true);
  expect(updated(p, { ...fixtures[8], timeline: ["10"] })).toBe(false);
  expect(updated(p, fixtures[10])).toBe(false);
  // A date alone cannot establish that the reader already saw a same-day development.
  expect(updated(p, { ...fixtures[10], id: "evening", timeline: ["10"] })).toBe(
    true,
  );
  expect(updated(p, { ...fixtures[10], version: 2 })).toBe(true);
  expect(search(fixtures, "saved", "ano", p, new Set())).toEqual([
    fixtures[10],
  ]);
});
it("never creates script or credential links", () => {
  expect(originLink("javascript:alert(1)")).toBeNull();
  expect(originLink("https://x:y@example.org")).toBeNull();
  expect(originLink("https://example.org")).toBe("https://example.org/");
});

it("terminates at discovery boundaries and retains the first copy of each story", () => {
  for (const size of [10, 16, 20]) {
    const rows = fixtures.slice(0, size);
    const repeated = [...rows, { ...rows[0], title: "Later duplicate" }];
    for (const chronological of [false, true]) {
      const profile = { ...empty, chronological };
      expect(rank(repeated, profile)).toEqual(rank(rows, profile));
    }
  }
});

it("skips scoring for chronological editions and preserves tied order", () => {
  const profile = {
    ...empty, chronological: true,
    get signals(): typeof empty.signals { throw new Error("unexpected scoring"); },
  };
  const rows = fixtures.map((s) => ({ ...s, date: fixtures[0].date }));
  expect(rank(rows, profile).ordered).toEqual(rows);
});

it("refreshes cached search text and resolves saved aliases on each revision", () => {
  const saved = { ...empty, saved: ["legacy"] };
  const original = { ...fixtures[0], aliases: ["legacy"], title: "Árbol" };
  const revised = { ...original, title: "Bosque" };
  const rows = [original, fixtures[1]];
  expect(search(rows, "all", " ", saved, new Set())).toBe(rows);
  expect(search(rows, "saved", "arbol", saved, new Set())).toEqual([original]);
  expect(search([revised], "saved", "arbol", saved, new Set())).toEqual([]);
  expect(search(rows, "saved", "arbol", empty, new Set())).toEqual([]);
});

it("offers multiple alias owners without opening one by accident",()=>{
  const owners=fixtures.slice(0,2).map(s=>({...s,aliases:["old"]}));
  expect(linkedStory(owners,"old")).toBeUndefined();
  expect(successors(owners,"old")).toEqual(owners);
  const unresolved=[{...owners[0],aliases:[],possible_predecessors:["old"]}];
  expect(successors(unresolved,"old")).toEqual(unresolved);
  expect(linkedStory(unresolved,"old")).toBeUndefined();
  expect(linkedStory(owners,owners[0].id)).toBe(owners[0]);
});

it("finishes a short title with source metadata once the end is visible", () => {
  const source = { id:"x", outlet:"Desk", origin:"Desk", lang:"it", title:"News",
    date:fixtures[0].date, social:false, text:"", url:"" };
  const story = { ...fixtures[0], sources:[source], title:"Il futuro della tecnologia e i timori di una bolla",
    summary_kind:"metadata", summary:"Solo titolo · Desk · Tecnologia" };
  expect(titleOnlyPreview(story)).toBe(true);
  expect(titleOnlyPreview({...story, summary_kind:"", summary:""})).toBe(true);
  expect(titleOnlyPreview({...story, summary_kind:"headline"})).toBe(false);
  expect(titleOnlyPreview({...story, sources:[{...source, text:"Excerpt"}]})).toBe(false);
  expect(nextStep(2999, story.title.length, true, true)).toBe("finished");
  expect(nextStep(3000, story.title.length, true, true)).toBe("finished");
  expect(nextStep(3000, story.title.length, false, true)).toBe("partial");
  expect(nextStep(3000, 200, true, true)).toBe("finished");
});
it("reaching the end finishes a digest without a dwell timer",()=>{
  expect(nextStep(2999,15,true)).toBe("finished");
  expect(nextStep(3500,15,true)).toBe("finished");
  expect(nextStep(6000,15,true)).toBe("finished");
  expect(nextStep(6000,1000,true)).toBe("finished");
  expect(nextStep(60000,1000,false)).toBe("partial");
  expect(nextStep(30000,1000,true)).toBe("finished");
});
it("keeps local in-progress stories unread, including when a followed update is open",()=>{
  const item=fixtures[0], pos={at:300,version:1,paragraph:2,article:true};
  const p={...empty,following:[item.id],positions:{[item.id]:pos}};
  expect(search(fixtures,"recent","",p,new Set())).toEqual([item]);
  expect(updated(p,item)).toBe(true);
  expect(preferences(p,"it")).not.toHaveProperty("positions");
  expect(unfinished({...p,paused:true},item)).toBeUndefined();
  expect(unfinished(p,{...item,version:2})).toBeUndefined();
  expect(refineEdition([item],p,{...initialRefinements,unread:true})).toEqual([item]);
  const complete=record(p,item,500);
  expect(complete.signals).toEqual(p.signals);
  expect(unfinished(complete,item)).toBeUndefined();
  expect(updated(complete,{...item,version:2,read_version:1})).toBe(false);
  expect(updated(complete,{...item,version:2})).toBe(true);
  const startedArticle={...complete,positions:{[item.id]:{...pos,at:700}}};
  expect(refineEdition([item],startedArticle,{...initialRefinements,unread:true})).toEqual([item]);
  expect(refineEdition([item],startedArticle,{...initialRefinements,updated:true})).toEqual([]);
  const alias={...item,id:"next",aliases:[item.id]};
  expect(unfinished({...complete,positions:{next:pos}},alias)).toBeUndefined();
});
it("bounds device history and excludes incomplete records",()=>{
  const pos={version:2,paragraph:1,article:true};
  const raw=Object.fromEntries(Array.from({length:110},(_,i)=>[i,{...pos,at:i}]));
  const saved=positions({...raw,invalid:null});
  expect(Object.keys(saved)).toHaveLength(100);
  expect(saved[0]).toBeUndefined();
  expect(saved[109].at).toBe(109);
});
it("links corrections only to visible evidence and handles a truncated source list",()=>{
  const source={social:false,id:"fresh",title:"New report",text:"",url:"",outlet:"Test",origin:"Test",lang:"en",date:""};
  const item:Story={...fixtures[0],sources:[source,{...source,id:"social",social:true}],
    claims:[{kind:"correction",sources:["fresh"],text:"Changed"}]};
  expect(returnReports(item,["old"]).fresh).toEqual([source]);
  expect(returnReports(item,["old"]).correction?.text).toBe("Changed");
  expect(returnReports(item,["fresh"]).correction).toBeUndefined();
  expect(returnReports(item,Array(32).fill("unknown")).fresh).toEqual([]);
  expect(returnReports({...item,sources:[]},["old"]).correction).toBeUndefined();
});

it("resumes a matching shared article without replaying older sync edits after clearing",()=>{
  const at=Date.now(), item=fixtures[0], receipt="00000000-0000-4000-8000-000000000001";
  const place={version:item.version,at,receipt,paragraph:7};
  const base=preferences(empty,"it");
  const remote=preferences({...base,places:{[item.id]:{...place,text:"private"}}},"it");
  expect(remote.places?.[item.id]).toEqual(place);
  expect(unfinished({...empty,...remote},item)?.article).toBe(true);
  expect(unfinished({...empty,...remote},{...item,version:2})).toBeUndefined();
  expect(merge(base,remote,{...base,clearAt:at+1}).places).toEqual({});
  expect(preferences({...remote,retention:0},"it").places).toEqual({});
  expect(merge(base,remote,{...base,read:record(empty,item,at+1).read}).places).toEqual({});
});

it("keeps revisions and interrupted stories ahead of finished ones with chronological order available",()=>{
  const [done,unread,partial,newer]=fixtures.map(item=>({...item,date:fixtures[0].date}));
  const p={...record(record(empty,done),newer),positions:{[partial.id]:{version:1,at:Date.now(),paragraph:0,article:false}}};
  const stories=[done,unread,partial,{...newer,version:2}];
  expect(rank(stories,p).ordered.map(s=>s.id)).toEqual(["3","2","1","0"]);
  expect(rank(stories,{...p,chronological:true}).ordered).toEqual(stories);
});

it("shows an ended follow and starts it again without the old rule", () => {
  const now = Date.UTC(2026, 5, 10, 12);
  const story = { ...fixtures[3], version: 2, timeline: ["older"] };
  const profile = { ...empty, following: ["older", "x"], rules: { older: { until: "2026-06-09" }, x: { confirm: true } } };
  expect(followEnd(profile, story, now)).toBe("2026-06-09");
  expect(followEnd(profile, story, now - 86400000)).toBeUndefined();
  const status = (reader?: boolean) =>
    renderToStaticMarkup(createElement(CardStatus, { lang: "en", story, profile, state: undefined, reader }));
  expect(status()).toContain("Follow ended on Jun 9, 2026");
  expect(status()).not.toContain("Followed");
  const again = { ...profile, ...toggleFollow(profile, story, now) };
  expect(again.following).toEqual(["x", "3"]);
  expect(again.rules).toEqual({ x: { confirm: true } });
  expect(updated(again, story, now)).toBe(true);
  expect(toggleFollow(again, story, now)).toEqual({ following: ["x"], rules: { x: { confirm: true } } });
});
it("drops everything kept for a story that is no longer saved", () => {
  const profile = { ...empty, saved: ["a", "b"], savedDays: { a: "2026-01-01", b: "2026-01-02" },
    savedVersions: { a: 1, b: 2 }, exports: { a: { it: 1 } } };
  expect(withSaved(profile, ["b"])).toEqual(
    { saved: ["b"], savedDays: { b: "2026-01-02" }, savedVersions: { b: 2 }, exports: {} });
});

it("combines what two guest tabs changed, and never restores an erased history", () => {
  const cursor = { at: 10, version: 1, date: "2026-12-01", ids: ["r"] };
  const base = { ...empty, saved: ["old"], savedDays: { old: "2026-12-01" }, savedVersions: { old: 1 },
    signals: { "topic:A": { score: 1, at: 1 } }, positions: {}, corrections: {}, exports: {} };
  const other = { ...base, saved: ["old", "x"], savedDays: { old: "2026-12-01", x: "2026-12-02" }, watch: ["rent"] };
  const mine = { ...base, saved: [], savedDays: {}, savedVersions: {}, read: { s: cursor },
    signals: { ...base.signals, "topic:B": { score: 2, at: 2 } } };
  const merged = mergeGuest(base, mine, other);
  expect(merged).toMatchObject({ saved: ["x"], savedDays: { x: "2026-12-02" }, watch: ["rent"], read: { s: cursor } });
  expect(merged.savedVersions).toEqual({});
  expect(Object.keys(merged.signals).sort()).toEqual(["topic:A", "topic:B"]);
  const erased = { ...other, clearAt: 20, signals: {}, corrections: {} };
  expect(mergeGuest(base, mine, erased)).toMatchObject({ saved: ["x"], read: {}, signals: {}, clearAt: 20 });
  expect(mergeGuest(base, erased, mine)).toMatchObject({ read: {}, signals: {}, clearAt: 20 });
  // Together the tabs exceed the limit. Nothing else is lost.
  const phrases = (name: string) => Array.from({ length: 20 }, (_, i) => name + " " + i);
  const full = mergeGuest(base, { ...mine, watch: phrases("mine") }, { ...other, watch: phrases("other") });
  expect(full.watch).toEqual(phrases("mine"));
  expect(full.saved).toEqual(["x"]);
});
