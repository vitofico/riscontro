import {
  calendarDay,
  date,
  storyDay,
  originLink,
  timeline,
  type Language,
  type Story,
} from "./data";
import { translate } from "./i18n";

const escape = (text: string) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");

// Generate a self-contained, read-only file. Include only selected public
// evidence and resolved citations. Never serialize the profile or AI questions.
export function offlineEdition(
  stories: Story[],
  events: Story[],
  lang: Language,
  live: boolean,
  now: Date,
) {
  const t = translate(lang);
  const contents = stories
    .map((story, i) => {
      const reports = [...story.sources];
      const related = timeline(events, story).flatMap((e) => e.sources);
      const claims = story.claims
        .map((claim) => {
          if (claim.kind === "answer" || !claim.sources.length) return "";
          const cited = claim.sources.map((id) =>
            related.find((s) => s.id === id),
          );
          if (cited.some((s) => !s)) return "";
          for (const s of cited)
            if (s && !reports.some((r) => r.id === s.id)) reports.push(s);
          const notes = claim.sources.map((id) => {
            const n = reports.findIndex((s) => s.id === id) + 1;
            return `<a href="#s${i}-${n}">[${n}]</a>`;
          });
          return `<h3>${t(claim.kind)}</h3><p>${escape(claim.text)} ${notes.join(" ")}</p>`;
        })
        .join("");
      const evidence = reports
        .map((s, j) => {
          const url = originLink(s.url);
          const title = escape(s.title);
          return `<li id="s${i}-${j + 1}"><b>${escape(s.outlet)}</b> · ${date(s.date, lang)}
      · ${t(s.primary ? "institution" : "origin")} ${escape(s.origin)}
      <p lang="${escape(s.lang)}">${url ? `<a href="${escape(url)}" rel="noreferrer noopener">${title}</a>` : title}</p>
      <p lang="${escape(s.lang)}">${s.text ? escape(s.text) : t("titleOnly")}</p></li>`;
        })
        .join("");
      return `<article id="story${i}">
      <small>${date(storyDay(story), lang)} · ${t(story.country)} · ${escape(story.topic)} · ${t("storyVersion")} ${story.version}</small>
      <h2>${escape(story.title)}</h2><p>${escape(story.summary)}</p>
      ${claims && live ? `<small>${t("aiNote")}</small>` : ""}${claims}
      <h3>${t("sources")}</h3><ol>${evidence}</ol><a href="#top">↑ ${t("saved")}</a></article>`;
    })
    .join("");
  return `<!doctype html><html lang="${lang}"><head><meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Riscontro · ${t("saved")}</title>
  <style>body{margin:2rem auto;max-width:42rem;padding:0 1rem;font:1.15rem/1.5 Georgia,serif;color:#172e2a;background:#fcfbf7;overflow-wrap:anywhere}
  a,h3{color:#14695d}article{border-top:1px solid;padding:2rem 0}li{margin-bottom:1rem}
  small,h3{font:600 .94rem/1.5 system-ui,sans-serif}:target{background:#e7f1e9}</style></head>
  <body id="top"><h1>Riscontro · ${t("saved")}</h1>
  <small>${live ? t("downloaded") : t("demo")} · ${now.toLocaleString(lang)}</small>
  <ol>${stories.map((s, i) => `<li><a href="#story${i}">${escape(s.title)}</a></li>`).join("")}</ol>
  ${contents}</body></html>`;
}

export function downloadSaved(
  stories: Story[],
  events: Story[],
  lang: Language,
  live: boolean,
) {
  const now = new Date();
  const html = offlineEdition(stories, events, lang, live, now);
  const url = URL.createObjectURL(
    new Blob([html], { type: "text/html;charset=utf-8" }),
  );
  const link = document.createElement("a");
  link.href = url;
  link.download = `riscontro-${lang}-${calendarDay(now.getTime())}.html`;
  document.body.append(link);
  link.click();
  link.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 30000);
}
