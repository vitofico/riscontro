import { coverageSelection } from "./data";
import { expect, it, vi } from "vitest";
import { suggestOrigins, withOrigin } from "./query";
import { canSkip, empty, restore, search } from "./profile";
import type { Story } from "./data";

const report = {
  id: "a",
  outlet: "Daily",
  url: "https://it.example.org/story",
  social: false,
  origin: "ANSA",
  lang: "it",
  title: "L’affitto",
  text: "cease-fire",
  date: "2026-01-01",
};
const story: Story = {
  id: "one",
  country: "ES",
  topic: "Energy",
  version: 1,
  date: report.date,
  title: "Alquiler a Roma",
  summary: "Fuerte oﬃce Banco  de España",
  claims: [],
  sources: [
    report,
    { ...report, social: true, text: "socialonly", origin: "Other" },
  ],
  timeline: [],
};
const find = (q: string) => search([story], "all", q, empty, new Set());
it.each([
  "affitti Roma",
  "Roma alquiler",
  "Rome OR Roma",
  "Roma O Fuerte",
  "Roma -calcio",
  "Banco de",
  "“Banco de España”",
  "ＯＦＦＩＣＥ",
  "l'affitto",
  "cease fire",
  "cease–fire",
  "host:example.org",
  "origin:ansa",
  "Spagna",
  "energia",
  "Energie",
  "Espagne",
  "Spanien",
  "Mieten ODER Politik",
  "Politique OU loyers",
])("matches %s", (q) => expect(find(q)).toEqual([story]));
it.each([
  '"Roma fuerte"',
  '"de Banco"',
  '"cease fire"',
  "Roma -alquiler",
  "Roma −alquiler",
  "socialonly",
  "UE",
  "host:ample.org",
  "origin:other",
  "Roma calcio",
])("excludes %s", (q) => expect(find(q)).toEqual([]));
it("preserves valid guest sections independently and drops unexpected fields", () => {
  vi.stubGlobal("localStorage", {
    getItem: () =>
      JSON.stringify({
        saved: 7,
        following: ["one"],
        watch: null,
        signals: { bad: false, ok: { at: 10, score: 1 } },
        corrections: { one: "duplicate", two: 3 },
        read: { bad: {} },
        token: "not-profile",
      }),
  });
  try {
    const restored = restore();
    expect(restored).toMatchObject({
      saved: [],
      following: ["one"],
      read: {},
      watch: [],
      signals: { ok: { at: 10, score: 1 } },
      corrections: { one: "duplicate" },
    });
    expect(restored).not.toHaveProperty("token");
  } finally {
    vi.unstubAllGlobals();
  }
});
it("never learns a skip for deferred or paused reading", () => {
  expect(canSkip(empty, story)).toBe(true);
  for (const change of [
    { paused: true },
    { saved: ["one"] },
    { following: ["one"] },
  ])
    expect(canSkip({ ...empty, ...change }, story)).toBe(false);
});

it("prioritizes different reporting origins without promoting wire copies or institutions", () => {
  const copy = { ...story, sources: [report, { ...report, outlet: "Other" }] };
  const agency = {
    ...story,
    sources: [
      report,
      { ...report, outlet: "Government", origin: "State", primary: true },
    ],
  };
  const multi = {
    ...story,
    sources: [report, { ...report, outlet: "Other", origin: "Other" }],
  };
  const rows = [copy, agency, multi];
  expect(coverageSelection(rows, "only")).toEqual({
    count: 1,
    stories: [multi],
  });
  expect(coverageSelection(rows, "first").stories).toEqual([
    multi,
    copy,
    agency,
  ]);
  expect(coverageSelection(rows, "all").stories).toBe(rows);
});

import { diagnostics, suggestions } from "./query";
it("applies a shared source to grouped alternatives",()=>{
  expect(find("origin:ansa (Fuerte OR Roma)")).toEqual([story]);
  expect(find("origin:other (Fuerte OR Roma)")).toEqual([]);
  expect(find("origin:ansa (Madrid OR (Paris OR Roma))")).toEqual([story]);
});
it("distinguishes headlines, whole words and publication windows",()=>{
  expect(find("word:rom")).toEqual([]);
  expect(find("word:roma")).toEqual([story]);
  expect(find("headline:fuerte")).toEqual([]);
  expect(find("headline:affitto")).toEqual([story]);
  expect(find("date:2026-01-01..2026-01-03")).toEqual([story]);
  expect(find("date:2026-01-02..2026-01-04")).toEqual([]);
  expect(find("date:2026-02-31")).toEqual([]);
  expect(diagnostics('host:https://example.org "abc')).toMatchObject({host:true,quote:true});
  for(const q of suggestions([story]).values)expect(find(q)).toEqual([story]);
  expect(suggestions([story]).origins).toEqual([["ansa",1]]);
  expect(search([{...story,title:"Price -12%"}],"all",'"-12%"',empty,new Set())).toHaveLength(1);
});

import {searchHit} from "./query";
it("identifies body matches, expansions and hidden material",()=>{
  expect(searchHit(story,"banco")?.title).toBe(false);
  expect(searchHit(story,"rent")?.synonym).toBe("rent");
  expect(searchHit({...story,sources:[{...report,local_only:true}]},"banco")).toBeUndefined();
});
it("explains partial words, hyphens and phrases in the original spelling",()=>{
  const event={...story,title:"Elezioni regionali e COVID-19",summary:"Ecco  perché l’oﬃcina di Forlì chiude",
    sources:[{...report,title:"Voto, ecco perche\u0301 slitta"}]};
  const hit=(query:string)=>{const found=searchHit(event,query);return found&&[found.title,found.word];};
  expect(hit("elezion")).toEqual([true,"Elezion"]);
  expect(hit("covid-19")).toEqual([true,"COVID-19"]);
  expect(hit('"elezioni regionali"')).toEqual([true,"Elezioni regionali"]);
  expect(hit("“regionali e covid”")).toEqual([true,"regionali e COVID"]);
  expect(hit("word:regionali")).toEqual([true,"regionali"]);
  expect(hit("word:regional")).toBeUndefined();
  expect(hit("headline:elezioni")).toBeUndefined();
  expect(hit('headline:"ecco perche"')).toEqual([true,"ecco perche\u0301"]);
  expect(hit('"l\'officina di forli"')).toEqual([false,"l’oﬃcina di Forlì"]);
  expect(searchHit({...event,sources:[]},"perch")).toMatchObject({title:false,word:"perch",before:"Ecco  ",after:"é l’oﬃcina di Forlì chiude"});
  // One part of a hyphenated term does not make a title match.
  const toll={...story,title:"19 morti a Roma",summary:"Un focolaio di covid-19",sources:[]};
  expect(searchHit(toll,"covid-19")).toMatchObject({title:false,word:"covid-19"});
  expect(searchHit({...toll,title:"Covid, 19 morti a Roma"},"covid-19")).toMatchObject({title:true,word:"Covid"});
  expect(hit("or")).toBeUndefined();
  expect(hit("origin:ansa")).toBeUndefined();
  expect(hit('"')).toBeUndefined();
  for(const query of ["elezion",'"elezioni regionali"',"cease"])
    expect(searchHit({...event,sources:[{...report,local_only:true}]},query)).toBeUndefined();
});

it.runIf(import.meta.env.VITE_SEARCH_BENCH==="1")("times 5000 stories across typing prefixes",()=>{
  const rows=Array.from({length:5000},(_,i)=>({...story,id:String(i),title:story.title+" "+i}));
  const samples:number[]=[];
  const keys="banco de españa";
  for(let i=0;i<60;i++){
    const q=keys.slice(0,1+i%keys.length);
    const start=performance.now();
    const results=search(rows,"all",q,empty,new Set());
    samples.push(performance.now()-start);
    expect(results).toHaveLength(find(q).length*5000);
  }
  console.info("5000 stories, filter p95 ms",samples.sort((a,b)=>a-b)[56]);
},60000);

it("suggests origins for quoted and accented fragments and completes them", () => {
  const origins: [string, number][] = [["europa press", 4], ["elpais", 3], ["euronews", 2]];
  const names = (query: string) => suggestOrigins(query, origins).map(([name]) => name);
  expect(names("vote")).toHaveLength(3);
  expect(names('vote origin:"Euro')).toEqual(["europa press", "euronews"]);
  expect(names('origin:"europa pr')).toEqual(["europa press"]);
  expect(names("origin:él")).toEqual(["elpais"]);
  expect(withOrigin('vote origin:"europa pr', "europa press")).toBe('vote origin:"europa press"');
  expect(withOrigin("vote -origin:eur", "euronews")).toBe('vote -origin:"euronews"');
  expect(withOrigin('origin:"elpais"', "euronews")).toBe('origin:"elpais" origin:"euronews"');
});
