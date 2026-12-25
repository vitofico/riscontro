import { useEffect, useRef, useState } from "react";
import { ArrowDown, ArrowUp, Check, X } from "lucide-react";
import { coverage, remaining } from "./briefing";
import { settingsText } from "./settingsCopy";
import { normalize } from "./signals";
import type { Budget, Language, SourceSettings, Story } from "./data";
import type { Correction, Reason } from "./profile";
import type { Label } from "./i18n";

type T = (id: Label) => string;

export function Headlines({
  story,
  jump,
  t,
}: {
  story: Story;
  jump: (id: string) => void;
  t: T;
}) {
  if (story.sources.length < 2) return null;
  return (
    <details className="headlines">
      <summary>
        {t("headlines")} · {story.sources.length}
      </summary>
      {story.claims.length > 0 && <small>{t("comparisonNote")}</small>}
      <div>
        {coverage(story).map(({ source, shared, kinds }) => (
          <button key={source.id} onClick={() => jump(source.id)}>
            <small>
              {source.outlet} · {source.lang.toUpperCase()}
              {source.primary && " · " + t("institution")}
              {source.format === "video" && " · " + t("clip")}
              {shared &&
                story.sources.some(
                  (s) => s.origin === source.origin && s.lang !== source.lang,
                ) &&
                " · " + t("likelyTranslation")}
            </small>
            <strong lang={source.lang}>{source.title}</strong>
            {source.text && source.text !== source.title && <span lang={source.lang}>{source.text.slice(0,240)}</span>}
            {shared && (
              <small>
                {t("sameOrigin")} · {source.origin}
              </small>
            )}
            {kinds.length > 0 ? (
              <span>
                {kinds.map((kind) => (
                  <b key={kind}>{t(kind)}</b>
                ))}
              </span>
            ) : (
              story.claims.length > 0 && <small>{t("uncited")}</small>
            )}
          </button>
        ))}
      </div>
    </details>
  );
}

const explanation: Record<Reason, Label> = {
  edition: "whyEdition",
  world: "whyWorld",
  discover: "whyDiscover",
  updates: "updates",
  recent: "latest",
  personal: "whyPersonal",
  pinned: "whyPinned",
};

export function ReasonPanel({
  reason,
  adjust,
  correction,
  correct,
  video,
  paused,
  t,
}: {
  reason: Reason;
  adjust: (change: number) => void;
  correction?: Correction;
  correct: (correction?: Correction) => void;
  video: boolean;
  paused: boolean;
  t: T;
}) {
  const [changed, setChanged] = useState(false);
  function choose(change: number) {
    adjust(change);
    setChanged(true);
  }
  return (
    <details className="why">
      <summary>{t("why")}</summary>
      <small>{t(explanation[reason])}</small>
      {!paused &&
        (changed ? (
          <div role="status">
            <Check size={14} />
            {t("adjusted")}
          </div>
        ) : (
          <div>
            <button onClick={() => choose(2)}>
              <ArrowUp size={14} />
              {t("moreLike")}
            </button>
            <button onClick={() => choose(-2)}>
              <ArrowDown size={14} />
              {t("lessLike")}
            </button>
            {correction ? (
              <button onClick={() => correct()}>
                {t("restored")} · {t(correction)}
              </button>
            ) : (
              <>
                <button onClick={() => correct("wrongCountry")}>
                  {t("wrongCountry")}
                </button>
                <button onClick={() => correct("duplicate")}>
                  {t("duplicate")}
                </button>
                {video && (
                  <button onClick={() => correct("fewerVideos")}>
                    {t("fewerVideos")}
                  </button>
                )}
              </>
            )}
            <small>{t("localChoice")}</small>
          </div>
        ))}
    </details>
  );
}

export function Usage({
  budget,
  hits,
  t,
}: {
  budget: Budget;
  hits?: number;
  t: T;
}) {
  const info = remaining(budget);
  return (
    <>
      <dl className="usage">
        <div>
          <dt>{t("remaining")}</dt>
          <dd>{info.total}</dd>
        </div>
        <div>
          <dt>{t("automaticLeft")}</dt>
          <dd>{info.preparation}</dd>
        </div>
        <div>
          <dt>{t("manualCount")}</dt>
          <dd>{info.manual}</dd>
        </div>
        {hits !== undefined && (
          <div>
            <dt>{t("reused")}</dt>
            <dd>{hits}</dd>
          </div>
        )}
      </dl>
      <small>{t("cacheNote")}</small>
    </>
  );
}

export function SourcePanel({
  lang,
  settings,
  save,
  close,
  t,
}: {
  lang: Language;
  settings: SourceSettings;
  save: (muted: string[]) => Promise<void>;
  close: () => void;
  t: T;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [muted, setMuted] = useState(() => new Set(settings.muted));
  const [status, setStatus] = useState<"idle" | "saving" | "error">("idle");
  const saving = status === "saving";
  const s = settingsText(lang);
  const [query, search] = useState("");
  const [onlyMuted, filter] = useState(false);
  const dirty = muted.size !== settings.muted.length ||
    settings.muted.some((name) => !muted.has(name));
  const terms = normalize(query).split(" ");
  const results = settings.outlets.filter((name) => {
    if (onlyMuted && !muted.has(name)) return false;
    const text = normalize(name);
    return terms.every((term) => text.includes(term));
  });
  function change(next: Set<string>) {
    setMuted(next);
    setStatus("idle");
  }
  function dismiss() {
    if (!saving && (!dirty || window.confirm(s("discard")))) ref.current?.close();
  }
  const valid = settings.outlets.some(
    (name) => !name.startsWith("@") && !muted.has(name),
  );
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      className="outlets"
      aria-label={t("manageOutlets")}
      onCancel={(event) => {
        event.preventDefault();
        dismiss();
      }}
      onClose={close}
    >
      <div className="line">
        <h2>{t("manageOutlets")}</h2>
        <button disabled={saving} onClick={dismiss} aria-label={t("close")}>
          <X />
        </button>
      </div>
      <small>{t("feedHelp")}</small>
      <input type="search" value={query} aria-label={s("sourceSearch")}
        placeholder={s("sourceSearch")} onChange={e => search(e.target.value)} />
      <div className="claim-outline">
        <button aria-pressed={onlyMuted} onClick={() => filter(!onlyMuted)}>
          {s("muted")} · {muted.size}
        </button>
        <button disabled={saving || !muted.size} onClick={() => change(new Set())}>
          {t("enableAll")}
        </button>
        {dirty && <button disabled={saving} onClick={() => change(new Set(settings.muted))}>
          {s("reset")}
        </button>}
      </div>
      <small role="status">
        {saving ? t("loading") : t("matchesCount") + " · " + results.length + "/" + settings.outlets.length}
        {!results.length && <button className="prep" onClick={() => { search(""); filter(false); }}>
          {s("clearSearch")}
        </button>}
      </small>
      <div className="outlet-list">
        {results.map((name) => (
          <label key={name}>
            <input
              type="checkbox"
              checked={!muted.has(name)}
              disabled={saving}
              onChange={(e) => {
                const next = new Set(muted);
                if (e.target.checked) next.delete(name);
                else next.add(name);
                change(next);
              }}
            />
            {name}
          </label>
        ))}
      </div>
      {!valid && (
        <p className="alert" role="alert">
          {t("oneRequired")}
        </p>
      )}
      {status === "error" && (
        <p className="alert" role="alert">
          {t("error")}
        </p>
      )}
      <button
        className="primary"
        disabled={!valid || saving}
        onClick={async () => {
          setStatus("saving");
          try {
            await save([...muted]);
            close();
          } catch {
            setStatus("error");
          }
        }}
      >
        {t(saving ? "loading" : "save")}
      </button>
    </dialog>
  );
}
