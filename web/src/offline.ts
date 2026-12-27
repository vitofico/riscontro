import {seconds} from './desk';
import {
  calendarDay,
  date,
  storyDay,
  leadSource,
  originLink,
  type Language,
  type Story,
  type Article,
} from "./data";
import { translate } from "./i18n";
import { readerCopy } from "./readerCopy";
import { publishable, paragraphs } from "./readerEvidence";

const escape = (text: string) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");

export type ExportOptions = Partial<
  Record<
    "printPages" | "noTime" | "neutral" | "current" | "noUrls" | "revisit" | "narrow" | "sans",
    boolean
  >
> & { editionTitle?:string };
const fragment = (story: Story) =>
  "story-" +
  Array.from(story.id, (c) => c.codePointAt(0)!.toString(16)).join("-");
const title = (s: Story) =>
  `<span lang="${escape(s.display_lang || leadSource(s)?.lang || "")}">${escape(s.title)}</span>`;
const storyLink = (s: Story) => `<a href="#${fragment(s)}">${title(s)}</a>`;
type Evidence = { source: Article; parent: Story };
const indexLabels = {
  it: [
    "Per data",
    "Lingue delle fonti",
    "Testate",
    "Articoli distinti",
    "Rettifiche e questioni aperte",
  ],
  es: [
    "Por fecha",
    "Idiomas de las fuentes",
    "Medios",
    "Artículos distintos",
    "Correcciones y cuestiones abiertas",
  ],
  en: [
    "By date",
    "Source languages",
    "Publications",
    "Distinct reports",
    "Corrections and open issues",
  ],
  fr: [
    "Par date",
    "Langues des sources",
    "Publications",
    "Articles distincts",
    "Rectifications et questions en suspens",
  ],
  de: [
    "Nach Datum",
    "Sprachen der Quellen",
    "Medien",
    "Verschiedene Berichte",
    "Korrekturen und offene Punkte",
  ],
};

function directory(
  label: string,
  items: Map<string, string[]>,
  format = (key: string) => key,
) {
  return items.size
    ? `<details><summary>${label}</summary><dl>${Array.from(items)
        .sort(([a], [b]) => a.localeCompare(b))
        .map(
          ([key, links]) =>
            `<dt>${escape(format(key))}</dt>${links.map((link) => `<dd>${link}</dd>`).join("")}`,
        )
        .join("")}</dl></details>`
    : "";
}
function append<K, V>(map: Map<K, V[]>, key: K, value: V) {
  const list = map.get(key);
  if (list) list.push(value);
  else map.set(key, [value]);
}

// Export public evidence only. Resolve outside reports within the selected
// story's timeline, and only add them after every citation has resolved.
export function offlineEdition(
  stories: Story[],
  events: Story[],
  lang: Language,
  live: boolean,
  now: Date,
  options: ExportOptions = {},
) {
  const t = translate(lang),
    r = readerCopy(lang);
  // Personal RSS material stays in the reader. Retain publisher links, but
  // exclude headlines and presentation strings derived from them.
  const byId = new Map(events.map((s) => [s.id, s]));
  const redact = (event: Story): Story => {
    const privateLead = event.sources[0]?.local_only;
    const restricted = event.sources.some((s) => s.local_only);
    return {
      ...event,
      title: privateLead ? event.sources[0].outlet : event.title,
      summary:
        restricted ||
        (event.summary_kind === "related" &&
          event.timeline.some((id) => !byId.has(id) || byId.get(id)?.sources[0]?.local_only))
          ? ""
          : event.summary,
      sources: event.sources.map((s) =>
        s.local_only ? { ...s, title: r("online"), text: "" } : s,
      ),
    };
  };
  stories = stories.map(redact);
  const selected = new Map(stories.map((s) => [s.id, s]));
  const topics = new Map<string, string[]>(),
    outlets = new Map<string, string[]>(),
    days = new Map<string, string[]>(),
    languages = new Map<string, string[]>(),
    issues = new Map<string, string[]>();
  const reports = new Set<string>();
  const [byDate, sourceLanguages, publications, distinctReports, openIssues] =
    indexLabels[lang];
  const contents: string[] = [];
  const articles = stories
    .map((story, i) => {
      const available = new Map<string, Evidence>();
      function include(parent: Story) {
        for (const source of parent.sources)
          if (!source.social && !available.has(source.id))
            available.set(source.id, { source, parent });
      }
      include(story);
      const register = new Map(
        Array.from(available, ([id, ref], j) => [id, { ...ref, n: j + 1 }]),
      );
      const backlinks = new Map<string, string[]>();
      let expanded = false,
        omitted = 0,
        count = 0;
      const claims = story.claims
        .map((claim) => {
          if (!publishable(claim)) return "";
          const ids = [...new Set(claim.sources)];
          if (
            !expanded &&
            !options.current &&
            ids.some((id) => !available.has(id))
          ) {
            expanded = true;
            for (const id of story.timeline) {
              const parent = byId.get(id);
              if (parent) include(redact(parent));
            }
          }
          if (!ids.length || ids.some((id) => !available.has(id) || available.get(id)?.source.local_only)) {
            omitted++;
            return "";
          }
          const anchor = `c${i}-${++count}`;
          if (["correction", "disputed", "uncertain"].includes(claim.kind))
            append(
              issues,
              t(claim.kind),
              `<a href="#${anchor}">${title(story)} · ${t(claim.kind)} ${count}</a>`,
            );
          const notes = ids.map((id) => {
            if (!register.has(id))
              register.set(id, { ...available.get(id)!, n: register.size + 1 });
            const { n, source } = register.get(id)!;
            append(
              backlinks,
              id,
              `<a href="#${anchor}">${t(claim.kind)} ${count}</a>`,
            );
            return `<a href="#s${i}-${n}" aria-label="[${n}] ${escape(source.outlet)} · ${escape(story.title)}">[${n}]</a>`;
          });
          return `<section id="${anchor}"><h3>${t(claim.kind)} ${count}</h3><p>${escape(claim.text)} ${notes.join(" ")}</p></section>`;
        })
        .join("");
      const day = storyDay(story);
      append(days, day, storyLink(story));
      const heading = `${date(day, lang)} · ${t(story.country)} · ${escape(story.topic)}`;
      contents.push(
        `<li>${storyLink(story)}<br><small>${heading} · ${Math.ceil(seconds(story)/60)} min · ${t("sources")} ${register.size} · ${t("compare")} ${count}</small></li>`,
      );
      append(topics, story.topic, storyLink(story));
      const groups = new Map<Story, string[]>();
      for (const { source: s, parent, n } of register.values()) {
        const anchor = `s${i}-${n}`;
        // The same report can also be present in a second story's history.
        // Keep its per-story citations, but index the report only once.
        if (!reports.has(s.id)) {
          reports.add(s.id);
          const link = `<a href="#${anchor}">${title(story)} [${n}]</a>`;
          append(outlets, s.outlet, link);
          const language = s.lang.trim().toUpperCase();
          if (language) append(languages, language, link);
        }
        const url = options.noUrls ? null : originLink(s.url);
        const blocks = paragraphs(s.text);
        const back = backlinks.get(s.id);
        append(
          groups,
          parent,
          `<li id="${anchor}" value="${n}"><small>[${n}] · ${title(story)}</small>
    <h4>${escape(s.outlet)} · <span lang="${escape(s.lang)}">${escape(s.title)}</span></h4>
    <small>${s.update_only ? t("updatedSource")+" · " : ""}${date(s.date, lang)} · ${t(s.primary ? "institution" : "origin")} ${escape(s.joint_agencies?.join(" · ") || s.origin)} · ${escape(s.id)} · ${t("storyVersion")} ${escape(String(parent.version))}</small>
    <small>${blocks.length ? r("excerpt") : t("titleOnly")}</small>
    ${blocks.map((p) => `<p lang="${escape(s.lang)}">${escape(p)}</p>`).join("")}
    ${url ? `<a href="${escape(url)}" rel="noreferrer noopener">${t("original")} · ${r("online")} · ${escape(new URL(url).hostname)}</a>` : ""}
    ${back ? `<small>${r("cited")} · ${back.join(" · ")}</small>` : ""}</li>`,
        );
      }
      const evidence = Array.from(
        groups,
        ([parent, items]) =>
          `<h3>${parent === story ? t("sources") : `${t("history")} · ${date(storyDay(parent), lang)} · ${title(parent)}`}</h3><ol class="reports">${items.join("")}</ol>`,
      ).join("");
      const related = story.timeline.flatMap((id) =>
        id !== story.id && selected.has(id)
          ? [storyLink(selected.get(id)!)]
          : [],
      );
      const revisit =
        options.revisit &&
        !options.noUrls &&
        typeof location !== "undefined" &&
        location.protocol === "https:"
          ? `<a href="${escape(location.origin)}/?story=${encodeURIComponent(story.id)}" rel="noreferrer noopener">Riscontro · ${r("online")}</a>`
          : "";
      return `<article id="${fragment(story)}">
   <small>${live ? t("downloaded") : t("demo")} · ${heading}</small>
   <h2>${title(story)}</h2><small>${escape(story.id)} · ${t("storyVersion")} ${escape(String(story.version))}</small>
   ${!(options.current && story.summary_kind === "related") && story.summary.trim() && story.summary.trim() !== story.title.trim() ? `<p lang="${escape(story.display_lang || leadSource(story)?.lang || lang)}">${escape(story.summary)}</p>` : ""}
   ${claims && live ? `<small>${t("aiNote")}</small>` : ""}${claims}
   ${omitted ? `<small>${r("omitted")} · ${omitted}</small>` : ""}
   ${evidence}
   ${related.length ? `<p>${t("history")} · ${related.join(" · ")}</p>` : ""}
   <small>${r("snapshot")} ${revisit}</small>
   <footer>${i ? `<a rel="prev" href="#${fragment(stories[i - 1])}">← ${t("previousStory")}</a>` : ""}
   <a href="#top">↑ ${t("saved")}</a>
   ${i + 1 < stories.length ? `<a rel="next" href="#${fragment(stories[i + 1])}">${t("nextStory")} →</a>` : ""}</footer></article>`;
    })
    .join("");
  const label = escape(options.editionTitle?.trim().slice(0,120)??"") || `Riscontro · ${t("saved")} (${stories.length}) · ${calendarDay(now.getTime())}`;
  return `<!doctype html><html lang="${lang}"><head><meta charset="utf-8">
 <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
 <meta name="viewport" content="width=device-width, initial-scale=1"><title>${label}</title>
 <style>
 body{margin:2rem auto;max-width:${options.narrow ? 34 : 42}rem;padding:0 1rem;font:1.15rem/1.5 ${options.sans ? "system-ui,sans-serif" : "Georgia,serif"};color:#172e2a;background:#fcfbf7;overflow-wrap:anywhere}
 a,h3{color:#14695d}article{border-top:1px solid;padding:2rem 0}li{margin-bottom:1rem}
 small,h3,summary,footer{font:600 .94rem/1.5 system-ui,sans-serif}small{display:block}footer{display:flex;flex-wrap:wrap;justify-content:space-between;margin-top:1rem}
 .reports{list-style:none;padding:0}summary{cursor:pointer;padding:.5rem}p{white-space:pre-line}
 :target{background:#e7f1e9;outline:2px solid currentColor;outline-offset:3px}
 @media screen and (prefers-color-scheme:dark){body{background:#162322;color:#f2efe9}a,h3{color:#89e1ce}:target{background:#24473e}}
 @media(forced-colors:active){:target{outline-color:Highlight}}
 @media print{${options.printPages?"article{break-before:page}":""}article,li{overflow-wrap:anywhere}body{margin:0;max-width:none;background:white;color:black}h1,h2,h3,h4,small{break-after:avoid}p{orphans:3;widows:3}footer,details{display:none}:target{outline:none;background:none}article{break-before:page}}
 </style></head>
 <body id="top">${stories.length?`<a href="#${fragment(stories[0])}">↓ ${title(stories[0])}</a>`:""}<h1 id="index">${label}</h1>
 <small>${live ? t("downloaded") : t("demo")} ${options.noTime ? "" : `· ${now.toLocaleString(lang)} · ${now.toISOString()}`}</small>
 <small>${publications} ${outlets.size} · ${sourceLanguages} ${languages.size} · ${distinctReports} ${reports.size}</small>
 <small>${({it:"Copia statica. Controlla le rettifiche nell’edizione corrente.",en:"Snapshot. Check the current edition for corrections.",es:"Copia estática. Consulta las correcciones en la edición actual.",fr:"Copie figée. Consultez les corrections dans l’édition actuelle.",de:"Momentaufnahme. Korrekturen stehen in der aktuellen Ausgabe."})[lang]}</small>
 <nav aria-labelledby="index">
   ${directory(r("topics"), topics)}${directory(t("sources"), outlets)}
   ${directory(sourceLanguages, languages)}${directory(byDate, days, (day) => date(day, lang))}
   ${directory(openIssues, issues)}
   <ol>${contents.join("")}</ol>
 </nav>
 <main aria-label="${t("saved")}">${articles}</main></body></html>`;
}

export function downloadSaved(
  stories: Story[],
  events: Story[],
  lang: Language,
  live: boolean,
  options: ExportOptions = {},
) {
  const now = new Date();
  const html = offlineEdition(stories, events, lang, live, now, options);
  const link = document.createElement("a");
  const blob = new Blob([html], { type: "text/html;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const time = [now.getHours(), now.getMinutes(), now.getSeconds()]
    .map((n) => String(n).padStart(2, "0"))
    .join("-");
  const filename = options.neutral
    ? "riscontro.html"
    : options.noTime
      ? `riscontro-${lang}-${calendarDay(now.getTime())}.html`
      : `riscontro-${lang}-${calendarDay(now.getTime())}-${time}.html`;
  try {
    link.href = url;
    link.download = filename;
    document.body.append(link);
    link.click();
    return { url, filename, blob };
  } catch (error) {
    URL.revokeObjectURL(url);
    throw error;
  } finally {
    link.remove();
  }
}

// Byte comparison works offline and never parses or uploads the chosen HTML.
export async function matchesDownload(expected: Blob, candidate: Blob) {
  if (candidate.size !== expected.size) return false;
  const step = 64 * 1024;
  for (let start=0; start<expected.size; start+=step) {
    const [a,b]=await Promise.all([expected,candidate].map(async file =>
      new Uint8Array(await file.slice(start,start+step).arrayBuffer())));
    if (a.length !== b.length || a.some((value,i)=>value!==b[i])) return false;
  }
  return true;
}
