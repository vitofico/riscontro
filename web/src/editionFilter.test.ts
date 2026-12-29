import { describe, expect, it } from "vitest";
import type { Story } from "./data";
import { choiceCounts, estimatedSeconds, initialRefinements, refineEdition, refinementCount, relaxations, topicLabels } from "./editionFilter";
import { empty } from "./profile";

const story: Story = {
  id: "solar", version: 2, aliases: ["before"], title: "Solar", topic: "Energy",
  date: "2026-03-20", country: "IT", summary: "", claims: [], timeline: [],
  sources: [{
    id: "a", outlet: "Desk", origin: "Desk", title: "Coverage", text: "",
    date: "2026-03-20", lang: "it", social: false, url: "",
    published_at: "2026-03-20T19:00:00Z",
  }],
};
const other = { ...story, id: "other", aliases: [], topic: "Research" };
const filters = { ...initialRefinements, unread: true, saved: true, followed: true,
  topic: "Energy", language: "it" };
const cursor = { at: 5, version: 1, date: story.date, ids: [] };
const profile = { ...empty, read: { before: cursor }, saved: ["before"], following: ["before"] };

describe("local edition refinements", () => {
  it("intersects filters, follows aliases, and includes unread revisions", () => {
    expect(refinementCount(filters)).toBe(5);
    expect(refineEdition([story, other], profile, filters)).toEqual([story]);
    expect(refineEdition([story], { ...profile, read: {
      ...profile.read, solar: { ...cursor, version: 2, at: 6 },
    } }, filters)).toEqual([]);
    expect(refineEdition([story], profile, { ...filters, topic: "Other" })).toEqual([]);
    expect(refineEdition([story], profile, { ...filters, language: "es" })).toEqual([]);
    expect(refineEdition([{ ...story, sources: [{...story.sources[0], social: true}] }],
      profile, filters)).toEqual([]);
  });

  it("sorts by publication time with stable ties, never mutating edition order", () => {
    const undated = { ...other, id: "undated", date: "", sources: [] };
    const earlier = { ...other, id: "earlier", sources: [{
      ...story.sources[0], published_at: "2026-03-20T18:00:00Z",
    }] };
    const items = [undated, earlier, story, other];
    expect(refineEdition(items, empty, { ...initialRefinements, sort: "newest" }))
      .toEqual([story, other, earlier, undated]);
    expect(refineEdition(items, empty, initialRefinements)).toBe(items);
    expect(items[0]).toBe(undated);
  });

  it("shortest includes available text, not just headline length", () => {
    expect(estimatedSeconds(story)).toBe(6);
    expect(estimatedSeconds({ ...story, summary: "Extra ".repeat(188) })).toBe(65);
    const long = { ...story, summary: "Extra ".repeat(600) };
    expect(refineEdition([long, other], empty, { ...initialRefinements, sort: "shortest" }))
      .toEqual([other, long]);
  });
});

it("distinguishes updated stories, cited corrections and short reads", () => {
  const change = { ...story, claims: [{kind: "correction" as const, text:"New", sources:["a"]}] };
  const filter = { ...initialRefinements, updated:true, short:true, corrections:true };
  expect(refinementCount(filter)).toBe(3);
  expect(refineEdition([story, change], profile, filter)).toEqual([change]);
  expect(refineEdition([change], empty, filter)).toEqual([]);
  expect(refineEdition([{...change, summary:"long ".repeat(600)}], profile, filter)).toEqual([]);
  expect(refineEdition([{...change, sources:[]}], profile, filter)).toEqual([]);
});

it("counts each matching story once per language and excludes social leads", () => {
  const repeated = {...story, sources: [story.sources[0], story.sources[0], {...story.sources[0], lang:"fr", social:true}]};
  expect([...choiceCounts([repeated], "language")]).toEqual([["it", 1]]);
  expect([...choiceCounts([repeated, other], "topic")]).toEqual([["Energy", 1], ["Research", 1]]);
});

it("keeps a canonical topic through a change in interface language", () => {
  const local = {...story, topic_key: "energy", topic:"Energia"};
  const translated = {...story, topic_key: "energy", topic:"Énergie"};
  expect([...choiceCounts([local, translated], "topic")]).toEqual([["energy",2]]);
  expect(refineEdition([translated], empty, {...initialRefinements,topic:"energy"})).toEqual([translated]);
});

it("filters market desks by stable key without losing Economy or doubling counts", () => {
  const market = {...story, topic_key: "Markets", topic: "Mercati",
    tag_keys: ["Markets", "Personal finance", "Economy"], tags: ["Mercati", "Finanza personale", "Economia"]};
  const items = [market, other];
  expect(topicLabels(items).get("Personal finance")).toBe("Finanza personale");
  const counts = choiceCounts(items, "topic");
  for (const topic of market.tag_keys) {
    expect(counts.get(topic)).toBe(1);
    expect(refineEdition(items, empty, {...initialRefinements, topic, language:"it"})).toEqual([market]);
  }
  expect(refineEdition(items, empty, {...initialRefinements, topic:"Commodities"})).toEqual([]);
});

it("unions topics while requiring independent filter conditions",()=>{
  const base=[story,other];
  const f={...initialRefinements,topic:story.topic,extraTopics:[other.topic]};
  expect(refineEdition(base,empty,f)).toEqual(base);
  const translated={...other,sources:[...other.sources,{...story.sources[0],id:"b",lang:"es",primary:true}]};
  expect(refineEdition([...base,translated],empty,{...f,primary:true,multilingual:true})).toEqual([translated]);
  expect(refineEdition([{...translated,sources:translated.sources.map(s=>({...s,context_only:true}))}],empty,{...f,primary:true})).toEqual([]);
});

it("suggests the one filter that empties the list, with the stories it brings back", () => {
  const news: Story[] = [story, { ...story, id: "wind" }, { ...other, country: "ES" }];
  const none = { country: "all", multiOnly: false, refinements: initialRefinements };
  const suggest = (changes: Partial<typeof none>) =>
    relaxations(news, empty, { ...none, ...changes }).map(({ field, count }) => [field, count]);
  // Energy is only reported in Italy.
  const energy = { ...initialRefinements, topic: "Energy" };
  expect(suggest({ country: "ES", refinements: energy })).toEqual([["country", 2], ["topic", 1]]);
  expect(suggest({ multiOnly: true })).toEqual([["multiOnly", 3]]);
  // Two topics widen each other. Drop both, not one.
  const topics = { ...energy, topic: "Culture", extraTopics: ["Health"] };
  const [choice] = relaxations(news, empty, { ...none, refinements: topics });
  expect(choice).toMatchObject({ field: "topic", count: 3, next: { refinements: { topic: "", extraTopics: [] } } });
  // Two empty filters at once have no single way out.
  expect(suggest({ multiOnly: true, refinements: { ...initialRefinements, corrections: true } })).toEqual([]);
});
