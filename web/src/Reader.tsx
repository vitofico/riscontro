import type { Requester } from "./session";
import { useId, useRef, useState } from "react";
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
  const titleId = useId();
  return (
    <section
      tabIndex={-1}
      aria-labelledby={titleId}
      id={active ? "evidence" : undefined}
    >
      <h2 className="source-heading" id={titleId}>
        <span>
          {index + 1}. {s.outlet} <b>{s.lang.toUpperCase()}</b>
        </span>
        <span lang={s.lang}>{s.title}</span>
      </h2>
      <small>
        {date(s.date, lang)} <i />{" "}
        {s.social
          ? t("social")
          : (s.primary ? t("institution") : t("origin")) + " · " + s.origin}
      </small>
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
      {s.text && <blockquote lang={s.lang}>{preview(s.text)}</blockquote>}
      {url && (
        <a
          href={url}
          className="outbound"
          target="_blank"
          rel="noopener noreferrer"
          onClick={onVisit}
        >
          {t("original")} <ArrowUpRight size={16} />
          <span className="visually-hidden">
            {" "}
            · {s.outlet} · <span lang={s.lang}>{s.title}</span> ·{" "}
            {t("newWindow")}
          </span>
        </a>
      )}
    </section>
  );
}

type References = {
  t: T;
  sources: Article[];
  jump: (id: string, anchor?: string) => void;
};
export function Claims({
  claims,
  sources,
  jump,
  t,
  group,
}: References & { claims: Claim[]; group?: string }) {
  return claims.map((claim, i) => {
    const Icon = icons[claim.kind] ?? BookOpen;
    return (
      <section key={i} data-claim={claim.kind}>
        <h3>
          <Icon size={19} />
          {t(claim.kind)}
        </h3>
        <p>
          {claim.text}{" "}
          {claim.sources.map((id, position) => {
            const index = sources.findIndex((s) => s.id === id);
            const source = sources[index];
            const anchor = group && group + "-" + i + "-" + position;
            if (!source)
              return <small key={position}>{t("unknownReference")}</small>;
            return (
              <button
                key={position}
                id={anchor}
                title={source.outlet + " · " + source.title}
                className="ref"
                onClick={() => jump(id, anchor)}
              >
                {index + 1}
                <span className="visually-hidden">
                  {" "}
                  · {source.outlet} ·{" "}
                  <span lang={source.lang}>{source.title}</span>
                </span>
              </button>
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
  const input = useRef<HTMLInputElement>(null);
  const [draft, setDraft] = useState("");
  function suggest(text: string) {
    setDraft((old) => old || question);
    edit(text);
    input.current?.focus();
  }
  const [question, edit] = useState("");
  const [answer, setAnswer] = useState<{ question: string; claims: Claim[] }>();
  return (
    <div className="ask">
      <h3>
        <Sparkles size={16} />
        {t("ask")}
      </h3>
      <div role="status" className="visually-hidden">
        {answer && (answer.claims.length ? t("answer") : t("unsupported"))}
      </div>
      {answer && (
        <>
          <h3 className="submitted-question" tabIndex={-1} id="story-answer">
            {t("answer")} · {answer.question}
          </h3>
          {answer.claims.length ? (
            <Claims group="answer-ref" claims={answer.claims} {...refs} />
          ) : (
            <p>{t("unsupported")}</p>
          )}
        </>
      )}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!question.trim() || !allowed()) return;
          const focusAnswer = e.currentTarget.contains(document.activeElement);
          setAnswer(undefined);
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
            setDraft("");
            edit("");
            if (focusAnswer)
              requestAnimationFrame(() => {
                if (
                  document.activeElement === document.body ||
                  document.activeElement === input.current
                )
                  document.getElementById("story-answer")?.focus();
              });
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
                onClick={() => suggest(t("translatePrompt"))}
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
                onClick={() => suggest(t("contextQuestion"))}
              >
                {t("askBefore")} →
              </button>
              <button
                type="button"
                className="prep"
                disabled={busy}
                onClick={() => suggest(t("laterQuestion"))}
              >
                {t("askLater")} →
              </button>
            </>
          )}
          <button
            type="button"
            className="prep"
            disabled={busy}
            onClick={() => suggest(t("supportCheck"))}
          >
            {t("askGaps")} →
          </button>
          {last && (
            <button
              type="button"
              className="prep"
              disabled={busy}
              onClick={() =>
                suggest(
                  {
                    it: "Quali sviluppi sono documentati dopo il ",
                    es: "¿Qué novedades se documentan después del ",
                    en: "What developments are documented after ",
                  }[lang] +
                    new Date(last).toLocaleString(lang, {
                      dateStyle: "long",
                      timeStyle: "long",
                      timeZone: "UTC",
                    }) +
                    "?",
                )
              }
            >
              {t("since")} →
            </button>
          )}
        </div>
        {draft && (
          <button
            className="prep"
            type="button"
            disabled={busy}
            onClick={() => {
              edit(draft);
              setDraft("");
              input.current?.focus();
            }}
          >
            {t("restoreDraft")}
          </button>
        )}
        <label htmlFor="story-question">{t("question")}</label>
        <div>
          <input
            ref={input}
            id="story-question"
            aria-describedby="question-notice"
            value={question}
            onChange={(e) => {
              edit(e.target.value);
              setDraft("");
            }}
            aria-label={t("question")}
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
        <small id="question-notice">{t("external")}</small>
      </form>
    </div>
  );
}
