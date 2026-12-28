import { useState } from "react";
import { published, type Story, type Language } from "./data";
import { lastRead, type Profile } from "./profile";
import { editionCopy } from "./editionCopy";
import { unfinished } from "./progress";

type Coverage = {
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

// Keep individual cursors intact. A newly syndicated report for a known
// development does not advance its first publication time.
export function coverageIndex(rows: Story[], profile: Profile) {
  const result = new Map<string, Coverage>();
  for (const [key, members] of buckets(rows, "key")) {
    if (members.length < 2) continue;
    const stamp = new Map(members.map(s => [s, published(s)]));
    members.sort((a,b) => stamp.get(b)! - stamp.get(a)!);
    const cursor = Math.max(...members.map(s => lastRead(profile,s)?.at ?? -Infinity));
    const known = new Set(members.filter(s => stamp.get(s)! <= cursor).map(s => s.episode!.step));
    const developments: Story[] = [], updates: Story[] = [];
    for (const reports of buckets(members, "step").values()) {
      const revised = reports.find(s => {
        const previous = lastRead(profile,s);
        return previous && previous.version !== (s.read_version ?? s.version);
      });
      const read = reports.some(s => lastRead(profile,s)?.version === (s.read_version ?? s.version));
      const first = reports[0];
      if (!first.episode!.rank && !revised) continue;
      // Keep the best-covered account of the core fact on its latest day.
      // A revision always wins. On equal coverage retain the newer account.
      const support = (s: Story) => new Set(s.sources.filter(r => !r.social).map(r => r.outlet.toLowerCase())).size;
      const main = first.episode!.rank === 2 ? reports.reduce((best,s) =>
        s.date === first.date && support(s) > support(best) ? s : best) : first;
      developments.push(revised ?? main);
      const step = first.episode!.step;
      const superseded = (step === "forecast" && known.has("result")) ||
        ((step === "death-" || step === "toll-") && [...known].some(k => k !== step && k.startsWith(step)));
      if (revised || (Number.isFinite(cursor) && !read && !superseded && stamp.get(reports[reports.length-1])! > cursor))
        updates.push(revised ?? main);
    }
    const lead = developments.find(s => s.episode!.rank === 2) ?? developments[0] ?? members[0];
    const sources = members.flatMap(s => s.sources).filter(s => !s.social);
    const highlight = (Number.isFinite(cursor) ? updates : developments).find(s =>
      s.episode!.rank === 1 && s.id !== lead.id && s.title.trim() !== lead.title.trim());
    result.set(key, {lead,members,developments,updates,highlight,
      outlets: new Set(sources.map(s => s.outlet.toLowerCase())).size,
      articles: new Set(sources.map(s => s.id)).size, caughtUp: Number.isFinite(cursor) && !updates.length});
  }
  return result;
}

export function groupStories(rows: Story[], groups: Map<string,Coverage>, profile: Profile, unread: boolean) {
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
      if (!unread || !group.caughtUp || resume)
        result.push(resume ?? group.updates[0] ?? group.lead);
    }
  }
  return result;
}

export function CoverageLabel({group,lang}:{group:Coverage;lang:Language}) {
  const t = editionCopy(lang);
  return <span className="episode-label">
    {group.updates.length > 0 && <b>{t("episodeChanges")} · {group.updates.length} · </b>}
    {t("episodeOutlets")} {group.outlets} · {t("episodeReports")} {group.articles}
  </span>;
}

export function EventCoverage({group,lang,current,open}:{
  group:Coverage;lang:Language;current:Story;open:(id:string)=>void;
}) {
  const t=editionCopy(lang);
  // Reading this report advances the cursor. Keep this visit's recap open
  // while resolving headlines only from the currently visible edition.
  const [atOpen] = useState(() => new Set(group.updates.map(s => s.id)));
  const recap = group.members.filter(s => atOpen.has(s.id));
  const updates = recap.filter(s => s.id !== current.id);
  const [tab,setTab]=useState(updates.length ? "onlyUpdates" : "");
  const [limit,setLimit]=useState(3);
  const tabs = { onlyUpdates: updates,
    developments: group.developments.length > 1 ? group.developments : [],
    allCoverage: group.members };
  const rows=tabs[tab as keyof typeof tabs] ?? [];
  return <section className="event-coverage" aria-label={t("allCoverage")}>
    <CoverageLabel group={{...group,updates:recap}} lang={lang}/>
    <div>{(Object.keys(tabs) as (keyof typeof tabs)[]).filter(k=>tabs[k].length>0).map(k=>
      <button key={k} aria-expanded={tab===k} onClick={()=>{setTab(tab===k?"":k);setLimit(8)}}>
        {t(k)} · {tabs[k].length}
      </button>)}</div>
    {rows.slice(0,limit).map(s=><button key={s.id} className="event-report" disabled={s.id===current.id} onClick={()=>open(s.id)}>
      <small>{s.date} · {s.sources[0]?.outlet}</small>
      <span lang={s.display_lang || s.sources[0]?.lang}>{s.title}</span>
    </button>)}
    {rows.length>limit && <button onClick={()=>setLimit(n=>n+12)}>{t("moreReports")}</button>}
  </section>;
}
