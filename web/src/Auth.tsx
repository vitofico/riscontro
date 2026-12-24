import { useEffect, useRef, useState, type ReactNode } from "react";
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
import type { Language } from "./data";
import {
  client,
  providerAddress,
  strongEnough,
  usernamePattern,
  type Device,
  type Requester,
  type Session,
} from "./session";
import { fetchProfile, local, isLanguage, type AccountSync } from "./sync";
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
  const saved = local(publicLanguage);
  const [lang, change] = useState<Language>(isLanguage(saved) ? saved : "it");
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
    async function load() {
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
        setActive({ session, account, api });
      } catch {
        if (!ctrl.signal.aborted) fail(true);
      }
    }
    async function check() {
      if (!loaded?.enabled || document.hidden) return;
      try {
        const now = await query<Session>("auth/session");
        if (
          now.enabled !== loaded.enabled ||
          now.user?.session !== loaded.user?.session ||
          now.user?.id !== loaded.user?.id
        )
          expire();
      } catch {
        if (!ctrl.signal.aborted && loaded.user) expire();
      }
    }
    function restore(e: PageTransitionEvent) {
      if (e.persisted) expire();
    }
    function changed(e: StorageEvent) {
      if (e.key === exchange) expire();
    }
    window.addEventListener("storage", changed);
    window.addEventListener("pageshow", restore);
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    const timer = setInterval(check, 60000);
    void load();
    return () => {
      ctrl.abort();
      clearInterval(timer);
      window.removeEventListener("storage", changed);
      window.removeEventListener("pageshow", restore);
      window.removeEventListener("focus", check);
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
  const [create, register] = useState(false);
  const [error, setError] = useState<AuthLabel | undefined>(issue);
  const [busy, setBusy] = useState(false);
  const { oidc, local, signup } = active.session;
  return (
    <>
      <h2>{a(create ? "register" : "login")}</h2>
      {error && (
        <p role="alert" className="alert">
          {a(error)}
        </p>
      )}
      {oidc && !create && (
        <>
          <a
            className="oidc"
            href="/auth/login/oidc"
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
            const fields = new FormData(event.currentTarget);
            const username = String(fields.get("username")).trim();
            const password = String(fields.get("password"));
            if (create && !strongEnough(password)) {
              setError("passwordHelp");
              return;
            }
            if (create && fields.get("confirm") !== password) {
              setError("mismatch");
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
              setError(authFailure(e));
              setBusy(false);
            }
          }}
        >
          <label>
            {a("username")}
            <input
              name="username"
              required
              autoCapitalize="none"
              spellCheck={false}
              autoComplete="username"
              pattern={create ? usernamePattern : undefined}
              maxLength={64}
            />
          </label>
          {create && <small>{a("usernameHelp")}</small>}
          <label>
            {a("password")}
            <input
              type="password"
              name="password"
              required
              autoComplete={create ? "new-password" : "current-password"}
            />
          </label>
          {create && (
            <>
              <small>{a("passwordHelp")}</small>
              <label>
                {a("confirm")}
                <input
                  type="password"
                  name="confirm"
                  required
                  autoComplete="new-password"
                />
              </label>
            </>
          )}
          <button type="submit" className="primary" disabled={busy}>
            {a(create ? "register" : "login")}
            <ArrowRight size={16} />
          </button>
          {signup && (
            <button
              type="button"
              className="switch"
              disabled={busy}
              onClick={() => {
                register(!create);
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
  lang,
  access,
  syncing,
  failed,
  importData,
}: {
  lang: Language;
  access: Access;
  syncing: boolean;
  failed: boolean;
  importData?: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [devices, list] = useState<Device[]>([]);
  const [busy, setBusy] = useState(false);
  const [message, show] = useState<AuthLabel>();
  const [error, setError] = useState<AuthLabel>();
  const a = authText(lang),
    t = translate(lang);
  const { api, session, end } = access;
  const user = session.user;
  if (!user) return null;
  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    show(undefined);
    setError(undefined);
    try {
      await action();
    } catch (error) {
      setError(authFailure(error));
    } finally {
      setBusy(false);
    }
  }
  async function refresh() {
    const result = await api<{ sessions: Device[] }>("auth/sessions");
    list(result.sessions);
  }
  return (
    <>
      <button
        className="account-open"
        title={user.name}
        aria-label={a("account")}
        onClick={() => {
          list([]);
          dialog.current?.showModal();
          void run(refresh);
        }}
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
        }}
      >
        <div className="line">
          <h2>{a("account")}</h2>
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
        {failed && <p className="alert">{a("syncError")}</p>}
        {syncing && <small role="status">{a("syncing")}</small>}
        {error && (
          <p className="alert" role="alert">
            {a(error)}
          </p>
        )}
        {message && (
          <p className="notice" role="status">
            {a(message)}
          </p>
        )}
        <button
          className="exit"
          disabled={busy || syncing}
          onClick={() =>
            run(async () => {
              await api("auth/logout", {});
              end();
            })
          }
        >
          <LogOut size={15} />
          {a("exit")}
        </button>
        <h3>{a("sessions")}</h3>
        {devices.map((d) => (
          <div key={d.id} className="device">
            <Monitor size={18} />
            <div>
              {d.method === "oidc" ? "Authentik" : a("password")} ·{" "}
              {new Date(d.created).toLocaleString(lang)}
              <small>
                {a("expires")} · {new Date(d.expires).toLocaleString(lang)}
              </small>
            </div>
            {d.id === user.session ? (
              <b>{a("current")}</b>
            ) : (
              <button
                disabled={busy}
                onClick={() =>
                  run(async () => {
                    await api("auth/revoke", { id: d.id });
                    await refresh();
                  })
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
                    form.reset();
                    void run(async () => {
                      const result = await api<{ url: string }>("auth/link", {
                        password,
                      });
                      location.assign(providerAddress(result.url));
                    });
                  }}
                >
                  <label>
                    {a("currentPassword")}
                    <input
                      type="password"
                      required
                      name="password"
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
                  if (!strongEnough(password)) {
                    setError("passwordHelp");
                    return;
                  }
                  if (data.get("confirm") !== password) {
                    setError("mismatch");
                    return;
                  }
                  form.reset();
                  void run(async () => {
                    await api("auth/password", { current, password });
                    await refresh();
                    show("changed");
                  });
                }}
              >
                <label>
                  {a("currentPassword")}
                  <input
                    type="password"
                    required
                    name="current"
                    autoComplete="current-password"
                  />
                </label>
                <label>
                  {a("newPassword")}
                  <input
                    type="password"
                    required
                    name="password"
                    autoComplete="new-password"
                  />
                </label>
                <small>{a("passwordHelp")}</small>
                <label>
                  {a("confirm")}
                  <input
                    type="password"
                    required
                    name="confirm"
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
