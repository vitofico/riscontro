import { expect, test } from "vitest";
import type { Article, Story } from "./data";
import { defaultFilters, filterLeads } from "./socialFilters";

const events = [{ id: "available" } as Story];
const base = {
  id: "a",
  lang: "es",
  date: "2026-03-10",
  published_at: "2026-03-10T12:00:00Z",
  outlet: "@diario",
  title: "Eclipse en España",
  related: ["missing", "available", "available"],
} as Article;
const posts = [
  base,
  { ...base, id: "b", published_at: "2026-03-10T14:00:00Z", related: ["missing"] },
  { ...base, id: "c", outlet: "@agency", lang: "en", date: "2026-03-09", published_at: "bad", related: undefined },
  { ...base, id: "d", outlet: "@press", date: "bad", published_at: undefined },
];
function ids(changes: Partial<typeof defaultFilters>) {
  return filterLeads(posts, events, { ...defaultFilters, ...changes }).map(({ post }) => post.id);
}

test("all filters combine with multi-term accent-insensitive search", () => {
  expect(ids({ query: "ESPANA diario", language: "es", account: "@diario", related: "linked" })).toEqual(["a"]);
  expect(ids({ language: "en" })).toEqual(["c"]);
  expect(ids({ account: "@press" })).toEqual(["d"]);
  expect(ids({ language: "en", account: "@diario" })).toEqual([]);
  expect(ids(defaultFilters)).toEqual(["a", "b", "c", "d"]);
});

test("only distinct available links count, including after edition refresh", () => {
  expect(ids({ related: "unlinked" })).toEqual(["b", "c"]);
  expect(filterLeads(posts, events, defaultFilters)[0].links).toEqual(events);
  expect(filterLeads(posts, [], { ...defaultFilters, related: "linked" })).toEqual([]);
});

test("sort by publication time with a day fallback, invalid dates last and feed order intact", () => {
  expect(ids({ order: "newest" })).toEqual(["b", "a", "c", "d"]);
  expect(ids({ order: "oldest" })).toEqual(["c", "a", "b", "d"]);
  expect(posts.map((post) => post.id)).toEqual(["a", "b", "c", "d"]);
});

test("resolve unambiguous aliases once, preferring current IDs",()=>{
  const story={...events[0],id:"new",aliases:["available","missing"]};
  expect(filterLeads([base],[story],defaultFilters)[0].links).toEqual([story]);
  expect(filterLeads([base],[story,{...story,id:"other"}],defaultFilters)[0].links).toEqual([]);
  expect(filterLeads([base],[story,...events],defaultFilters)[0].links).toEqual([story,...events]);
});

test("time windows use exact instants, independently of story-only search and grouping",()=>{
  const stories=[{...events[0],title:"Astronomy"}];
  const now=Date.parse(base.published_at!)+86400000;
  const filters={...defaultFilters,hours:"24",query:"astronomy",scope:"story"};
  expect(filterLeads(posts,stories,filters,now)[0].hidden).toBe(1);
  expect(filterLeads(posts,stories,filters,now+1)).toHaveLength(0);
  const a={...base,related:["available"]};
  expect(filterLeads([a,{...a,id:"other"}],stories,{...filters,group:"yes"},now)[0].others).toHaveLength(1);
});
