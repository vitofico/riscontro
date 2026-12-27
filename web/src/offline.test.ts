import { expect, it } from "vitest";
import { date, type Article, type Story } from "./data";
import { offlineEdition } from "./offline";

const now = new Date("2026-03-04T08:09:10Z");
const report: Article = {
  id: "current",
  lang: "es",
  outlet: "Diario",
  origin: "Diario",
  title: "Noticia",
  text: "",
  url: "https://example.org",
  social: false,
  date: "2026-03-01",
};
const saved: Story = {
  id: "today",
  country: "ES",
  date: report.date,
  topic: "Housing",
  title: "Vote <script>",
  summary: "",
  version: 1,
  timeline: ["prior"],
  sources: [
    report,
    { ...report, id: "post", social: true, outlet: "Social", lang: "de" },
  ],
  claims: [
    { kind: "correction", text: "Revised", sources: ["current", "earlier"] },
    { kind: "disputed", text: "Disputed", sources: ["current"] },
    { kind: "uncertain", text: "Unknown", sources: ["current"] },
    { kind: "correction", text: "Hidden", sources: ["post"] },
    { kind: "uncertain", text: "Unresolved", sources: ["absent"] },
  ],
};
const prior: Story = {
  ...saved,
  id: "prior",
  date: "2026-02-28",
  title: "Earlier",
  timeline: [],
  claims: [],
  sources: [
    { ...report, id: "earlier", outlet: "Journal", lang: "fr" },
    { ...report, id: "extra", lang: "it" },
  ],
};

it("indexes resolved claims and only the history actually cited", () => {
  const html = offlineEdition([saved], [saved, prior], "en", true, now);
  const nav = html.split("<nav")[1].split("</nav>")[0];
  expect(html).toContain(
    "Publications 2 · Source languages 2 · Distinct reports 2",
  );
  expect(nav).toContain('<dt>ES</dt><dd><a href="#s0-1">');
  expect(nav).toContain('<dt>FR</dt><dd><a href="#s0-2">');
  expect(nav).not.toMatch(/<dt>(DE|IT)<\/dt>|<script>/);
  expect(nav).toContain("Vote &lt;script&gt;");
  const labels = ["Correction", "Disputed points", "Open questions"];
  for (const [i, label] of labels.entries())
    expect(nav).toContain(`<dt>${label}</dt><dd><a href="#c0-${i + 1}">`);
  for (const [, anchor] of nav.matchAll(/href="#([^"]+)"/g))
    expect(html.split(`id="${anchor}"`)).toHaveLength(2);
  expect(html).not.toMatch(/Hidden|Unresolved/);
});

it("orders localized story dates by day and counts shared reports once", () => {
  for (const lang of ["it", "es", "en", "de", "fr"] as const) {
    const html = offlineEdition([saved, prior], [saved, prior], lang, true, now);
    const nav = html.split("<nav")[1].split("</nav>")[0];
    const first = nav.indexOf(`<dt>${date(prior.date, lang)}</dt>`);
    expect(first).toBeGreaterThan(-1);
    expect(nav.indexOf(`<dt>${date(saved.date, lang)}</dt>`)).toBeGreaterThan(first);
    expect(nav.match(/<dt>FR<\/dt><dd>.*?<\/dd>/g)).toHaveLength(1);
    expect(nav).not.toContain('href="#s1-1"');
    expect(html).not.toContain("undefined");
    if (lang === "en")
      expect(html).toContain(
        "Publications 2 · Source languages 3 · Distinct reports 3",
      );
  }
});

it("honors current-only exports, omits empty directories and escapes language metadata", () => {
  const restricted = {
    ...saved,
    sources: [{ ...report, lang: 'es"><img>', local_only: true }],
    claims: [saved.claims[0]],
  };
  const html = offlineEdition([restricted], [restricted, prior], "en", true, now, {
    current: true,
    noTime: true,
    noUrls: true,
  });
  expect(html).toContain(
    "Publications 1 · Source languages 1 · Distinct reports 1",
  );
  expect(html).toContain("<dt>ES&quot;&gt;&lt;IMG&gt;</dt>");
  expect(html).not.toMatch(
    /<img|<script|example.org|Journal|Revised|Corrections and open issues|Noticia|Vote|08:09:10/i,
  );
});

it("excludes claims citing personal reports and unverifiable related summaries", () => {
  const personal = { ...saved, sources: [{ ...report, local_only: true }] };
  const hidden = offlineEdition([personal], [personal], "en", true, now);
  expect(hidden).not.toContain("Disputed</p>");
  expect(hidden).not.toContain('id="c0-');
  const related = { ...saved, summary_kind: "related", summary: "Private summary" };
  expect(offlineEdition([related], [related], "en", true, now)).not.toContain("Private summary");
});

it("rehearses a saved source withdrawal across a refreshed export",()=>{
  const retired={...report,title:"Retired heading",text:"Retired paragraph"};
  const old={...saved,sources:[retired],summary:retired.text};
  expect(offlineEdition([old],[old],"en",true,now)).toContain(retired.text);
  const refreshed={...old,sources:[{...retired,local_only:true}],claims:[]};
  const document=offlineEdition([refreshed],[refreshed],"en",true,now);
  expect(document).not.toContain(retired.text);
  expect(document).not.toContain(retired.title);
  expect(document).toContain(retired.outlet);
  expect(document).toContain(retired.id);
});

it("links to the first saved item and escapes custom titles for print",()=>{
 const html=offlineEdition([saved],[saved],"en",true,now,{editionTitle:"Title <img>",printPages:true});
 expect(html).toContain("<title>Title &lt;img&gt;</title>");
 expect(html).toContain("break-before:page");
 expect(html.indexOf('href="#story-')).toBeLessThan(html.indexOf('<nav'));
 expect(html).toContain("Snapshot.");
});

import {matchesDownload} from "./offline";
it("checks file contents beyond the first block, including same-sized edits",async()=>{
  const text="X".repeat(65536);
  const expected=new Blob([text+"A"]);
  expect(await matchesDownload(expected,new Blob([text+"A"]))).toBe(true);
  expect(await matchesDownload(expected,new Blob([text+"B"]))).toBe(false);
  expect(await matchesDownload(expected,new Blob([text]))).toBe(false);
});
