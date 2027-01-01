import { readingLabels } from "./readingLabels";
import { passageDraft } from "./PassageActions";
import { expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { calendarDay, type Article, type Story, type Claim } from "./data";
import { translate } from "./i18n";
import { Ask, Claims, Evidence, SourceReading } from "./Reader";
import { ExportSaved } from "./ExportSaved";
import { SocialDesk } from "./SocialDesk";
import { AskEdition, WatchSettings } from "./coverageTools";
import { WatchConflict } from "./WatchConflict";
import { Settings } from "./Settings";
import { settingsText } from "./settingsCopy";
import { empty } from "./profile";
import { readerCopy } from "./readerCopy";
import { offlineEdition, downloadSaved } from "./offline";
import { indexReports, evidenceFor, paragraphs } from "./readerEvidence";

const source: Article = {
  id: "ref",
  outlet: "Actualidad",
  lang: "es",
  social: false,
  date: "2026-03-01",
  url: "https://example.org",
  text: "Uno\r\n\r\n Dos",
  title: "La votación",
  origin: "News",
};
const claim: Claim = { kind: "agreement", text: "Readers", sources: ["ref"] };
const story: Story = {
  id: "vote",
  country: "ES",
  title: source.title,
  summary: source.title,
  topic: "<tag>",
  version: 3,
  date: source.date,
  claims: [claim, claim],
  sources: [source],
  timeline: [],
};
const now = new Date("2026-12-01T01:02:03Z");

const idle = {
  busy: false, token: "", onBudget: () => {}, run: () => {}, allowed: () => false,
  api: async () => { throw new Error("unexpected request"); },
};

it("shows web choice and cost before starting a reading and keeps timing in options", () => {
  const html = renderToStaticMarkup(
    <Ask {...idle} lang="it" t={translate("it")} event={story} sources={[source]} managed jump={() => {}} />
  );
  const action = html.indexOf('class="read-article"');
  const options = html.indexOf('<details class="explore"');
  expect(action).toBeGreaterThan(0);
  expect(html.slice(0, action)).toContain('class="research-switch"');
  expect(html.slice(0, action)).toContain("1 richiesta IA");
  expect(html.slice(action, options)).toContain("Approfondisci");
  expect(html.indexOf("45 secondi")).toBeGreaterThan(options);
  expect(html.slice(options, html.indexOf("</details>", options))).toContain("45 secondi");
});

it("keeps labels and citation IDs local when two research panels share a story", () => {
  const html = renderToStaticMarkup(<>
    {["one-", "two-"].map(prefix => (
      <div key={prefix}>
        <Ask prefix={prefix} lang="en" t={translate("en")} event={story} sources={[source]}
          jump={() => {}} {...idle} />
        <Claims group="answer-ref" prefix={prefix} lang="en" t={translate("en")}
          claims={[claim]} sources={[source]} jump={() => {}} />
      </div>
    ))}
  </>);
  for (const prefix of ["one-", "two-"]) {
    expect(html).toContain('for="' + prefix + 'story-question"');
    expect(html).toContain('id="' + prefix + 'story-question"');
    expect(html).toContain('aria-describedby="' + prefix + 'question-notice"');
    expect(html).toContain('id="' + prefix + 'answer-ref-0-0"');
  }
  const ids = [...html.matchAll(/ id="([^"]+)"/g)].map(match => match[1]);
  expect(new Set(ids).size).toBe(ids.length);
});

it("masks sensitive story previews even inside collapsed controls and warns before exporting", () => {
  const title = "Child died in accident";
  const events = [{ ...story, title, sources: [{ ...source, title }] }];
  const posts = [{ ...source, id: "post", social: true, related: [story.id] }];
  for (const lang of ["en", "es", "it", "fr", "de"] as const) {
    const props = { lang, events, choose: () => {}, soften: true };
    const html = renderToStaticMarkup(<>
      <SocialDesk {...props} posts={posts} explore={() => null} />
      <WatchSettings {...props} watch={["accident"]} change={() => {}}
        hidden={false} hide={() => {}} unseen={() => true} />
      <ExportSaved {...props} stories={events} live onDownload={() => {}} />
    </>);
    expect(html).not.toContain(title);
    // The change manifest must mask its copy of the title too.
    expect(html.split(translate(lang)("clipWatch"))).toHaveLength(5);
    expect(html).toContain(readerCopy(lang)("fullExport"));
    const plain = renderToStaticMarkup(<SocialDesk {...props} soften={false}
      posts={posts} explore={() => null} />);
    expect(plain).toContain(title);
  }
});

it("does not describe automatic retrieval as a selection of eight stories", () => {
  const feed = Array.from({ length: 10 }, (_, i) => ({ ...story, id: String(i) }));
  const html = renderToStaticMarkup(<AskEdition {...idle} scope="Edition"
    lang="en" feed={feed} events={feed} hidden={false} choose={() => {}} query="" />);
  expect(html).toContain(translate("en")("retrievalNote"));
  expect(html).not.toContain(readerCopy("en")("selection"));
  expect(html).not.toContain("8/10");
});

it("indexes first occurrences and rejects missing and social support", () => {
  const sources = [
    source,
    { ...source, title: "Other" },
    { ...source, id: "social", social: true },
  ];
  const index = indexReports(sources);
  expect(evidenceFor(claim, sources, index)).toEqual([{ index: 0, source }]);
  for (const ids of [[], ["ref", "missing"], ["social"]])
    expect(evidenceFor({ ...claim, sources: ids }, sources, index)).toBeNull();
  expect(paragraphs("a\r\n \r\n\r\nb")).toEqual(["a", "b"]);
});

it("groups claims, preserves citation anchors and suppresses unresolved text in all locales", () => {
  for (const lang of ["en", "es", "it"] as const) {
    const html = renderToStaticMarkup(
      <Claims
        t={translate(lang)}
        lang={lang}
        group="claim-ref"
        claims={[
          ...story.claims,
          {
            ...claim,
            kind: "correction",
            sources: ["x"],
            text: "Never display",
          },
        ]}
        sources={[source]}
        jump={() => {}}
      />,
    );
    expect(html.match(/<h3>/g)).toHaveLength(2);
    expect(html).toContain('id="claim-ref-1-0"');
    expect(html).toContain('aria-controls="claim-ref-text-1"');
    expect(html).toContain('id="claim-ref-text-1"');
    expect(html).not.toContain("Never display");
    expect(html).toContain("Actualidad");
    expect(html).toContain(translate(lang)("correction"));
  }
  const html = renderToStaticMarkup(
    <Evidence lang="en" index={0} s={{ ...source, url: "javascript:bad()" }} />,
  );
  expect(html).toContain('<p data-passage="original">Uno</p><p data-passage="original">Dos</p>');
  expect(html).toContain("Invalid or blocked link");
  expect(html).not.toContain("javascript:");
});

it("keeps all fragments resolvable across saved events and drops non-public material", () => {
  const old = {
    ...story,
    id: "older",
    title: "Old report",
    sources: [{ ...source, id: "before" }],
    claims: [],
  };
  const saved = {
    ...story,
    timeline: ["older"],
    summary_kind: "related",
    summary: "Earlier context",
    claims: [
      ...story.claims,
      { ...claim, sources: ["before"] },
      { ...claim, sources: ["absent"], text: "No claims" },
      { ...claim, text: "Not public", kind: "private" as Claim["kind"] },
    ],
  };
  const html = offlineEdition([saved, old], [old, saved], "en", false, now);
  for (const [, anchor] of html.matchAll(/href="#([^"]+)"/g))
    expect(html.split('id="' + anchor + '"')).toHaveLength(2);
  expect(html).toContain('href="#c0-1"');
  expect(html).toContain('href="#c0-2"');
  expect(html).toContain("Comparisons omitted for missing evidence · 1");
  expect(html).not.toMatch(/<tag>|No claims|Not public/);
  expect(html).toContain('lang="es"');
  expect(html).toContain(now.toISOString());
  expect(html).toContain("Earlier context");
  expect(html.match(/Demo edition/g)).toHaveLength(3);
  const reordered = offlineEdition([old, saved], [old, saved], "en", true, now);
  for (const [, anchor] of html.matchAll(/<article id="([^"]+)"/g))
    expect(reordered).toContain('<article id="' + anchor + '"');
  const restricted = offlineEdition([saved], [old, saved], "en", true, now, {
    current: true,
    noTime: true,
    noUrls: true,
  });
  expect(restricted).not.toMatch(
    /Old report|Earlier context|example.org|01:02:03/,
  );
  expect(restricted).toContain(calendarDay(now.getTime()));
  expect(restricted).not.toContain(now.toLocaleString("en"));
  expect(restricted).toContain('href="#s0-1"');
  expect(restricted).toContain("Comparisons omitted for missing evidence · 2");
});
it("avoids event lookups when all claims resolve locally", () => {
  const unused = {
    ...story,
    get sources(): Article[] {
      throw Error("unrelated");
    },
    id: "other",
  };
  expect(
    offlineEdition(
      [{ ...story, timeline: ["other"] }],
      [unused],
      "en",
      true,
      now,
    ),
  ).toContain("Readers");
});
it("revokes a failed download handle and removes its detached element", () => {
  const link = {
    click: () => {
      throw Error("blocked");
    },
    remove: vi.fn(),
  };
  vi.stubGlobal("document", {
    createElement: () => link,
    body: { append: vi.fn() },
  });
  const revoke = vi.spyOn(URL, "revokeObjectURL");
  try {
    expect(() =>
      downloadSaved([story], [story], "en", false, { neutral: true }),
    ).toThrow("blocked");
    expect(revoke).toHaveBeenCalledTimes(1);
    expect(link.remove).toHaveBeenCalledTimes(1);
    expect(link).toMatchObject({ download: "riscontro.html" });
  } finally {
    vi.unstubAllGlobals();
    revoke.mockRestore();
  }
});

import { localVoices, narration, passages } from "./speech";
it("chooses a matching local report, removes headline echoes and counts only local languages", () => {
  const en = { lang: "en-US", localService: true },
    es = { lang: "es_ES", localService: true },
    remote = { lang: "es", localService: false };
  const voices = [remote, en, es, { ...es, lang: "es-MX" }];
  expect(localVoices(voices).get("es")).toBe(es);
  const current = {
    ...story,
    sources: [
      { ...source, id: "eng", lang: "en", title: "English" },
      { ...source, title: "¿Votación?", text: "¿Votación? Detalles." },
    ],
  };
  const [item] = narration([current], "es", voices);
  expect(item.voice).toBe(es);
  expect(item.text.match(/Votación/g)).toHaveLength(1);
  expect(item.text).not.toContain("?.");
  expect(item.text).toContain("Detalles.");
  expect(narration([current], "it", voices, true)).toHaveLength(0);
});
it("splits local passages at sentence boundaries and caps long unbroken words", () => {
  const chunks = passages("Hello! Why? " + "😃".repeat(421), "en");
  expect(chunks.slice(0, 2)).toEqual(["Hello!", "Why?"]);
  expect(chunks.slice(2).map((chunk) => [...chunk].length)).toEqual([
    180, 180, 61,
  ]);
});
it("withholds unresolved summaries and includes only sourced corrections in extended mode", () => {
  const voice = { lang: "en-US", localService: true };
  const current: Story = {
    ...story,
    claims: [
      { ...claim, kind: "overview", text: "Summary" },
      { ...claim, kind: "correction", text: "Update" },
      {
        ...claim,
        kind: "disputed",
        sources: ["absent"],
        text: "Never display",
      },
    ],
  };
  const [item] = narration([current], "en", [voice], false, true);
  expect(item.text.indexOf("Update")).toBeLessThan(
    item.text.indexOf("Summary"),
  );
  expect(item.text).not.toContain("Never display");
  expect(narration([{ ...current, sources: [] }], "en", [voice])).toHaveLength(
    0,
  );
});

it("uses the displayed French or German story for narration and keeps Spanish evidence in the export", () => {
  for (const lang of ["fr", "de"] as const) {
    const localized = {
      ...story,
      display_lang: lang,
      title: lang === "fr" ? "Le vote" : "Die Abstimmung",
      summary: lang === "fr" ? "Le résultat" : "Das Ergebnis",
    };
    const html = offlineEdition([localized], [localized], lang, true, now);
    expect(html).toContain(`lang="${lang}">${localized.title}`);
    expect(html).toContain(`lang="${lang}">${localized.summary}`);
    expect(html).toContain(`lang="es">${source.title}`);
    expect(html).not.toContain("undefined");
    const [item] = narration([localized], lang, [
      { lang, localService: true },
      { lang: "es", localService: true },
    ]);
    expect(item.text).toContain(localized.title);
    expect(item.text).toContain(localized.summary);
    expect(item.voice.lang).toBe(lang);
  }
});

it("keeps personal RSS publisher links without exporting their headline", () => {
  const restricted = {
    ...story,
    title: "Translated private title",
    summary: "Hidden context",
    claims: [],
    sources: [{ ...source, local_only: true }],
  };
  const html = offlineEdition([restricted], [restricted], "en", true, now);
  expect(html).toContain("Actualidad");
  expect(html).toContain("https://example.org");
  for (const hidden of [
    source.title,
    "Translated private title",
    "Hidden context",
    "Uno",
  ])
    expect(html).not.toContain(hidden);
});

it("groups interleaved outlet details without moving citation IDs", () => {
  const point = { ...claim, kind: "emphasis" as const };
  const html = renderToStaticMarkup(
    <Claims t={translate("it")} lang="it" group="claim-ref"
      claims={[point, claim, { ...point, text: "Second point" }]}
      sources={[source]} jump={() => {}} />,
  );
  expect(html.match(/data-claim="emphasis"/g)).toHaveLength(1);
  expect(html).toContain("Cosa aggiunge ogni fonte");
  expect(html).toContain('id="claim-ref-2-0"');
  expect(html).toContain("<summary>Actualidad</summary>");
});

it("limits selected text to the request size without breaking emoji", () => {
  for (const lang of ["it", "en", "es", "de", "fr"] as const) {
    const draft = passageDraft("🌅".repeat(1200), lang, 1);
    expect([...draft].length).toBeLessThanOrEqual(1000);
    expect(draft).toMatch(/«🌅+…» $/u);
    expect(passageDraft("news", lang, 2)).toBe("«news» ");
  }
});

it("does not offer passage actions on private or social originals", () => {
  for (const flags of [{ local_only: true }, { social: true }]) {
    for (const compact of [false, true]) {
      const html = renderToStaticMarkup(
        <Evidence lang="en" index={0} compact={compact} s={{ ...source, ...flags }} />,
      );
      expect(html).toContain("Uno");
      expect(html).not.toContain("data-passage");
    }
  }
});

it("keeps a cited report but drops wording that cannot be found in the original", () => {
  const cited = {...claim, passages:[
    {source:"ref", text:"Uno"},
    {source:"ref", text:"Missing wording", translation:"Unsupported translation"},
    {source:"other", text:"Dos"},
  ]};
  const html = renderToStaticMarkup(
    <Ask {...idle} lang="en" t={translate("en")} event={story} sources={[source]} jump={()=>{}}
      conversations={new Map([[JSON.stringify([story.id, story.version]), [{
        question:"Read", article:true, coverage:"single", claims:[cited],
      }]]])} />
  );
  expect(html).toContain("<mark>Uno</mark>");
  expect(html).not.toContain("Missing wording");
  expect(html).not.toContain("Unsupported translation");
  expect(html.match(/class="cited-passage"/g)).toHaveLength(1);
  expect(html).toContain(source.title);
});

it("keeps claims with a private citation readable without passage tools", () => {
  for (const local_only of [false, true]) {
    const html = renderToStaticMarkup(
      <Claims t={translate("en")} lang="en" group="answer-ref"
        claims={[{ ...claim, sources: ["ref", "other"] }]}
        sources={[source, { ...source, id: "other", local_only }]} jump={() => {}} />,
    );
    expect(html).toContain(claim.text);
    expect(html.includes('data-passage="cited"')).toBe(!local_only);
  }
});

it.each(["it", "en", "es", "de", "fr"] as const)("keeps one article, contextual sections and verifiable sources in %s", lang => {
  const sources = [...story.sources, { ...source, id:"second", title:"Another report" }];
  const reports = [...sources, { ...source, id:"old", title:"An unrelated timeline item" }];
  const html = renderToStaticMarkup(
    <Ask {...idle} lang={lang} t={translate(lang)} event={{...story, sources}} sources={reports}
      preview={<p>Redundant preview</p>} jump={() => {}}
      conversations={new Map([[JSON.stringify([story.id, story.version]), [{
        question:"Read", article:true, coverage:"single", claims:[claim],
        sections:[{kind:"question", title:"Who voted?", claims:[{...claim, text:"The Senate",
          passages:[{source:"ref", text:"Uno"}, {source:"second", text:"Unrelated"}]}]}],
      }]]])} />
  );
  expect(html).toContain(readingLabels[lang].single);
  expect(html).not.toContain("Redundant preview");
  expect(html).toContain('<summary>Who voted?</summary>');
  expect(html).toContain('id="section-0-answer-ref-0-0"');
  expect(html).toContain(readingLabels[lang].cited);
  expect(html).toContain(readingLabels[lang].other);
  expect(html).toContain("Another report");
  expect(html).not.toContain("An unrelated timeline item");
  expect(html).not.toContain("Unrelated");
  expect(html).toContain('class="cited-passage"');
  expect(html.match(/class="sources-drawer"/g)).toHaveLength(1);
  expect(html.match(/class="ask-question"/g)).toHaveLength(1);
});

it.each(["it", "en", "es", "de", "fr"] as const)("keeps free evidence and hides paid actions when evidence is insufficient in %s", lang => {
  const event = {...story, id:"research-test"};
  for (const preflight of [true,false]) {
    const html = renderToStaticMarkup(
      <Ask {...idle} lang={lang} t={translate(lang)} event={{...event, insufficient:preflight}}
        sources={story.sources} jump={() => {}} conversations={preflight ? undefined :
          new Map([[JSON.stringify([event.id,event.version]), [{question:"Read", article:true, claims:[], insufficient:true}]]])} />
    );
    expect(html).toContain(readingLabels[lang].insufficient);
    expect(html).toContain('class="sources-drawer"');
    expect(html).toContain(source.title);
    expect(html).not.toContain('class="read-article"');
    expect(html).not.toContain('class="ask-question"');
  }
});

it("shows a linked official record without a numeric score and keeps uncertain details separate",()=>{
  const html=renderToStaticMarkup(<Claims t={translate("it")} lang="it" sources={[source]} jump={()=>{}}
    claims={[{...claim,verification:{status:"documented",fact:"Atto",detail:"Effetti incerti",checked_at:"2026-12-27T15:00:00Z",
      proofs:[{basis:"document",source:source.id,passage:"Decisione",translated:false}]}}]}/>);
  expect(html).toContain("<summary>Documentato</summary>");
  expect(html).toContain('href="https://example.org');
  expect(html).toContain("Effetti incerti");
  expect(html).not.toContain("/4");
});

it("shows the original decimal with a warning for rejected source previews",()=>{
  for(const lang of ["en","it"] as const){
    const html=renderToStaticMarkup(<SourceReading sources={[source]} lang={lang}
      items={[{id:source.id,headline:false,translated:false,text:"Tasa 10,5%",translation_withheld:true}]} />);
    expect(html).toContain("Tasa 10,5%");
    expect(html).toContain(lang==="en"?"Translation failed validation":"Traduzione non convalidata");
  }
});

it("names stories in a follow date conflict, with a date when the title is gone", () => {
  const html = renderToStaticMarkup(<WatchConflict lang="it" choices={[]} disabled={false} resolve={() => {}}
    dates={["vote", "gone", "lost"].map(id => ({ id: id + "-id", local: "2027-01-03", server: "" }))}
    story={id => id === "vote-id" ? { title: "Il voto" } : id === "gone-id" ? { date: "2026-12-20" } : {}} />);
  const legends = [...html.matchAll(/<legend>([^<]*)<\/legend>/g)].slice(1).map(m => m[1].replace(/^.*? · /, ""));
  expect(legends).toEqual(["Il voto", "Notizia 2 · 20 dic 2026", "Notizia 3"]);
});

it("labels the scheduled language and the watch regions in words", () => {
  const props = { lang: "de" as const, edition: { live: true, managed: true, route: "x", events: [], social: [],
    schedule: { hour: 5, lang: "it" as const }, budget: { limit: 1, spent: 0, automatic: 0, prepared: 0, reset: "2027-01-01T00:00:00Z" } } };
  const settings = renderToStaticMarkup(<Settings {...props} {...idle} profile={empty} account={false} patch={() => {}}
    forget={() => {}} setToken={() => {}} preferMulti={false} prioritize={() => {}} prompt={false} close={() => {}} update={() => {}}
    changeLanguage={() => {}} appearance={() => {}} openAccount={() => {}} sources={() => {}}
    sync={{ failed: false, syncing: false, retry: () => {} }} />);
  expect(settings).toContain("<label>" + settingsText("de")("scheduledLanguage") + "<select");
  const watch = renderToStaticMarkup(<WatchSettings lang="it" watch={["voto"]} change={() => {}} events={[]} choose={() => {}}
    hidden={false} hide={() => {}} unseen={() => true} />);
  expect([...watch.matchAll(/<option[^>]*>([^<]*)</g)].map(m => m[1])).toEqual(["Tutte", "Spagna", "Italia", "Europa", "Mondo"]);
});
