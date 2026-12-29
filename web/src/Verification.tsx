import {originLink,type FactCheck,type Language,type Article} from "./data";
import { SourceLink } from "./SourceLink";
import {verificationCopy} from "./verificationCopy";

export function Verification({check,sources,lang}:{check:FactCheck;sources:Article[];lang:Language}) {
  const t=verificationCopy[lang];
  const levels=[t.unknown,t.one,t.two,t.three,t.four];
  const level=check.status==="scored" && check.level && levels[check.level] ? check.level : 0;
  const label=level ? levels[level]+" · "+level+"/4" :
    check.status==="documented" ? t.documented : check.status==="conflict" ? t.conflict :
    check.status==="correction" ? t.correction : t.unknown;
  return <>
    <details className="reading-section verification">
      <summary>{label}</summary>
      <strong>{check.fact}</strong>
      {level > 0 && <p>{[t.why1,t.why2,t.why3,t.why4][level-1]}</p>}
      <p>{check.status==="documented" ? t.limits : check.status==="unknown" ? t.missing : t.why}</p>
      {check.proofs.map(proof=>{
        const source=sources.find(s=>s.id===proof.source && !s.local_only && !s.social);
        const url=source && originLink(source.url);
        if (!source || !url) return null;
        const basis=Object.hasOwn(t,proof.basis) ? t[proof.basis as keyof typeof t] : t.report;
        return <p key={proof.source}><SourceLink href={url} lang={lang} source={source}/>
          {" · "}{basis}{proof.translated && " · "+t.translated}<br/>{proof.passage}</p>;
      })}
      <small>{check.checked_at.slice(0,16).replace("T"," ")} UTC</small>
    </details>
    {check.detail && <p><small>{t.detail} · {check.detail}</small></p>}
  </>;
}
