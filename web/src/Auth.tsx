import { useImperativeHandle, useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowRight,
  CircleUserRound,
  Globe2,
  KeyRound,
  LogOut,
  Monitor,
  X,
} from "lucide-react";
import { AppearanceControl } from "./AppearanceControl";
import { Artwork } from "./Artwork";
import { translate } from "./i18n";
import { authText, authFailure, type AuthLabel } from "./authCopy";
import { dateTime, type Language } from "./data";
import {
  client,
  providerAddress,
  strongEnough,
  usernamePattern,
  type Device,
  type Requester,
  type Session,
} from "./session";
import { fetchProfile, local, readingLanguage, type AccountSync } from "./sync";
import "./account.css";

type Active = {
  session: Session;
  api: Requester;
  account?: AccountSync;
};
export type Access = Active & { end: () => void };
const publicLanguage = "riscontro.login.language";
const exchange = "riscontro.session.change";
function notify() {
  try {
    localStorage.setItem(exchange, String(Date.now()));
  } catch {
    /* Focus also rechecks the cookie. */
  }
}
function routeError() {
  const url = new URL(location.href);
  const message = url.searchParams.get("auth_error");
  if (!message) return;
  url.searchParams.delete("auth_error");
  history.replaceState(null, "", url);
  return authFailure(new Error(message));
}
export function AuthGate({
  children,
}: {
  children: (access: Access) => ReactNode;
}) {
  const [lang, change] = useState<Language>(() => readingLanguage(local(publicLanguage)));
  const [issue, setIssue] = useState<AuthLabel | undefined>(routeError);
  const [active, setActive] = useState<Active>();
  const [failed, fail] = useState(false);
  const [epoch, advance] = useState(0);
  const t = translate(lang),
    a = authText(lang);
  function reset() {
    setActive(undefined);
    fail(false);
    advance((n) => n + 1);
  }
  function end() {
    history.replaceState(null, "", "/");
    notify();
    setIssue(undefined);
    reset();
  }
  useEffect(() => {
    const ctrl = new AbortController();
    const query = client(null, ctrl.signal);
    let loaded: Session | undefined;
    function expire() {
      if (ctrl.signal.aborted) return;
      ctrl.abort();
      history.replaceState(null, "", "/");
      reset();
    }
    let loading = false;
    async function load() {
      if (loading) return;
      loading = true;
      try {
        const session = await query<Session>("auth/session");
        if (
          typeof session.enabled !== "boolean" ||
          (session.user &&
            (!session.user.session || !session.user.id || !session.enabled))
        )
          throw new Error();
        const api = client(session.user, ctrl.signal, expire);
        const account = session.user
          ? { api, id: session.user.id, initial: await fetchProfile(api) }
          : undefined;
        if (ctrl.signal.aborted) return;
        loaded = session;
        fail(false);
        setActive({ session, account, api });
      } catch {
        if (!ctrl.signal.aborted) fail(true);
      } finally {
        loading = false;
      }
    }
    let checking = false;
    async function check() {
      if (document.hidden || checking || ctrl.signal.aborted) return;
      if (!loaded) return load();
      checking = true;
      try {
        const now = await query<Session>("auth/session");
        if (
          now.enabled !== loaded.enabled ||
          now.user?.session !== loaded.user?.session ||
          now.user?.id !== loaded.user?.id
        )
          expire();
      } catch (error) {
        // A failed connection says nothing about the session. Keep the page.
        if (loaded.user && error instanceof Error && ["session", "identity_changed"].includes(error.message))
          expire();
      } finally {
        checking = false;
      }
    }
    function restore(e: PageTransitionEvent) {
      if (e.persisted) expire();
    }
    function changed(e: StorageEvent) {
      if (e.key === exchange || e.key === null) expire();
    }
    window.addEventListener("storage", changed);
    window.addEventListener("pageshow", restore);
    window.addEventListener("focus", check);
    window.addEventListener("online", check);
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, 60000);
    void load();
    return () => {
      ctrl.abort();
      clearInterval(timer);
      window.removeEventListener("storage", changed);
      window.removeEventListener("pageshow", restore);
      window.removeEventListener("focus", check);
      window.removeEventListener("online", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [epoch]);
  useEffect(() => {
    if (!active || (active.session.enabled && !active.session.user))
      document.documentElement.lang = lang;
  }, [lang, active]);
  if (active && (!active.session.enabled || active.session.user)) {
    return (
      <div key={epoch}>
        {issue && (
          <div className="wrap alert" role="alert">
            {a(issue)}{" "}
            <button onClick={() => setIssue(undefined)}>{t("close")}</button>
          </div>
        )}
        {children({ ...active, end })}
      </div>
    );
  }
  return (
    <div className="signin wrap">
      <div className="bar">
        <a href="/" className="brand">
          <img src="/mark.svg" alt="" />
          Riscontro
        </a>
        <AppearanceControl lang={lang} />
        <label>
          <Globe2 size={16} />
          <select
            aria-label={t("language")}
            value={lang}
            onChange={(event) => {
              const value = event.target.value as Language;
              change(value);
              try {
                localStorage.setItem(publicLanguage, value);
              } catch {
                /* session only */
              }
            }}
          >
            <option value="it">Italiano</option>
            <option value="es">Español</option>
            <option value="en">English</option>
            <option value="fr">Français</option>
            <option value="de">Deutsch</option>
          </select>
        </label>
      </div>
      <main className="welcome">
        <div>
          <h1>{a("intro")}</h1>
          <p>{a("pitch")}</p>
          <Artwork id="rent-vote" />
        </div>
        <div className="sheet">
          {failed ? (
            <>
              <p role="alert">{a("unavailable")}</p>
              <button className="primary" onClick={reset}>
                {t("retry")}
              </button>
            </>
          ) : active ? (
            <Login
              active={active}
              lang={lang}
              issue={issue}
              enter={() => {
                notify();
                setIssue(undefined);
                reset();
              }}
            />
          ) : (
            <p role="status">{t("loading")}</p>
          )}
        </div>
      </main>
      <footer>
        <a
          href="https://github.com/vitofico/riscontro"
          target="_blank"
          rel="noopener noreferrer"
        >
          Riscontro · GitHub ↗
        </a>
      </footer>
    </div>
  );
}
function Login({
  active,
  lang,
  issue,
  enter,
}: {
  active: Active;
  lang: Language;
  issue?: AuthLabel;
  enter: () => void;
}) {
  const a = authText(lang);
  const heading = useRef<HTMLHeadingElement>(null);
  const [username, setUsername] = useState("");
  const [create, register] = useState(false);
  const [visible, reveal] = useState(false);
  useEffect(() => {
    const mask = () => reveal(false);
    window.addEventListener("blur", mask);
    return () => window.removeEventListener("blur", mask);
  }, []);
  const [error, setError] = useState<AuthLabel | undefined>(issue);
  const [busy, setBusy] = useState(false);
  const { oidc, local, signup } = active.session;
  useEffect(() => {
    document.title = a(create ? "register" : "login") + " · Riscontro";
  }, [lang, create]);
  return (
    <>
      <h2 ref={heading} tabIndex={-1}>
        {a(create ? "register" : "login")}
      </h2>
      {error && (
        <p role="alert" className="alert" id="login-error">
          {a(error)}
        </p>
      )}
      {oidc && !create && (
        <>
          <a
            className="oidc"
            href={busy ? undefined : "/auth/login/oidc"}
            role="link"
            aria-disabled={busy}
            onClick={(event) => {
              if (busy) event.preventDefault();
            }}
          >
            <KeyRound size={17} />
            {a("oidc")}
          </a>
          {local && (
            <>
              <small>{a("externalHint")}</small>
              <div className="divider">{a("or")}</div>
            </>
          )}
        </>
      )}
      {local && (
        <form
          key={String(create)}
          onSubmit={async (event) => {
            event.preventDefault();
            if (busy) return;
            reveal(false);
            const form = event.currentTarget;
            const fields = new FormData(form);
            const username = String(fields.get("username")).trim();
            const password = String(fields.get("password"));
            if (!username) {
              setError("usernameRequired");
              event.currentTarget
                .querySelector<HTMLInputElement>("[name=username]")
                ?.focus();
              return;
            }
            if (create && !strongEnough(password)) {
              setError("passwordHelp");
              event.currentTarget
                .querySelector<HTMLInputElement>("[name=password]")
                ?.focus();
              return;
            }
            if (create && fields.get("confirm") !== password) {
              setError("mismatch");
              event.currentTarget
                .querySelector<HTMLInputElement>("[name=confirm]")
                ?.focus();
              return;
            }
            setBusy(true);
            setError(undefined);
            try {
              const reply = await active.api<Session>(
                create ? "auth/register" : "auth/login",
                { username, password },
              );
              if (!reply.user) throw new Error("credentials");
              enter();
            } catch (e) {
              const failure = authFailure(e);
              setError(failure);
              setBusy(false);
              if (failure === "credentials" || failure === "taken") {
                const field = form.querySelector<HTMLInputElement>(
                  failure === "taken" ? "[name=username]" : "[name=password]",
                );
                field?.focus();
                field?.select();
              }
            }
          }}
        >
          <label>
            {a("username")}
            <input
              name="username"
              readOnly={busy}
              value={username}
              onChange={(e) => {
                setUsername(e.target.value);
                if (error === "usernameRequired" || error === "taken" || error === "credentials")
                  setError(undefined);
              }}
              aria-invalid={error === "usernameRequired" || error === "taken"}
              aria-describedby={
                error === "usernameRequired" || error === "taken"
                  ? "login-error"
                  : create
                    ? "username-help"
                    : undefined
              }
              required
              autoCapitalize="none"
              spellCheck={false}
              autoComplete="username"
              pattern={create ? usernamePattern : undefined}
              maxLength={64}
            />
          </label>
          {create && <small id="username-help">{a("usernameHelp")}</small>}
          <label>
            {a("password")}
            <input
              type={visible ? "text" : "password"} autoCapitalize="none" autoCorrect="off" spellCheck={false}
              name="password"
              required
              readOnly={busy}
              aria-describedby={error === "credentials" ? "login-error" : create ? "signup-help" : undefined}
              aria-invalid={error === "passwordHelp" || error === "credentials"}
              onChange={() => {
                if (error === "passwordHelp" || error === "mismatch" || error === "credentials")
                  setError(undefined);
              }}
              autoComplete={create ? "new-password" : "current-password"}
            />
          </label>
          {create && (
            <>
              <small id="signup-help">{a("passwordHelp")}</small>
              <label>
                {a("confirm")}
                <input
                  type={visible ? "text" : "password"} autoCapitalize="none" autoCorrect="off" spellCheck={false}
                  name="confirm"
                  readOnly={busy}
                  aria-invalid={error === "mismatch"}
                  aria-describedby={
                    error === "mismatch" ? "login-error" : undefined
                  }
                  onChange={() => {
                    if (error === "mismatch") setError(undefined);
                  }}
                  required
                  autoComplete="new-password"
                />
              </label>
            </>
          )}
          <label className="reveal-password">
            <input type="checkbox" checked={visible} disabled={busy} onChange={(e) => reveal(e.target.checked)} />
            {a("revealPassword")}
          </label>
          <button type="submit" className="primary" disabled={busy}>
            {a(create ? "register" : "login")}
            <ArrowRight size={16} />
          </button>
          {busy && <small role="status">{translate(lang)("loading")}</small>}
          {signup && (
            <button
              type="button"
              className="switch"
              disabled={busy}
              onClick={() => {
                reveal(false);
                register(!create);
                requestAnimationFrame(() => heading.current?.focus());
                setError(undefined);
              }}
            >
              {a(create ? "login" : "register")}
            </button>
          )}
        </form>
      )}
      {!local && !oidc && <p role="alert">{a("unavailable")}</p>}
    </>
  );
}

export function AccountButton({
  openRef,
  lang,
  access,
  syncing,acknowledged,
  failed, unsaved, retry,
  importData,
}: {
  lang: Language;
  access: Access;
  syncing: boolean; acknowledged?:number;
  failed: boolean; unsaved: boolean; retry: () => void;
  openRef: React.Ref<() => void>;
  importData?: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [devices, list] = useState<Device[]>([]);
  const [sessionState, setSessionState] = useState<
    "loading" | "ready" | "failed"
  >("loading");
  const sessionsHeading = useRef<HTMLHeadingElement>(null);
  const accountHeading = useRef<HTMLHeadingElement>(null);
  const [busy, setBusy] = useState(false);
  const [message, show] = useState<AuthLabel>();
  const [error, setError] = useState<AuthLabel>();
  // The part of the sheet whose control ran last also shows its outcome.
  const [place, setPlace] = useState<"account" | "sessions" | "link" | "password">("account");
  const rejected = error === "wrongPassword" ? place : undefined;
  const outcome = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    outcome.current?.scrollIntoView({ block: "nearest" });
  }, [error, message, place]);
  const a = authText(lang),
    t = translate(lang);
  const { api, session, end } = access;
  const user = session.user;
  function showPanel() {
    list([]);
    dialog.current?.showModal();
    void run(refresh);
  }
  useImperativeHandle(openRef, () => showPanel);
  if (!user) return null;
  async function run(action: () => Promise<void>, from: typeof place = "account") {
    if (busy) return;
    setBusy(true);
    setPlace(from);
    show(undefined);
    setError(undefined);
    try {
      await action();
    } catch (error) {
      const failure = authFailure(error, true);
      setError(failure);
      return failure;
    } finally {
      setBusy(false);
    }
  }
  function correct(form: HTMLFormElement, name: string, failure?: AuthLabel) {
    const field = form.querySelector<HTMLInputElement>(`[name=${name}]`);
    if (failure !== "wrongPassword" || !field) return;
    field.value = "";
    field.focus();
  }
  function result(from: typeof place) {
    if (from !== place) return;
    if (error) return <p ref={outcome} id="account-error" className="alert" role="alert">{a(error)}</p>;
    if (message) return <p ref={outcome} className="notice" role="status">{a(message)}</p>;
  }
  async function refresh() {
    setSessionState("loading");
    try {
      const result = await api<{ sessions: Device[] }>("auth/sessions");
      list(result.sessions);
      setSessionState("ready");
    } catch {
      setSessionState("failed");
    }
  }
  return (
    <>
      <button
        className="account-open"
        aria-haspopup="dialog"
        title={user.name}
        aria-label={a("account")}
        onClick={showPanel}
      >
        <CircleUserRound size={18} />
      </button>
      <dialog
        className="account-sheet"
        aria-label={a("account")}
        ref={dialog}
        onClose={() => {
          dialog.current
            ?.querySelectorAll("form")
            .forEach((form) => form.reset());
          dialog.current?.querySelectorAll("details").forEach((details) => { details.open = false; });
        }}
      >
        <div className="line">
          <h2 ref={accountHeading} tabIndex={-1}>
            {a("account")}
          </h2>
          <button
            aria-label={t("close")}
            onClick={() => dialog.current?.close()}
          >
            <X />
          </button>
        </div>
        <div className="user">
          <strong>{user.name}</strong>
          {user.username && <small>@{user.username}</small>}
          {user.linked && <small>{a("connected")}</small>}
        </div>
        <small>{a("syncNote")}</small>
        <small>{({en:"Up to 500 recent reading records sync. Older stories may appear unread.",it:"Si sincronizzano fino a 500 letture recenti. Le notizie precedenti possono apparire non lette.",es:"Se sincronizan hasta 500 lecturas. Las anteriores pueden aparecer sin leer.",fr:"Jusqu’à 500 lectures sont synchronisées. Les précédentes peuvent apparaître non lues.",de:"Bis zu 500 Leseeinträge werden synchronisiert. Ältere Artikel können ungelesen erscheinen."})[lang]}</small>
        {acknowledged && <small>{({en:"Last confirmed",it:"Ultima conferma",es:"Última confirmación",fr:"Dernière confirmation",de:"Zuletzt bestätigt"})[lang]} · {dateTime(acknowledged, lang)}</small>}
        {failed && (
          <p className="sync-warning" role="alert">
            {a("syncError")} <button disabled={syncing} onClick={retry}>{t("retry")}</button>
          </p>
        )}
        {syncing && <small role="status">{a("syncing")}</small>}
        {result("account")}
        <button
          className="exit"
          disabled={busy || syncing}
          onClick={() => {
            if (unsaved && !window.confirm(a("unsaved"))) return;
            void run(async () => {
              await api("auth/logout", {});
              end();
            });
          }}
        >
          <LogOut size={15} />
          {a("exit")}
        </button>
        <h3 ref={sessionsHeading} tabIndex={-1}>
          {a("sessions")}
        </h3>
        <small aria-live="polite">
          {sessionState === "loading" && a("sessionLoading")}
          {sessionState === "ready" && a("sessions") + " · " + devices.length}
        </small>
        {sessionState === "failed" && <p role="alert">{a("sessionFailure")}</p>}
        {result("sessions")}
        <button disabled={busy} onClick={() => void run(refresh)}>
          {t("refresh")}
        </button>
        {devices.map((d, index) => (
          <div key={d.id} className="device">
            <Monitor size={18} />
            <div>
              {d.method === "oidc" ? "Authentik" : a("password")} ·{" "}
              {dateTime(d.created, lang)}
              <small>
                {a("expires")} · {dateTime(d.expires, lang)}
              </small>
            </div>
            {d.id === user.session ? (
              <b>{a("current")}</b>
            ) : (
              <button
                disabled={busy}
                aria-label={[
                  a("revoke"),
                  index + 1,
                  d.method === "oidc" ? "Authentik" : a("password"),
                  dateTime(d.created, lang),
                ].join(" · ")}
                onClick={() =>
                  run(async () => {
                    await api("auth/revoke", { id: d.id });
                    list((old) => old.filter((device) => device.id !== d.id));
                    show("revoked");
                    sessionsHeading.current?.focus();
                    await refresh();
                  }, "sessions")
                }
              >
                {a("revoke")}
              </button>
            )}
          </div>
        ))}
        {session.local && user.hasPassword && (
          <>
            {session.oidc && !user.linked && (
              <details>
                <summary>{a("link")}</summary>
                <form
                  onSubmit={(event) => {
                    event.preventDefault();
                    const form = event.currentTarget;
                    const password = String(new FormData(form).get("password"));
                    void run(async () => {
                      const { url } = await api<{ url: string }>("auth/link", {
                        password,
                      });
                      const address = providerAddress(url);
                      form.reset();
                      location.assign(address);
                    }, "link").then((failure) => correct(form, "password", failure));
                  }}
                >
                  {result("link")}
                  <label>
                    {a("currentPassword")}
                    <input
                      type="password"
                      required
                      name="password"
                      aria-invalid={rejected === "link"}
                      aria-describedby={rejected === "link" ? "account-error" : undefined}
                      autoComplete="current-password"
                    />
                  </label>
                  <button className="primary" disabled={busy || syncing}>
                    {a("link")}
                  </button>
                </form>
              </details>
            )}
            <details>
              <summary>{a("change")}</summary>
              <form
                onSubmit={(event) => {
                  event.preventDefault();
                  const form = event.currentTarget;
                  const data = new FormData(form);
                  const current = String(data.get("current"));
                  const password = String(data.get("password"));
                  setPlace("password");
                  if (!strongEnough(password)) {
                    setError("passwordHelp");
                    form
                      .querySelector<HTMLInputElement>("[name=password]")
                      ?.focus();
                    return;
                  }
                  if (data.get("confirm") !== password) {
                    setError("mismatch");
                    form
                      .querySelector<HTMLInputElement>("[name=confirm]")
                      ?.focus();
                    return;
                  }
                  void run(async () => {
                    await api("auth/password", { current, password });
                    form.reset();
                    list((old) =>
                      old.filter((device) => device.id === user.session),
                    );
                    show("changed");
                    await refresh();
                  }, "password").then((failure) => correct(form, "current", failure));
                }}
              >
                {result("password")}
                <label>
                  {a("currentPassword")}
                  <input
                    type="password"
                    required
                    name="current"
                    aria-invalid={rejected === "password"}
                    aria-describedby={rejected === "password" ? "account-error" : undefined}
                    autoComplete="current-password"
                  />
                </label>
                <label>
                  {a("newPassword")}
                  <input
                    type="password"
                    required
                    name="password"
                    aria-describedby="rotation-help"
                    aria-invalid={error === "passwordHelp"}
                    onChange={() => {
                      if (error === "passwordHelp" || error === "mismatch")
                        setError(undefined);
                    }}
                    autoComplete="new-password"
                  />
                </label>
                <small id="rotation-help">{a("passwordHelp")}</small>
                <label>
                  {a("confirm")}
                  <input
                    type="password"
                    required
                    name="confirm"
                    aria-invalid={error === "mismatch"}
                    aria-describedby={
                      error === "mismatch" ? "account-error" : undefined
                    }
                    onChange={() => {
                      if (error === "mismatch") setError(undefined);
                    }}
                    autoComplete="new-password"
                  />
                </label>
                <button className="primary" disabled={busy}>
                  {a("change")}
                </button>
              </form>
            </details>
          </>
        )}
        {user.owner && importData && (
          <details>
            <summary>{a("import")}</summary>
            <small>{a("importNote")}</small>
            <button
              className="primary"
              disabled={busy || syncing}
              onClick={() => {
                importData();
                show("imported");
                accountHeading.current?.focus();
              }}
            >
              {a("import")}
            </button>
          </details>
        )}
      </dialog>
    </>
  );
}
