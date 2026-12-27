import { expect, it } from "vitest";
import { empty } from "./profile";
import type { Story, Article } from "./data";
import {
  changeSelection, currentReports, matchesExport, needsExport, recordExport,
} from "./exportSelection";

const source: Article = {
  id: "report", outlet: "El País", origin: "Agency", social: false,
  lang: "es", title: "Noticia", date: "2026-01-01", url: "", text: "",
};
const story: Story = {
  id: "one", aliases: ["before"], version: 2, date: source.date,
  country: "ES", topic: "Housing", title: "Más casas", summary: "",
  sources: [source, { ...source, id: "social", social: true, outlet: "Bluesky" }],
  timeline: [], claims: [],
};

it("matches across visible titles and publications without leaking masked text", () => {
  expect(matchesExport(story.title, story, "pais MAS")).toBe(true);
  expect(matchesExport("Hidden", story, "casas")).toBe(false);
  expect(matchesExport(story.title, story, "bluesky")).toBe(false);
  expect(matchesExport(story.title, story, "")).toBe(true);
});

it("changes only matches and counts distinct current reports", () => {
  const prior = new Set(["two"]);
  const both = changeSelection(prior, [story], true);
  expect(both).toEqual(new Set(["one", "two"]));
  expect(changeSelection(both, [story], false)).toEqual(prior);
  expect(changeSelection(prior, [], true)).toEqual(prior);
  expect(currentReports([story, { ...story, id: "two" }])).toBe(1);
  expect(currentReports([])).toBe(0);
});

it("records downloads against saved aliases and preserves excluded versions", () => {
  const profile = { ...empty, saved: ["before", "two"], exports: { before: 1, two: 3, removed: 1 } };
  expect(needsExport(story, undefined,"it")).toBe(true);
  expect(needsExport(story, profile.exports,"it")).toBe(true);
  const versions = recordExport(profile, [story],"it");
  expect(versions).toEqual({ before: {it:2}, two: 3 });
  expect(needsExport(story, versions,"it")).toBe(false);
  expect(needsExport(story, versions,"es")).toBe(true);
  const both = recordExport({...profile,exports:versions},[story],"es");
  expect(needsExport(story,both,"it")).toBe(false);
  expect(needsExport(story,both,"es")).toBe(false);
});

import { inSaveRange } from "./exportSelection";
it("retains a single history slot per merged story and distinguishes compact exports",()=>{
  const profile={...empty,saved:["one","before"],exports:{one:{fr:2},before:{es:2}}};
  const history=recordExport(profile,[story],"en",{current:true});
  expect(Object.keys(history)).toEqual(["one"]);
  expect(needsExport(story,history,"en",{current:true})).toBe(false);
  expect(needsExport(story,history,"en")).toBe(true);
  for(const lang of ["fr","es"] as const)expect(needsExport(story,history,lang)).toBe(false);
  expect(inSaveRange(story,{before:"2026-03-20"},"2026-03-20","2026-03-20")).toBe(true);
  expect(inSaveRange(story,undefined,"2026-01-01","")).toBe(false);
});

import {selectionChanges} from "./exportSelection";
it("reconciles export aliases and language before describing selection changes",()=>{
  expect(selectionChanges([story,{...story,id:"new",aliases:[]}],{before:{en:1},gone:{en:2},foreign:{es:2}},"en",{}))
    .toEqual({added:["new"],revised:["one"],removed:["gone"]});
});
