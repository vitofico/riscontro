import { useRef, useState } from "react";
import { BellPlus, Send, Sparkles, X } from "lucide-react";
import { type Story, type Claim, type Budget, type Language } from "./data";
import { translate } from "./i18n";
import { Claims, Evidence } from "./Reader";
import { type Requester } from "./session";
import { watchLimit, watched } from "./watch";
import "./coverageTools.css";

export function WatchSettings({
  lang,
  watch,
  change,
}: {
  lang: Language;
  watch: string[];
  change: (list: string[]) => void;
}) {
  const t = translate(lang);
  const [value, setValue] = useState("");
  const next = watched([...watch, value]);
  const full = watch.length >= watchLimit;
  const invalid = !!value.trim() && next.length === watch.length;
  return (
    <section className="watch-settings">
      <h3>
        <BellPlus size={17} />
        {t("watchTitle")}{" "}
        <small>
          {watch.length}/{watchLimit}
        </small>
      </h3>
      <p>{t("watchHint")}</p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (next.length <= watch.length) return;
          change(next);
          setValue("");
        }}
      >
        <input
          value={value}
          onChange={(e) => setValue(e.target.value)}
          disabled={full}
          aria-label={t("watchTitle")}
          placeholder={t("watchExample")}
          autoComplete="off"
        />
        <button
          className="primary"
          disabled={full || next.length === watch.length}
        >
          {t("follow")}
        </button>
      </form>
      {full ? (
        <small role="status">{t("watchFull")}</small>
      ) : (
        invalid && <small role="status">{t("watchValid")}</small>
      )}
      {watch.length > 0 && (
        <div className="watch-tags">
          {watch.map((phrase) => (
            <button
              key={phrase}
              type="button"
              aria-label={t("unfollow") + " " + phrase}
              onClick={() => change(watch.filter((s) => s !== phrase))}
            >
              <span>{phrase}</span>
              <X size={15} />
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

type Response = { status?: "insufficient_query"; claims: Claim[]; events: Story[]; budget: Budget };
type Props = {
  lang: Language;
  api: Requester;
  feed: Story[];
  choose: (id: string) => void;
  hidden: boolean;
  events: Story[];
  token: string;
  busy: boolean;
  allowed: () => boolean;
  run: (action: () => Promise<void>) => void;
  onBudget: (b: Budget) => void;
};

export function AskEdition({
  lang,
  api,
  feed,
  choose,
  hidden,
  events,
  token,
  busy,
  allowed,
  run,
  onBudget,
}: Props) {
  const t = translate(lang);
  const [question, setQuestion] = useState("");
  const [explicit, restrict] = useState(false);
  const [previous, setAnswer] = useState<Response & { question: string }>();
  const [expanded, setExpanded] = useState(false);
  const answer = previous?.events.every((match) =>
    events.some((item) => item.id === match.id && item.version === match.version)
  ) ? previous : undefined;
  const [source, show] = useState("");
  const panel = useRef<HTMLDivElement>(null);
  const stories = feed.slice(0, 8);
  const sources =
    answer?.events.flatMap((s) => s.sources).filter((s) => !s.social) ?? [];
  const active = sources.findIndex((s) => s.id === source);
  function jump(id: string) {
    show(id);
    requestAnimationFrame(() => panel.current?.focus());
  }
  if (hidden) return null;
  return (
    <details className="edition-question" open={expanded}
      onToggle={(event) => setExpanded(event.currentTarget.open)}>
      <summary>
        <Sparkles size={16} /> {t("askEdition")}
      </summary>
      <div>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const text = question.trim();
            if (busy || !text || (explicit && !stories.length) || !allowed())
              return;
            setAnswer(undefined);
            show("");
            run(async () => {
              const response = await api<Response>("ask", {
                lang,
                question: text,
                token: token || undefined,
                ids: explicit ? stories.map((s) => s.id) : undefined,
              });
              onBudget(response.budget);
              setAnswer({ ...response, question: text });
              if (response.status !== "insufficient_query") setQuestion("");
            });
          }}
        >
          <label>
            <input
              type="checkbox"
              checked={explicit}
              disabled={busy}
              onChange={(e) => restrict(e.target.checked)}
            />
            {t("limitScope")} ({stories.length})
          </label>
          {explicit && (
            <ol>
              {stories.map((s) => (
                <li key={s.id} lang={s.sources[0]?.lang}>
                  {s.title}
                </li>
              ))}
            </ol>
          )}
          {!explicit && <small>{t("retrievalNote")}</small>}
          <div className="edition-entry">
            <input
              required
              autoComplete="off"
              disabled={busy}
              maxLength={1000}
              aria-label={t("askEdition")}
              placeholder={t("editionExample")}
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
            />
            <button
              className="primary"
              disabled={
                busy || !question.trim() || (explicit && !stories.length)
              }
            >
              <Send size={16} />
              {t(busy ? "loading" : "send")}
            </button>
          </div>
          <small>{t("external")}</small>
        </form>
        {previous && !answer && <p role="status">{t("stale")}</p>}
        {answer && (
          <div className="edition-answer">
            <h2>{answer.question}</h2>
            <small role="status">
              {answer.status === "insufficient_query"
                ? t("addSearchTerms")
                : answer.claims.length
                ? t("aiNote")
                : answer.events.length
                  ? t("unsupported")
                  : t("noSearchResults")}
            </small>
            {answer.events.length > 0 && (
              <details className="matched-stories">
                <summary>{t("matchesCount")} · {answer.events.length}</summary>
                <ol>
                  {answer.events.map((event) => (
                    <li key={event.id}>
                      <button type="button" lang={event.sources[0]?.lang}
                        onClick={() => choose(event.id)}>
                        {event.title}
                      </button>
                    </li>
                  ))}
                </ol>
              </details>
            )}
            <Claims
              claims={answer.claims}
              sources={sources}
              jump={jump}
              t={t}
            />
            {active >= 0 && (
              <div ref={panel} tabIndex={-1} className="edition-evidence">
                <Evidence lang={lang} s={sources[active]} index={active} />
              </div>
            )}
          </div>
        )}
      </div>
    </details>
  );
}
