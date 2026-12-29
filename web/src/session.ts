export type User = {
  id: string;
  name: string;
  session: string;
  username: string | null;
  hasPassword: boolean;
  linked: boolean;
  owner: boolean;
};
export type Session = {
  enabled: boolean;
  local: boolean;
  oidc: boolean;
  signup: boolean;
  user: User | null;
};
export type Device = {
  id: string;
  created: string;
  expires: string;
  method: "local" | "oidc";
};
export type Requester = <T>(path: string, body?: object) => Promise<T>;
export const usernamePattern = "[a-zA-Z0-9][a-zA-Z0-9._\\-]{2,63}";
export function strongEnough(password: string) {
  return (
    Array.from(password).length >= 12 &&
    new TextEncoder().encode(password).length <= 1024
  );
}
export function providerAddress(value: string) {
  const url = new URL(value);
  if (
    url.username ||
    url.password ||
    !(
      url.protocol === "https:" ||
      (url.protocol === "http:" &&
        ["127.0.0.1", "localhost", "[::1]"].includes(url.hostname))
    )
  )
    throw new Error("invalid");
  return url.href;
}

// AI work can take minutes. Everything else answers soon or not at all.
function patience(path: string, body?: object) {
  if (body && !path.startsWith("auth/") && !path.startsWith("me/")) return;
  return path.startsWith("edition") ? 30_000 : 20_000;
}

// Capture the original session for the entire component tree, even when another
// tab replaces the HttpOnly cookie while a request is outstanding.
export function client(
  user: User | null,
  signal?: AbortSignal,
  expired?: () => void,
): Requester {
  // The last edition of this session. The server compares its tag with the
  // reader, the language and the full content before it answers 304.
  let kept: { path: string; tag: string; edition: unknown } | undefined;
  return async <T>(path: string, body?: object): Promise<T> => {
    const auth = path.startsWith("auth/");
    const headers: Record<string, string> = {};
    if (user) headers["X-Riscontro-Session"] = user.session;
    if (body) headers["Content-Type"] = "application/json";
    const edition = !body && path.startsWith("edition?");
    const known = edition && kept?.path === path ? kept : undefined;
    if (known) headers["If-None-Match"] = known.tag;
    const content = body && JSON.stringify(body);
    const request = new AbortController();
    const stop = () => request.abort(signal?.reason);
    if (signal?.aborted) stop();
    signal?.addEventListener("abort", stop);
    const limit = patience(path, body);
    // Like a failed fetch, so that callers report the connection and retry.
    const timer = limit && setTimeout(() => request.abort(new TypeError("timeout")), limit);
    let response: Response, text: string;
    try {
      response = await fetch((auth ? "/" : "/api/v1/") + path, {
        headers,
        signal: request.signal,
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
        method: body ? (path.startsWith("me/") ? "PUT" : "POST") : "GET",
        body: content,
        // A save outlives a tab closed right after the edit. Browsers refuse
        // to do that for more than 64 KB.
        keepalive: path === "me/profile" && !!content && new TextEncoder().encode(content).length < 60_000,
      });
      text = await response.text();
    } catch (error) {
      throw request.signal.aborted ? request.signal.reason : error;
    } finally {
      clearTimeout(timer);
      signal?.removeEventListener("abort", stop);
    }
    signal?.throwIfAborted();
    if (known && response.status === 304) return known.edition as T;
    const result = text ? JSON.parse(text) : null;
    if (!response.ok) {
      if (
        user &&
        ((response.status === 409 && result?.error === "identity_changed") ||
          (response.status === 401 && result?.error === "session"))
      )
        expired?.();
      throw new Error(result?.error ?? "error");
    }
    if (edition) {
      const tag = response.headers.get("ETag");
      kept = tag ? { path, tag, edition: result } : undefined;
    }
    return result as T;
  };
}
