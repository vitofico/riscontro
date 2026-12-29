import { editionCopy } from "./editionCopy";
import { useEffect, useRef, useState } from "react";
import { X, BookOpen, ShieldCheck, Sparkles, ArrowUpRight } from "lucide-react";
import { Usage } from "./BriefingTools";
import { authText } from "./authCopy";
import { translate } from "./i18n";
import { settingsText } from "./settingsCopy";
import { toggle, type Profile } from "./profile";
import { dateTime, type Budget, type Edition, type Language } from "./data";
import type { Requester } from "./session";
import "./settings.css";

export const languages = {
  it: "Italiano",
  es: "Español",
  en: "English",
  fr: "Français",
  de: "Deutsch",
};
export function upcomingRuns(hour:number, now=Date.now()) {
  const first=new Date(now);
  first.setUTCHours(hour,0,0,0);
  if(first.getTime()<now) first.setUTCDate(first.getUTCDate()+1);
  return [first,new Date(first.getTime()+86400000)];
}
/** A stored UTC hour with the local time of its next run first. */
export function hourLabel(hour:number, lang:Language, now=Date.now()) {
  const local=upcomingRuns(hour,now)[0].toLocaleTimeString(lang,{hour:"2-digit",minute:"2-digit"});
  return `${local} (${String(hour).padStart(2,"0")}:00 UTC)`;
}

export function Settings({
  appearance, openAccount,
  edition,
  lang,
  api,
  profile,
  account,
  patch,
  forget,
  token,
  setToken,
  preferMulti,
  prioritize,
  prompt,
  close,
  update,
  changeLanguage,
  sources,
  sync,
}: {
  edition: Edition;
  lang: Language;
  api: Requester;
  profile: Profile;
  account: boolean;
  patch: (changes: Partial<Profile>) => void;
  forget: () => void;
  token: string;
  setToken: (v: string) => void;
  preferMulti: boolean;
  prioritize: (v: boolean) => void;
  prompt: boolean;
  close: (notice?: string) => void;
  update: (change: Partial<Edition>) => void;
  changeLanguage: (lang: Language) => void;
  appearance: () => void;
  openAccount: () => void;
  sources: () => void;
  sync: { failed: boolean; syncing: boolean; retry: () => void };
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const t = translate(lang),
    a = authText(lang),
    s = settingsText(lang);
  const { budget, schedule, managed, live, route } = edition;
  const [query, search] = useState("");
  const searchField = useRef<HTMLInputElement>(null);
  const [section, choose] = useState("budget");
  const [busy, working] = useState(false);
  const [message, tell] = useState("");
  const [error, warn] = useState("");
  const initial = {
    limit: String(budget.limit),
    automatic: String(budget.automatic),
    hour: String(schedule?.hour ?? ""),
    language: schedule?.lang ?? lang,
    token,
  };
  const [draft, setDraft] = useState(initial);
  const modify = (fields: Partial<typeof draft>) => {
    setDraft({ ...draft, ...fields });
    warn("");
    tell("");
  };
  const limit = Number(draft.limit),
    automatic = Number(draft.automatic);
  const validBudget = draft.limit !== "" && draft.automatic !== "" &&
    Number.isInteger(limit) && limit >= 0 && limit <= 1000 &&
    Number.isInteger(automatic) && automatic >= 0 && automatic <= 100;
  const budgetChanged =
    limit !== budget.limit || automatic !== budget.automatic;
  const scheduleChanged =
    live &&
    managed &&
    (draft.hour !== initial.hour ||
      (draft.hour !== "" && draft.language !== initial.language));
  const dirty =
    budgetChanged ||
    scheduleChanged ||
    draft.token !== token ||
    draft.limit === "" ||
    draft.automatic === "";
  const dismiss = () => !busy && (!dirty || window.confirm(s("discard")));
  // The browser can close the dialog itself: it honours only one refused
  // Escape in a row. Every other close is reported by the code that asks for it.
  const reported = useRef(false);
  function shut() {
    reported.current = true;
    ref.current?.close();
  }
  function leave(next?: () => void) {
    if (!dismiss()) return;
    shut();
    close();
    next?.();
  }
  useEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    if (prompt) dialog.querySelector<HTMLInputElement>("[name=token]")?.focus();
    return () => {
      reported.current = true;
      dialog.close();
    };
  }, []);
  async function save() {
    if (busy) return;
    working(true);
    warn("");
    let accepted = budget;
    let committed = false;
    try {
      if (budgetChanged) {
        accepted = await api<Budget>("me/budget", { limit, automatic });
        committed = true;
        update({ budget: accepted });
        setDraft((old) => ({
          ...old,
          limit: String(accepted.limit),
          automatic: String(accepted.automatic),
        }));
      }
      if (scheduleChanged) {
        const changed = await api<Pick<Edition, "schedule">>("me/schedule", {
          hour: draft.hour === "" ? null : Number(draft.hour),
          lang: draft.language,
        });
        update({ schedule: changed.schedule });
      }
      setToken(draft.token.trim());
      shut();
      const notices = [];
      if (committed)
        notices.push(
          t("budgetSaved") + " · " + t("limit") + " " + accepted.limit,
        );
      if (scheduleChanged) notices.push(s("scheduleSaved"));
      if (draft.token !== token) notices.push(s("tokenSaved"));
      close(notices.join(" · ") || undefined);
    } catch {
      warn(committed ? s("partial") : t("error"));
    } finally {
      working(false);
    }
  }
  const grouped = [
    [
      "budget",
      t("ai"),
      Sparkles,
      [
        ...(live && managed ? [s("schedule"), t("auto"), s("scheduledLanguage")] : []),
        t("limit"),
        t("share"),
        ...(route && !managed ? [t("session"), t("clearToken")] : []),
        t("prepared"),
        t("remaining"),
      ],
    ],
    [
      "reading",
      s("reading"),
      BookOpen,
      [
        ...(live ? [t("pin"), s("multiple"), s("prefer")] : []),
        s("appearance"),
        t("language"),
        t("order"),
        ...(edition.sources ? [t("manageOutlets")] : []),
        ...(account ? [a("account")] : []),
      ],
    ],
    [
      "privacy",
      s("privacy"),
      ShieldCheck,
      [t("hideGraphic"), t("pause"), t("forget"), ...(account ? [editionCopy(lang)("keep_reading"), a("sync"), a("sessions")] : [])],
    ],
  ] as const;
  const fold = (v: string) =>
    v.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const results = grouped.filter(([, name, , terms]) =>
    fold([name, ...terms].join(" ")).includes(fold(query.trim())),
  );
  const current = results.some(([id]) => id === section)
    ? section
    : results[0]?.[0];
  const runs=upcomingRuns(Number(draft.hour));
  return (
    <dialog
      className="settings"
      ref={ref}
      aria-labelledby="settings-heading"
      onCancel={(e) => {
        e.preventDefault();
        leave();
      }}
      onClose={() => {
        if (!reported.current) close();
      }}
    >
      <div className="settings-header">
        <h2 id="settings-heading">{s("title")}</h2>
        <button disabled={busy} aria-label={t("close")} onClick={() => leave()}>
          <X />
        </button>
      </div>
      <div className="settings-layout">
        <div className="settings-menu">
          <div className="settings-find">
          <input
            ref={searchField}
            type="search"
            aria-label={s("search")}
            placeholder={s("search")}
            value={query}
            onChange={(e) => search(e.target.value)}
          />
          {query && <button aria-label={s("clearSearch")} title={s("clearSearch")}
            onClick={() => { search(""); searchField.current?.focus(); }}>
            <X size={16} />
          </button>}
          </div>
          <nav aria-label={s("title")}>
            {results.map(([id, name, Icon]) => (
              <button
                key={id}
                aria-pressed={id === current}
                onClick={() => choose(id)}
              >
                <Icon size={18} />
                {name}
                {id === "budget" && dirty ? " •" : ""}
              </button>
            ))}
          </nav>
        </div>
        <div className="settings-content" key={current}>
          {!current && <p role="status">{s("nothing")}</p>}
          {current === "budget" && (
            <form
              id="budget-form"
              onSubmit={(e) => {
                e.preventDefault();
                void save();
              }}
            >
              <h3>{t("ai")}</h3>
              <div className="settings-summary">
                <div id="budget-usage">
                  <strong>
                    {budget.spent} / {budget.limit}
                  </strong>{" "}
                  {t("limit")} {!budget.limit && t("noAllowance")}
                </div>
                <progress
                  max={budget.limit || 1}
                  value={budget.spent}
                  aria-label={t("limit")}
                  aria-describedby="budget-usage"
                />
                <small>
                  {t("reset")} · {dateTime(budget.reset, lang)}
                </small>
                <Usage budget={budget} hits={edition.usage?.cacheHits} t={t} />
              </div>
              <fieldset disabled={busy}>
                <div className="settings-fields">
                  <label>
                    {t("limit")} <small>0–1000</small>
                    <input
                      type="number"
                      name="limit"
                      min="0"
                      max="1000"
                      required
                      value={draft.limit}
                      onChange={(e) => modify({ limit: e.target.value })}
                    />
                  </label>
                  <label>
                    {t("share")} <small>0–100%</small>
                    <input
                      type="number"
                      name="automatic"
                      min="0"
                      max="100"
                      required
                      value={draft.automatic}
                      onChange={(e) => modify({ automatic: e.target.value })}
                    />
                  </label>
                </div>
                <p role="status">
                  {t("prepared")} · {validBudget ? Math.floor((limit * automatic) / 100) : "—"} / {s("day")}
                </p>
                {managed && (
                  <small>
                    {t("managed")} · {route}
                  </small>
                )}
                {live && managed && (
                  <>
                    <h4>{s("schedule")}</h4>
                    {schedule?.active === false && (
                      <small>{s("schedulePaused")}</small>
                    )}
                    {draft.hour === "" && <small>{s("scheduleOff")}</small>}
                    <label>
                      {t("auto")}
                      <select
                        name="hour"
                        value={draft.hour}
                        onChange={(e) => modify({ hour: e.target.value })}
                      >
                        <option value="">{t("off")}</option>
                        {Array.from({ length: 24 }, (_, i) => (
                          <option
                            value={i}
                            key={i}
                            disabled={schedule?.active === false}
                          >
                            {hourLabel(i, lang)}
                          </option>
                        ))}
                      </select>
                    </label>
                    {draft.hour !== "" && (
                      <>
                        <small>
                          {s("localTime")} ·{" "}
                          {runs.map(run=>run.toLocaleString(lang, {
                            month:"short",day:"numeric",
                            weekday: "short",
                            hour: "2-digit",
                            minute: "2-digit",
                            timeZoneName: "short",
                          })).join(" · ")}
                        </small>
                        <label>
                          {s("scheduledLanguage")}
                          <select
                            disabled={schedule?.active === false}
                            name="scheduledLanguage"
                            value={draft.language}
                            onChange={(e) =>
                              modify({ language: e.target.value as Language })
                            }
                          >
                            {Object.entries(languages).map(([v, n]) => (
                              <option key={v} value={v}>
                                {n}
                              </option>
                            ))}
                          </select>
                        </label>
                      </>
                    )}
                  </>
                )}
                {!!route && !managed && (
                  <>
                    <label>
                      {t("session")} · {route}
                      <input
                        type="password"
                        autoComplete="off"
                        name="token"
                        aria-describedby="token-guidance"
                        value={draft.token}
                        onChange={(e) => modify({ token: e.target.value })}
                      />
                    </label>
                    <small id="token-guidance">
                      {prompt && t("token")} {t("hint")}
                    </small>
                    {(token || draft.token) && (
                      <button
                        type="button"
                        onClick={() => {
                          modify({ token: "" });
                          setToken("");
                          tell(t("tokenCleared"));
                        }}
                      >
                        {t("clearToken")}
                      </button>
                    )}
                  </>
                )}
                <small>{t("disclosure")}</small>
              </fieldset>
            </form>
          )}
          {(current === "reading" || current === "privacy") && (
            <section className="preferences">
              <h3>{current === "reading" ? s("reading") : s("privacy")}</h3>
              <small>
                {t("immediate")} {account ? a("syncNote") : t("local")}
              </small>
              {account && (
                <p role="status">
                  {sync.failed ? (
                    <>
                      {a("syncError")}{" "}
                      <button onClick={sync.retry}>{t("retry")}</button>
                    </>
                  ) : sync.syncing ? (
                    a("syncing")
                  ) : (
                    a("sync")
                  )}
                </p>
              )}
              {current === "reading" ? (
                <>
                  <label>
                    {t("language")}
                    <select
                      value={lang}
                      onChange={(e) =>
                        leave(() => changeLanguage(e.target.value as Language))
                      }
                    >
                      {Object.entries(languages).map(([id, name]) => (
                        <option key={id} value={id}>
                          {name}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button onClick={() => leave(appearance)}>
                    {s("appearance")}
                    <ArrowUpRight size={16} />
                  </button>
                  {edition.sources && (
                    <button onClick={() => leave(sources)}>
                      {t("manageOutlets")}
                      <ArrowUpRight size={16} />
                    </button>
                  )}
                  {live && (
                    <fieldset>
                      <legend>{t("pin")}</legend>
                      <div className="scopes">
                        {(["IT", "ES", "EU", "WORLD"] as const).map((c) => (
                          <button
                            key={c}
                            aria-pressed={profile.pins.includes(c)}
                            onClick={() =>
                              patch({ pins: toggle(profile.pins, c) })
                            }
                          >
                            {t(c)}
                          </button>
                        ))}
                      </div>
                    </fieldset>
                  )}
                  {live && (
                    <label>
                      <input
                        type="checkbox"
                        aria-describedby={profile.chronological ? "order-locked" : undefined}
                        checked={preferMulti && !profile.chronological}
                        disabled={profile.chronological}
                        onChange={() => prioritize(!preferMulti)}
                      />
                      {s("prefer")} · {t("localOnly")}
                    </label>
                  )}
                  {live && profile.chronological && <small id="order-locked">{s("orderNote")}</small>}
                  <label>
                    <input
                      type="checkbox"
                      checked={profile.chronological}
                      onChange={() =>
                        patch({ chronological: !profile.chronological })
                      }
                    />
                    {t("order")}
                  </label>
                </>
              ) : (
                <>
                  <small>{t("privacy")}</small>
                  <label>
                    <input
                      type="checkbox"
                      checked={!!profile.soften}
                      onChange={() => patch({ soften: !profile.soften })}
                    />
                    {t("hideGraphic")} · {t("localOnly")}
                  </label>
                  <label>
                    <input
                      type="checkbox"
                      checked={profile.paused}
                      onChange={() => patch({ paused: !profile.paused })}
                    />
                    {t("pause")}
                  </label>
                  {account && <label>{editionCopy(lang)("keep_reading")}
                    <select value={profile.retention??7} onChange={e=>{
                      const retention=Number(e.target.value);
                      patch({retention,places:retention?profile.places:{}});
                    }}>
                    {([0,1,7,30] as const).map(days=><option key={days} value={days}>
                      {editionCopy(lang)(({0:"retention_off",1:"day_one",7:"day_seven",30:"day_month"} as const)[days])}
                    </option>)}
                    </select>
                  </label>}
                  <button
                    className="erase"
                    disabled={
                      !account && ![
                        profile.corrections ?? {},
                        profile.read,
                        profile.positions ?? {},
                        profile.signals,
                      ].some((o) => Object.keys(o).length)
                    }
                    onClick={() => {
                      if (window.confirm(t("confirmErase"))) {
                        forget();
                        tell(t("erased"));
                      }
                    }}
                  >
                    {t("forget")}
                  </button>
                  <a
                    href="https://github.com/vitofico/riscontro"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    Riscontro · GitHub ↗
                  </a>
                </>
              )}
              {account && (
                <button onClick={() => leave(openAccount)}>
                  {a("account")} · {a("sessions")}
                  <ArrowUpRight size={16} />
                </button>
              )}
            </section>
          )}
        </div>
      </div>
      <div className="settings-footer">
        <span role="status">
          {busy ? t("loading") : message || (dirty ? s("changes") : "")}
        </span>
        {error && (
          <span className="alert" role="alert">
            {error}
          </span>
        )}
        {dirty && (
          <button disabled={busy} onClick={() => modify(initial)}>
            {s("reset")}
          </button>
        )}
        {current === "budget" ? (
          <button className="primary" form="budget-form" disabled={busy}>
            {t("save")}
          </button>
        ) : (
          dirty && (
            <button
              onClick={() => {
                search("");
                choose("budget");
              }}
            >
              {t("ai")}
            </button>
          )
        )}
      </div>
    </dialog>
  );
}
