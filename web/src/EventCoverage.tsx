import { useState } from "react";
import { developmentTime, published, storyDate, type Story, type Language } from "./data";
import { lastRead, type Profile } from "./profile";
import { editionCopy } from "./editionCopy";
import { unfinished } from "./progress";

export type Coverage = {
  lead: Story;
  members: Story[];
  developments: Story[];
  updates: Story[];
  highlight?: Story;
  outlets: number;
  articles: number;
  caughtUp: boolean;
};

function buckets(rows: Story[], field: "key" | "step") {
  const groups = new Map<string, Story[]>();
  for (const story of rows) {
    const key = story.episode?.[field];
    if (!key) continue;
    const group = groups.get(key);
    if (group) group.push(story);
    else groups.set(key, [story]);
  }
  return groups;
}

// Prefer a concise headline when several outlets support each account.
function mainReport(reports: Story[]) {
  const support = (s: Story) => new Set(s.sources.filter(r => !r.social).map(r => r.outlet.toLowerCase())).size;
  return reports.reduce((best,s) => {
    if (s.date !== reports[0].date) return best;
    const count = support(s), previous = support(best);
    return count > previous || (count === previous && count > 1 && s.title.length < best.title.length) ? s : best;
  });
}

export function coverageIndex(rows: Story[], profile: Profile, editionDay?: string | null) {
  const result = new Map<string, Coverage>();
  for (const [key, members] of buckets(rows, "key")) {
    if (members.length < 2) continue;
    const stamp = new Map(members.map(s => [s, published(s)]));
    members.sort((a,b) => stamp.get(b)! - stamp.get(a)!);
    // Keep overnight coverage accessible without replacing yesterday's
    // selected story or making its completed slot unread again.
    const dated = editionDay ? members.filter(s => s.date <= editionDay) : members;
    const active = dated.length ? dated : members;
    const cursor = Math.max(...active.map(s => lastRead(profile,s)?.at ?? -Infinity));
    const steps = buckets(active, "step");
    // The lead supplies the step. An unrelated later source on its card
    // must not change when readers first encountered that development.
    const firstSeen = (reports: Story[]) => Math.min(...reports.map(developmentTime));
    const chronological = [...steps.values()].map(reports => ({reports, at:firstSeen(reports)}))
      .sort((a,b) => b.at-a.at);
    const developments: Story[] = [], updates: Story[] = [];
    // Sort developments by their first appearance. Keep the report archive
    // newest first, including reprints and superseded preliminary accounts.
    for (const {reports} of chronological) {
      const revised = reports.find(s => {
        const previous = lastRead(profile,s);
        return previous && previous.version !== (s.read_version ?? s.version);
      });
      const first = reports[0];
      const {rank,step} = first.episode!;
      const superseded = ((step === "forecast" || step === "projection") && steps.has("result")) ||
        ((step === "death-" || step === "toll-") && [...steps.keys()].some(k => k !== step && k.startsWith(step)));
      if ((!rank || superseded) && !revised) continue;
      const representative = revised ?? (rank === 2 ? mainReport(reports) : first);
      developments.push(representative);
      if (revised || (Number.isFinite(cursor) &&
          !reports.some(s => lastRead(profile,s)?.version === (s.read_version ?? s.version))))
        updates.push(representative);
    }
    const lead = developments.find(s => s.episode!.rank === 2) ?? developments[0] ?? active[0];
    const sources = [...new Map(members.flatMap(s => s.sources)
      .filter(s => !s.social && !s.context_only).map(s => [s.id,s])).values()];
    const highlight = (Number.isFinite(cursor) ? updates : developments).find(s =>
      s.episode!.rank === 1 && s.id !== lead.id && s.title.trim() !== lead.title.trim());
    result.set(key, {lead,members,developments,updates,highlight,
      outlets: new Set(sources.map(s => s.outlet.toLowerCase())).size,
      articles: new Set(sources.map(s => s.id)).size, caughtUp: Number.isFinite(cursor) && !updates.length});
  }
  return result;
}

export function groupStories(rows: Story[], groups: Map<string,Coverage>, profile: Profile, unread: boolean, preferLatest = false, leads?: Set<string>) {
  const seen = new Set<string>();
  const result: Story[] = [];
  for (const story of rows) {
    const key = story.episode?.key;
    const group = key && groups.get(key);
    if (!key || !group) {
      if (!unread || lastRead(profile,story)?.version !== (story.read_version ?? story.version) || unfinished(profile,story))
        result.push(story);
    } else if (!seen.has(key)) {
      seen.add(key);
      const resume = group.members.find(s => unfinished(profile,s));
      // A newer report of the same step may be in another language.
      // Keep the edition's choice unless a different development supersedes it.
      const selected = leads && group.members.find(s=>leads.has(s.id));
      const latest = preferLatest ? group.developments[0] : undefined;
      const current = selected && (!latest || selected.date > latest.date ||
        (selected.date === latest.date && selected.episode?.step === latest.episode?.step)) ? selected : latest;
      if (!unread || !group.caughtUp || resume)
        result.push(resume ?? group.updates[0] ?? current ?? group.lead);
    }
  }
  return result;
}

export function CoverageLabel({group,lang}:{group:Coverage;lang:Language}) {
  const t = editionCopy(lang);
  return <span className="episode-label">
    {group.updates.length > 0 && <b>{t("episodeChanges")} · {group.updates.length}</b>}{" "}
    {group.developments.length>1 ? t("developments")+" "+group.developments.length : t("episodeOutlets")+" "+group.outlets} · {t("episodeReports")} {group.articles}
  </span>;
}

export function EventCoverage({group,lang,current,open,updates}:{
  group:Coverage;lang:Language;current:Story;open:(id:string)=>void;updates:Story[]
}) {
  const t=editionCopy(lang);
  const [tab,setTab]=useState(updates.length ? "onlyUpdates" : "");
  const [limit,setLimit]=useState(3);
  // The graph already links to each step. Preserve the archive for extra
  // reports and superseded steps, and the recap for returning readers.
  const archive = group.members.length > group.developments.length;
  if (!archive && !updates.length) return null;
  const tabs = { onlyUpdates: updates, allCoverage: archive ? group.members : [] };
  const rows=tabs[tab as keyof typeof tabs] ?? [];
  return <section className="event-coverage" aria-label={t("allCoverage")}>
    <div>{(Object.keys(tabs) as (keyof typeof tabs)[]).filter(k=>tabs[k].length>0).map(k=>
      <button key={k} aria-expanded={tab===k} onClick={()=>{setTab(tab===k?"":k);setLimit(8)}}>
        {t(k)} · {tabs[k].length}
      </button>)}</div>
    {rows.slice(0,limit).map(s=><button key={s.id} className="event-report" disabled={s.id===current.id} onClick={()=>open(s.id)}>
      <small>{[storyDate(s,lang),s.sources[0]?.outlet].filter(Boolean).join(" · ")}</small>
      <span lang={s.display_lang || s.sources[0]?.lang}>{s.title}</span>
    </button>)}
    {rows.length>limit && <button onClick={()=>setLimit(n=>n+12)}>{t("moreReports")}</button>}
  </section>;
}
