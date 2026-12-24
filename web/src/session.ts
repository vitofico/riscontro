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

// Capture the original session for the entire component tree, even when another
// tab replaces the HttpOnly cookie while a request is outstanding.
export function client(
  user: User | null,
  signal?: AbortSignal,
  expired?: () => void,
): Requester {
  return async <T>(path: string, body?: object): Promise<T> => {
    const auth = path.startsWith("auth/");
    const headers: Record<string, string> = {};
    if (user) headers["X-Riscontro-Session"] = user.session;
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch((auth ? "/" : "/api/v1/") + path, {
      headers,
      signal,
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      method: body ? (path.startsWith("me/") ? "PUT" : "POST") : "GET",
      body: body ? JSON.stringify(body) : undefined,
    });
    const text = await response.text();
    const result = text ? JSON.parse(text) : null;
    signal?.throwIfAborted();
    if (!response.ok) {
      if (
        user &&
        ((response.status === 409 && result?.error === "identity_changed") ||
          (response.status === 401 && result?.error === "session"))
      )
        expired?.();
      throw new Error(result?.error ?? "error");
    }
    return result as T;
  };
}
