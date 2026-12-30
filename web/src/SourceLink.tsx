import {ArrowUpRight} from "lucide-react";
import type { Article, Language } from "./data";
import { translate } from "./i18n";

/** A link to another site. Its name tells reports of one outlet apart and
 * says that a new tab opens. */
export function SourceLink({ href, lang, source, label }: {
  href: string; lang: Language; source?: Article; label?: string;
}) {
  return <a href={href} target="_blank" rel="noopener noreferrer">
    {label ?? source?.outlet} <ArrowUpRight size="1em" style={{verticalAlign:"text-bottom"}} aria-hidden="true"/><span className="visually-hidden">
      {source && <> · <span lang={source.lang}>{source.title}</span></>}
      <span lang={lang}> · {translate(lang)("newWindow")}</span>
    </span>
  </a>;
}
