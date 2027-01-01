import { FolioStory } from "./Folio";
import { CardStatus, ReadCheck, readingState } from "./EditionFilters";
import {lastRead,type Profile} from "./profile";
import {unfinished} from "./progress";
import { editionCopy } from "./editionCopy";
import { estimatedSeconds, hasCited } from "./editionFilter";
import { Listen } from "./Listen";
import { CardFacts, sectionLabel } from "./evidence";
import {
  preview,
  sensitive,
  reportingDate,
  type Language, type EditorialEdition,
  type Story,
} from "./data";
import { translate } from "./i18n";
import { distinctiveFigures, seconds, type Minutes, type Window } from "./desk";
import "./desk.css";

export function FrontPage({
  reader,profile,
  stories,edition,events,
  lang,
  choose,
  mode,
  setMode,
  minutes,
  setMinutes,
  paused,
  soften,
}: {
  reader?:string; profile:Profile;
  stories: Story[];edition?:EditorialEdition;events:Story[];
  lang: Language;
  choose: (id: string) => void;
  mode: Window;
  setMode: (w: Window) => void;
  minutes: Minutes;
  setMinutes: (n: Minutes) => void;
  paused: boolean;
  soften?: boolean;
}) {
  const t = translate(lang);
  const total = stories.reduce((sum, e) => sum + seconds(e), 0);
  const note = {
    today: "dailyNote",
    week: "weekNote",
    catchUp: "catchNote",
    blind: "blindNote",
  } as const;
  const now = new Date();
  return (
    <section className="front" aria-label={t("briefing")}>
      <div className="front-date">
        <time>
          {now.toLocaleDateString(lang, {
            weekday: "long",
            day: "numeric",
            month: "long",
          })}
        </time>
        <span>
          {stories.length} {t("pieces")} · ≈ {Math.ceil(total / 60)} min
        </span>
      </div>
      <div className="front-controls">
        <div role="group" aria-label={t("briefing")}>
          {(["today", "catchUp", "week", "blind","changes"] as const).map((w) => (
            <button
              key={w}
              data-window={w}
              aria-pressed={mode === w}
              disabled={paused && (w==="changes"||w === "blind" || w === "catchUp")}
              onClick={() => setMode(w)}
            >
              {w==="changes"?{en:"Revised",it:"Revisioni",es:"Revisadas",fr:"Révisions",de:"Geändert"}[lang]:t(w)}
            </button>
          ))}
        </div>
        <div role="group" aria-label={t("readingTime")}>
          {([5, 10, 20] as const).map((n) => (
            <button
              key={n}
              aria-pressed={minutes === n}
              onClick={() => setMinutes(n)}
            >
              {n} min
            </button>
          ))}
        </div>
      </div>
      <p>{mode==="changes"?{en:"Stories with new evidence since you read them.",es:"Noticias con información nueva desde tu lectura.",it:"Notizie con nuove informazioni dalla tua lettura.",fr:"Articles enrichis depuis votre lecture.",de:"Berichte mit neuen Informationen seit dem Lesen."}[lang]:t(note[mode])}</p>
      {mode==="catchUp" && <p>{(["new_stories","updated","corrections","resume"] as const).map(kind=>{
        const count=stories.filter(e=>(unfinished(profile,e)?"resume":!lastRead(profile,e)?"new_stories":e.claims.some(c=>c.kind==="correction"&&c.sources.length)?"corrections":"updated")===kind).length;
        return count?editionCopy(lang)(kind)+" · "+count:"";
      }).filter(Boolean).join(" / ")}</p>}
      {paused && <small>{editionCopy(lang)("paused")}</small>}
      {total > minutes * 60 && (
        <p role="status">
          {
            {
              en: "No story fits this time limit. The shortest option is shown.",
              es: "Ninguna noticia cabe en este tiempo. Se muestra la más breve.",
              fr: "Aucun article ne tient dans ce délai. Voici le plus court.",
              de: "Kein Artikel passt in diese Zeit. Hier ist der kürzeste.",
              it: "Nessuna notizia rientra in questo tempo. Vedi la più breve.",
            }[lang]
          }
          {minutes < 20 && <button className="prep" onClick={() => setMinutes(minutes === 5 ? 10 : 20)}>
            {minutes === 5 ? 10 : 20} min →
          </button>}
        </p>
      )}
      <Listen reader={paused?undefined:reader}
        lang={lang}
        stories={soften ? stories.filter((s) => !sensitive(s)) : stories}
      />
      {edition ? <ol className="folio-stories" role="list">
        {stories.map((story,index)=><FolioStory key={story.id} edition={edition} story={story} index={index}
          lang={lang} events={events} read={readingState(profile,story)==="read"} hidden={!!soften && sensitive(story)}
          open={()=>choose(story.id)} status={"≈ "+Math.ceil(estimatedSeconds(story)/60)+" min"} />)}
      </ol> : stories.length > 0 && (
        <div className="front-grid">
          {stories.map((e) => {
            const state = readingState(profile, e);
            const subdued = soften && sensitive(e);
            const overview = hasCited(e, "overview");
            return (
              <button data-story={e.id} key={e.id} onClick={() => choose(e.id)}>
                <small>
                  {state === "read" && <ReadCheck lang={lang} />}
                  ≈ {Math.ceil(estimatedSeconds(e) / 60)} min · {sectionLabel(e, lang)} · {reportingDate(e, lang)}
                </small>
                <strong lang={subdued ? lang : e.display_lang || e.sources[0]?.lang}>
                  {subdued ? t("clipWatch") : e.title}
                </strong>
                {!subdued &&
                  (overview ? (
                    <span>
                      <b>{t("ai")}</b> {overview.text}
                    </span>
                  ) : (
                    e.summary && e.summary.trim() !== e.title.trim() && (
                      <span lang={e.display_lang || e.sources[0]?.lang}>
                        {preview(e.summary)}
                      </span>
                    )
                  ))}
                <small>
                  <CardFacts story={e} lang={lang} /><CardStatus story={e} profile={profile} lang={lang} state={state}/>
                </small>
              </button>
            );
          })}
        </div>
      )}
    </section>
  );
}

export function EvidenceLens({
  story,
  lang,
  jump,
}: {
  story: Story;
  lang: Language;
  jump: (id: string) => void;
}) {
  const t = translate(lang);
  const reports = distinctiveFigures(story);
  if (!reports.length) return null;
  return (
    <details className="lens">
      <summary>{t("figures")}</summary>
      <p>{t("figuresNote")}</p>
      {reports.map(({ source, values }) => (
        <button key={source.id} onClick={() => jump(source.id)}>
          <b>{source.outlet}</b>
          <span>{values.join(" · ")}</span>
          <small lang={source.lang}>
            {[source.title, source.text]
              .filter((s) => values.some((v) => s.includes(v)))
              .join(" ")}
          </small>
        </button>
      ))}
    </details>
  );
}

export function Evolution({ story, lang }: { story: Story; lang: Language }) {
  const t = translate(lang);
  const claim =
    story.claims.find((c) => c.kind === "correction") ??
    story.claims.find((c) => c.kind === "disputed") ??
    story.claims.find((c) => c.kind === "overview");
  const cited =
    claim && story.sources.filter((s) => claim.sources.includes(s.id));
  if (!claim || !cited?.length) return null;
  return (
    <span className="evolution">
      <b>{t(claim.kind)}</b> {claim.text}
      <small>{[...new Set(cited.map((s) => s.outlet))].join(" · ")}</small>
    </span>
  );
}
