import { expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { Article, FactCheck, Story } from "./data";
import { translate } from "./i18n";
import { ReferenceDirectory } from "./ReferenceDirectory";
import { Verification } from "./Verification";
import { initialReports, reportRows } from "./ReportList";
import { Evidence, SourceReading } from "./Reader";

const original: Article = {
  id: "original", outlet: "Diario", lang: "es", title: "El nuevo parque", origin: "Diario",
  text: "Extracto", byline: "Ana", date: "2026-03-21", url: "https://example.org", social: false,
};
const refs = [
  { ...original, id: "unknown", date: "", lang: "de" },
  original,
  { ...original, id: "new", text: " ", published_at: "2026-03-21T13:00:00Z" },
  { ...original, id: "post", social: true },
  { ...original, id: "timeline" },
];

it("sorts reports stably without renumbering or losing external citations", () => {
  const view = reportRows(refs, 4, "timeline", { ...initialReports, newest: true });
  expect(view.matches.map(s => view.index.get(s.id))).toEqual([2, 1, 0]);
  expect(view.rows.at(-1)?.id).toBe("post");
  expect(view.pinned?.id).toBe("timeline");
  expect(view.originals).toHaveLength(3);
  expect(reportRows(refs, 4, "", initialReports).matches).toEqual(refs.slice(0, 3));
});

it("combines language, headline or publisher and excerpt filters while pinning an excluded citation", () => {
  for (const query of [" DIARIO ", "PARQUE", "Parque Diário"]) {
    const view = reportRows(refs, 4, "new", { ...initialReports, query, language: "es", only: true });
    expect(view.matches).toEqual([original]);
    expect(view.pinned?.id).toBe("new");
  }
  expect(reportRows(refs, 4, "", { ...initialReports, query: "unknown" }).matches).toEqual([]);
});

it("keeps compact excerpts folded and blocks unsafe links in each edition language", () => {
  for (const lang of ["en", "es", "it", "fr", "de"] as const) {
    const html = renderToStaticMarkup(<Evidence compact index={0} lang={lang}
      s={{ ...original, local_only: true, url: "https://me:password@example.org" }}/>);
    expect(html).toContain("Diario");
    expect(html).toContain("Ana");
    expect(html).toContain("<details>");
    expect(html).not.toContain("href=");
    expect(html).not.toContain("password");
  }
});

it("orders reports without moving missing timestamps first and scopes text lookup",()=>{
 expect(reportRows(refs,4,"",{...initialReports,oldest:true}).matches.map(s=>s.id)).toEqual(["original","new","unknown"]);
 expect(reportRows(refs,4,"",{...initialReports,cited:true,query:"Ana"},["original"]).matches).toEqual([original]);
 expect(reportRows(refs,4,"",{...initialReports,query:"extracto"}).matches).toEqual([]);
 expect(reportRows(refs,4,"",{...initialReports,query:"extracto",excerpts:true}).matches).toHaveLength(2);
});

import {uniqueFigures} from "./ReportList";
it("compares decimal amounts as units",()=>{
 expect(uniqueFigures({...original,text:"3,5% and 4 km"},{...original,text:"3.5% and 5 km"})).toEqual(["4 km"]);
});

it("names every source link by its report and announces the new tab", () => {
  const other = { ...original, id: "second", title: "Il ponte" };
  const story = { id: "one", directory: "camera", sources: [original, other] } as Story;
  for (const lang of ["it", "de"] as const) {
    const html = renderToStaticMarkup(<>
      <SourceReading lang={lang} sources={[original, other]}
        items={[original, other].map(s => ({ id: s.id, text: s.text, headline: false, translated: true }))}/>
      <Verification lang={lang} sources={[original, other]} check={{ status: "documented", fact: "Fact", checked_at: "2026-03-21T13:00:00Z",
        proofs: [original, other].map(s => ({ source: s.id, basis: "document", passage: s.text, translated: false })) } as FactCheck}/>
      <ReferenceDirectory lang={lang} story={story}/>
    </>);
    const names = [...html.matchAll(/<a [^>]*target="_blank"[^>]*>(.*?)<\/a>/g)].map(m => m[1].replace(/<[^>]*>/g, ""));
    expect(names).toHaveLength(5);
    expect(new Set(names.slice(0, 2)).size).toBe(2);
    expect(new Set(names.slice(2, 4)).size).toBe(2);
    for (const name of names) expect(name).toContain(translate(lang)("newWindow"));
  }
});

it("lists event reporting once while preserving timeline citations and their scope", () => {
  const other = {...original, id:"second-outlet"};
  const related = [original, refs[4], other, other];
  const view = reportRows(refs, 2, "", initialReports, ["original"], related);
  expect(view.rows.map(s=>s.id)).toEqual(["unknown","original","timeline","second-outlet"]);
  expect(view.index.get("timeline")).toBe(4);
  expect(view.index.get("original")).toBe(1);
  const cited = reportRows(refs, 2, "", {...initialReports,cited:true}, ["original"], related);
  expect(cited.rows).toEqual([original]);
  expect(refs).toHaveLength(5);
});
