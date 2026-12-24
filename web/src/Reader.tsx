import type { Requester } from "./session";
import { useState } from "react";
import {
  ArrowUpRight,
  BookOpen,
  CheckCircle2,
  CircleHelp,
  Layers,
  PenLine,
  Scale,
  Sparkles,
  Send,
} from "lucide-react";
import {
  date,
  originLink,
  preview,
  type Language,
  type Article,
  type Claim,
  type Budget,
  type Story,
} from "./data";
import { translate, type Label } from "./i18n";

const icons = {
  agreement: CheckCircle2,
  emphasis: Layers,
  disputed: Scale,
  uncertain: CircleHelp,
  correction: PenLine,
  overview: BookOpen,
  answer: Sparkles,
};
type T = (id: Label) => string;
export function Evidence({
  s,
  lang,
  index,
  active,
  onVisit,
}: {
  s: Article;
  lang: Language;
  index: number;
  active?: boolean;
  onVisit?: () => void;
}) {
  const t = translate(lang),
    url = originLink(s.url);
  return (
    <section tabIndex={-1} id={active ? "evidence" : undefined}>
      <h3>
        {index + 1}. {s.outlet} <b>{s.lang.toUpperCase()}</b>
      </h3>
      <small>
        {date(s.date, lang)} <i />{" "}
        {s.social
          ? t("social")
          : (s.primary ? t("institution") : t("origin")) + " · " + s.origin}
      </small>
      <h2 lang={s.lang}>{s.title}</h2>
      {s.updated_at &&
        Date.parse(s.updated_at) > Date.parse(s.published_at ?? "") && (
          <small>
            {t("updatedSource")} · {new Date(s.updated_at).toLocaleString(lang)}
          </small>
        )}
      {s.byline && <small>{s.byline}</small>}
      {!s.social && (
        <small>
          {t(s.text ? "publishedBy" : "titleOnly")}
          {s.format === "video" && " · " + t("clip")}
        </small>
      )}
      {s.text && <p lang={s.lang}>{preview(s.text)}</p>}
      {url && (
        <a
          href={url}
          className="outbound"
          target="_blank"
          rel="noopener noreferrer"
          onClick={onVisit}
        >
          {t("original")} <ArrowUpRight size={16} />
        </a>
      )}
    </section>
  );
}

type References = { t: T; sources: Article[]; jump: (id: string) => void };
export function Claims({
  claims,
  sources,
  jump,
  t,
}: References & { claims: Claim[] }) {
  return claims.map((claim, i) => {
    const Icon = icons[claim.kind] ?? BookOpen;
    return (
      <section key={i}>
        <h3>
          <Icon size={19} />
          {t(claim.kind)}
        </h3>
        <p>
          {claim.text}{" "}
          {claim.sources.map((id) => {
            const index = sources.findIndex((s) => s.id === id);
            const source = sources[index];
            return (
              source && (
                <button
                  key={id}
                  title={source.outlet}
                  aria-label={source.outlet}
                  className="ref"
                  onClick={() => jump(id)}
                >
                  {index + 1}
                </button>
              )
            );
          })}
        </p>
      </section>
    );
  });
}

type AskProps = References & {
  api: Requester;
  event: Story;
  lang: Language;
  token: string;
  allowed: () => boolean;
  busy: boolean;
  run: (action: () => Promise<void>) => void;
  onBudget: (b: Budget) => void;
  last?: number;
};
export function Ask({
  api,
  event,
  lang,
  token,
  allowed,
  busy,
  run,
  onBudget,
  last,
  ...refs
}: AskProps) {
  const { t } = refs;
  const [question, edit] = useState("");
  const [answer, setAnswer] = useState<{ question: string; claims: Claim[] }>();
  return (
    <div className="ask">
      <h3>
        <Sparkles size={16} />
        {t("ask")}
      </h3>
      {answer && (
        <>
          <p>{answer.question}</p>
          {answer.claims.length ? (
            <Claims claims={answer.claims} {...refs} />
          ) : (
            <p>{t("unsupported")}</p>
          )}
        </>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!question.trim() || !allowed()) return;
          run(async () => {
            const reply = await api<{ claims: Claim[]; budget: Budget }>(
              "events/" + encodeURIComponent(event.id) + "/ask",
              {
                lang,
                version: event.version,
                token: token || undefined,
                question: question.trim(),
              },
            );
            onBudget(reply.budget);
            setAnswer({ claims: reply.claims, question });
            edit("");
          });
        }}
      >
        <div className="question-shortcuts">
          {event.sources[0]?.lang !== lang && (
            <>
              <button
                type="button"
                className="prep"
                disabled={busy}
                onClick={() => edit(t("translatePrompt"))}
              >
                {t("translateTitle")} →
              </button>
              <small>{t("requestCost")}</small>
            </>
          )}
          {event.timeline.length > 0 && (
            <>
              <button
                type="button"
                className="prep"
                disabled={busy}
                onClick={() => edit(t("contextQuestion"))}
              >
                {t("askBefore")} →
              </button>
              <button
                type="button"
                className="prep"
                disabled={busy}
                onClick={() => edit(t("laterQuestion"))}
              >
                {t("askLater")} →
              </button>
            </>
          )}
          <button
            type="button"
            className="prep"
            disabled={busy}
            onClick={() => edit(t("supportCheck"))}
          >
            {t("askGaps")} →
          </button>
          {last && (
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() =>
                edit(
                  {
                    it: "Quali sviluppi sono documentati dopo il ",
                    es: "¿Qué novedades se documentan después del ",
                    en: "What developments are documented after ",
                  }[lang] +
                    new Date(last).toISOString() +
                    "?",
                )
              }
            >
              {t("since")} →
            </button>
          )}
        </div>
        <div>
          <input
            value={question}
            onChange={(e) => edit(e.target.value)}
            aria-label={t("question")}
            placeholder={t("question")}
            maxLength={1000}
            disabled={busy}
            required
          />
          <button
            className="primary"
            aria-label={t("send")}
            disabled={!question.trim() || busy}
          >
            <Send size={17} />
          </button>
        </div>
        <small>{t("external")}</small>
      </form>
    </div>
  );
}
