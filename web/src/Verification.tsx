import {dateLabel,originLink,type FactCheck,type Language,type Article,type Story} from "./data";
import { SourceLink } from "./SourceLink";
import {deskCopy} from "./deskCopy";
import {verificationCopy} from "./verificationCopy";

export function Verification({check,sources,events,lang,meta,headline,shownText,scoped}:{scoped?:boolean;check:FactCheck;events?:Story[];shownText?:string;sources:Article[];lang:Language;meta?:React.ReactNode;headline?:string}) {
  const t=verificationCopy[lang];
  const feed = check.revision === 2;
  const copy = deskCopy[lang];
  const differing = (s:Article) => s.id===check.difference && !s.local_only && !s.social && !s.context_only &&
    !s.retrospective && !!originLink(s.url);
  const contrast = feed && check.status==="unknown" && check.difference
    ? events?.find(e=>e.sources.some(differing))?.sources.find(differing) : undefined;
  const other = contrast ?? (feed && check.status==="unknown" && check.comparison
    ? sources.find(s=>s.id===check.comparison && !s.local_only && !s.social && !s.context_only && !s.retrospective)
    : undefined);
  const ref = feed && ((check.status==="unknown" && !check.proofs.length) || check.status==="scored") ? check.excerpt : undefined;
  const eligible = (s:Article) => s.id===ref?.source && !s.local_only && !s.social && !s.context_only &&
    !s.retrospective && ref.passage?.trim() && (ref.reason ? s.text===ref.passage : s.text.startsWith(ref.passage)) && ref.passage.trim()!==s.title.trim() && s.url.startsWith("https://");
  const excerpt = ref?.source ? (events
    ? events.find(e=>e.sources.some(eligible))?.sources.find(eligible)
    : sources.find(eligible)) : undefined;
  const link = excerpt && originLink(excerpt.url);
  const external = check.status==="scored" && ref;
  if (external && (!link || excerpt?.text!==external.passage || check.proofs.length!==1 || !check.proofs.some(p=>p.source===external.source && p.passage && external.passage.includes(p.passage)))) {
    check={...check,status:"unknown",level:undefined,proofs:[],excerpt:undefined};
  }
  const contextual = link && ref?.reason && check.gap==="missing";
  const gap = contrast ? copy.difference : contextual ? copy.gap.partial : check.gap && copy.gap[check.gap];
  const reason = contrast ? copy.differenceNote : (link && ref?.reason) || check.reason;
  const original = other && originLink(other.url);
  const comparisonText = other && original && (check.difference || check.comparison)===other.id &&
    !check.proofs.length && other.url.startsWith("https://") && !!check.comparison_passage && other.text===check.comparison_passage &&
    other.text.trim()!==other.title.trim() ? other.text : undefined;
  const levels=[t.unknown,t.one,t.two,t.three,t.four];
  const level=check.status==="scored" && check.level && levels[check.level] ? check.level : 0;
  const n = (check.status==="scored" || check.status==="documented") &&
    check.level && Number.isInteger(check.level) && check.level>=1 && check.level<=5 ? check.level : 0;
  const warning = check.status === "conflict" || check.status === "correction" ? t[check.status] : null;
  const label=level ? levels[level]+" · "+level+"/4" :
    check.status==="documented" ? t.documented : warning ?? t.unknown;
  return <>
    <details className="reading-section verification">
      <summary>{meta}{feed ? <span className="reliability-label">
        <span className={meta && !n ? "visually-hidden" : undefined}>{copy.reliability}</span>{" "}
        <b data-rated={!!n} data-warning={!!warning}>{n ? n+"/5" : (meta && warning) || gap || copy.unrated}</b></span> : label}</summary>
      {feed && !n && (meta || gap) && <small>{copy.reliability}{(warning || gap) && " · "+copy.unrated}</small>}
      {scoped && n>0 && <strong>{copy.gap.scope}</strong>}
      {check.fact !== headline && <strong>{check.fact}</strong>}
      {feed && n>0 && <p>{[t.why1,copy.separate,t.why2,t.why3,t.why4][n-1]}</p>}
      {feed && !meta && warning && <p>{warning}</p>}
      {!feed && level > 0 && <p>{[t.why1,t.why2,t.why3,t.why4][level-1]}</p>}
      <p>{check.status==="documented" ? t.limits : check.status==="unknown" ? reason || t.missing : t.why}</p>
      {!external && excerpt && link && ref && <p className="check-excerpt">
        <small>{copy.excerpt} · <SourceLink href={link} lang={lang} source={excerpt}/></small>
        {!shownText?.trim().startsWith(ref.passage.trim()) && <><br/><span lang={excerpt.lang}>{ref.passage}</span></>}
      </p>}
      {other && other.id!==excerpt?.id && original && <p className="check-comparison">
        <small>{copy.compare} · <SourceLink href={original} lang={lang} source={other}/>{comparisonText && other.lang!==lang && " · "+other.lang.toUpperCase()}</small>
        <br/><span lang={other.lang}>{comparisonText || other.title}</span>
      </p>}
      {check.proofs.map(proof=>{
        const source=external && excerpt?.id===proof.source ? excerpt : sources.find(s=>s.id===proof.source && !s.local_only && !s.social);
        const url=source && originLink(source.url);
        if (!source || (!feed && !url)) return null;
        const basis=Object.hasOwn(t,proof.basis) ? t[proof.basis as keyof typeof t] : t.report;
        return <p key={proof.source}>{url ? <SourceLink href={url} lang={lang} source={source}/> : source.outlet}
          {" · "}{basis}{proof.translated ? " · "+t.translated : source.lang && source.lang!==lang && " · "+source.lang.toUpperCase()}<br/><span lang={proof.translated ? lang : source.lang}>{proof.passage}</span></p>;
      })}
      <small>{feed ? copy.through+" "+dateLabel(check.checked_at, lang) : check.checked_at.slice(0,16).replace("T"," ")+" UTC"}</small>
    </details>
    {check.detail && <p><small>{t.detail} · {check.detail}</small></p>}
  </>;
}
