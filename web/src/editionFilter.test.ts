import { describe, expect, it } from "vitest";
import type { Story } from "./data";
import { estimatedSeconds, initialRefinements, refineEdition, refinementCount } from "./editionFilter";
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
