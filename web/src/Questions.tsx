import {useState} from "react";
import {ArrowRight} from "lucide-react";
import {dateLabel, originLink, type Language, type Story} from "./data";
import {editionCopy} from "./editionCopy";
import {SourceLink} from "./SourceLink";
import {questionKinds, type Question} from "./profile";
import {matchesQuestion, resolveQuestion} from "./followedQuestions";
import {focusRegion} from "./navigation";
import "./questions.css";

const questionLabels = {price:"qPrice",start:"qStart",scope:"qScope",outcome:"qOutcome"} as const;

export function Questions({lang, story, events, saved, update, openStory}:{
  openStory?:(id:string, question:string)=>void;
  lang:Language; story?:Story; events:Story[]; saved: Question[]; update:(questions:Question[])=>void;
}) {
  const t = editionCopy(lang);
  const [expanded,setExpanded] = useState(false);
  if (!story && !saved.length) return null;
  const watches = story ? (expanded ? questionKinds : []).map(kind=>saved.find(q=>q.kind===kind && matchesQuestion(q,story))
    ?? {id:story.id,event:story.episode?.key,kind}) : saved;
  const rows = watches.map(q=>({q,...resolveQuestion(q, events)}))
    .sort((a,b)=>Number(!!b.answer)-Number(!!a.answer));
  const answered = rows.filter(r=>r.answer).length;
  return <details className="question-list" onToggle={e => setExpanded(e.currentTarget.open)}>
    <summary>{story ? t("qFollow") : t("qMine")+" · "+saved.length}
      {!story && answered>0 && <span>{t("qAnswer")} · {answered}</span>}
    </summary>
    {story && <p>{t("qNote")}</p>}
    {saved.length>=40 && <p>{t("qLimit")}</p>}
    {rows.map(({q,story:related,answer})=>{
      const followed = saved.includes(q);
      const url = answer && originLink(answer.source.url);
      const title = t(questionLabels[q.kind]);
      return <div key={JSON.stringify([q.id,q.kind])}>
        {!story && (related && openStory ?
          <button className="question-story" id={`question-${q.kind}-${q.id}`}
            onClick={e => openStory(related.id, e.currentTarget.id)}>
            {related.title}<ArrowRight size={16} aria-hidden="true"/>
          </button> : <small>{t("qMissing")}</small>)}
        <strong>{title}</strong>
        {answer ? <>
          <small>{t("qAnswer")} · {dateLabel(answer.source.date,lang)}</small>
          <blockquote lang={answer.source.lang}>{answer.quote}</blockquote>
          {url ? <SourceLink lang={lang} source={answer.source} href={url}/> : <small>{answer.source.outlet}</small>}
        </> : followed && <small>{t("qWait")}</small>}
        {(followed || !answer) && <button disabled={!followed && saved.length>=40}
          onClick={e => {
            if (!story) {
              if (saved.length === 1) focusRegion("collection-picker");
              else e.currentTarget.closest("details")?.querySelector("summary")?.focus();
            }
            update(followed ? saved.filter(other=>other!==q) : [...saved,q]);
          }}>
          {t(followed?"qOff":"qOn")}<span className="visually-hidden"> · {title}{!story && related && " · "+related.title}</span>
        </button>}
      </div>;
    })}
  </details>;
}
