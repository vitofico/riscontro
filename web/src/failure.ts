import type { Label } from "./i18n";

const labels: Partial<Record<string, Label>> = {
  token: "token",
  exhausted: "exhausted",
  stale: "stale",
  busy: "busy",
  rate_limited: "rateLimited",
  model_rate_limited: "rateLimited",
  unavailable: "serviceDown",
  database: "serviceDown",
};

/** The network failed, or the server cannot answer for now. */
export function temporary(error: unknown) {
  // fetch rejects with a TypeError. A proxy error page is not JSON.
  return error instanceof TypeError || error instanceof SyntaxError ||
    (error instanceof Error && labels[error.message] === "serviceDown");
}

/** Name what went wrong with a request, in words that say what to do next. */
export function failureLabel(error: unknown, managed = false, online = navigator.onLine): Label {
  const label = error instanceof Error && Object.hasOwn(labels, error.message) && labels[error.message];
  if (label) return label === "token" && managed ? "managedError" : label;
  if (error instanceof TypeError || online === false) return "noConnection";
  return error instanceof SyntaxError ? "serviceDown" : "error";
}
