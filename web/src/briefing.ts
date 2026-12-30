import { fit, seconds, type Minutes } from "./desk";
import { international, type Story, type Budget } from "./data";
import { rank, reportKey,priority, threadIds, lastRead, type Profile } from "./profile";

// Reserve each distinct pinned country and an international slot before
// filling from learned preferences. Prefer one event per thread, but don't
// drop a pinned perspective just because a story crosses borders.
export function briefing(events: Story[], profile: Profile, limit = 5) {
  const { ordered, reasons } = rank(events, {
    ...profile,
    chronological: false,
  });
  const result: Story[] = [];
  const represented = new Set<string>();
  const reports = new Set<string>();
  const add = (story: Story | undefined) => {
    if (!story || result.length >= limit || result.includes(story)) return;
    if(reports.has(reportKey(story)) || story.episode && result.some(e=>e.episode?.key===story.episode?.key))return;
    reports.add(reportKey(story));
    result.push(story);
    for (const id of threadIds(story)) represented.add(id);
  };
  const distinct = (story: Story) =>
    !reports.has(reportKey(story)) && !represented.has(story.id) &&
    !threadIds(story).some((id) => represented.has(id));
  add(ordered.find(s=>priority(profile,s)===4));
  add(ordered.find(s=>priority(profile,s)===1));
  for (const country of [...new Set([...profile.pins, "WORLD"])]) {
    const choices = ordered.filter((s) =>
      country === "WORLD" ? international(s) : s.country === country,
    );
    add(choices.find(distinct) ?? choices[0]);
  }
  const discoveries = ordered.filter((s) => reasons.get(s.id) === "discover");
  if (!result.some((story) => discoveries.includes(story)))
    add(discoveries.find(distinct));
  // Give a fresh follow-up or a learned interest a place even with both
  // country pins enabled. Interest scores stay on the client.
  add(ordered.find((s) => distinct(s) && reasons.get(s.id) === "updates"));
  add(ordered.find((s) => distinct(s) && reasons.get(s.id) === "personal"));
  for (const story of ordered) if (distinct(story)) add(story);
  // Keep the editorial lead first if it was selected.
  return { stories: ordered.filter((s) => result.includes(s)), reasons };
}

export function timedBriefing(events: Story[], profile: Profile, minutes: Minutes) {
  // Reserve slots only for stories that can fit. If none fit, show the
  // shortest overrun from the entire edition, including lower-ranked stories.
  const eligible = events.filter((story) => seconds(story) <= minutes * 60);
  const choices = eligible.length ? eligible : fit(events, minutes);
  const { stories, reasons } = briefing(choices, profile, minutes);
  return { stories: fit(stories, minutes), reasons };
}

export function remaining(budget: Budget) {
  const total = Math.max(0, budget.limit - budget.spent);
  const ceiling = Math.floor((budget.limit * budget.automatic) / 100);
  return {
    total,
    manual: Math.max(0, budget.spent - budget.prepared),
    preparation: Math.max(0, Math.min(total, ceiling - budget.prepared)),
  };
}

export function coverage(story: Story) {
  return story.sources.map((source) => ({
    source,
    shared: story.sources.some(
      (s) => s.id !== source.id && s.origin === source.origin,
    ),
    kinds: [
      ...new Set(
        story.claims
          .filter((claim) => claim.sources.includes(source.id))
          .map((claim) => claim.kind),
      ),
    ],
  }));
}

export function development(profile: Profile, story: Story) {
  const last = lastRead(profile, story);
  if (!last) return { label: "followUp" as const, count: 0 };
  const count = story.sources.filter((s) => !last.ids.includes(s.id)).length;
  return {
    label: count ? ("newSource" as const) : ("changed" as const),
    count,
  };
}
