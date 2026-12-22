export type Language = "it" | "en" | "es";
export type Budget = {
  limit: number;
  automatic: number;
  spent: number;
  prepared: number;
  reset: string;
};
export type Claim = {
  kind:
    | "agreement"
    | "emphasis"
    | "disputed"
    | "uncertain"
    | "correction"
    | "answer"
    | "overview";
  text: string;
  sources: string[];
};
export type Article = {
  id: string;
  outlet: string;
  url: string;
  social: boolean;
  origin: string;
  lang: string;
  title: string;
  text: string;
  date: string;
};
export type Story = {
  id: string;
  version: number;
  date: string;
  country: "IT" | "ES" | "EU" | "WORLD";
  topic: string;
  title: string;
  summary: string;
  sources: Article[];
  timeline: string[];
  claims: Claim[];
};
export type Edition = {
  defaultCountries?: string[];
  schedule: { lang: Language; hour: number } | null;
  social: Article[];
  live: boolean;
  managed: boolean;
  events: Story[];
  budget: Budget;
  route: string | null;
};

export async function api<T>(path: string, body?: object): Promise<T> {
  const response = await fetch(
    "/api/v1/" + path,
    body
      ? {
          method:
            path === "me/budget" || path === "me/schedule" ? "PUT" : "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(body),
        }
      : undefined,
  );
  const result = await response.json();
  if (!response.ok) throw new Error(result.error);
  return result;
}
export function filterStories(events: Story[], country: string) {
  return events.filter(
    (event) => country === "all" || event.country === country,
  );
}
export function timeline(events: Story[], story: Story) {
  return events
    .filter(
      (event) => story.timeline.includes(event.id) || story.id === event.id,
    )
    .sort((a, b) => a.date.localeCompare(b.date));
}
export function date(text: string, lang: Language) {
  return new Date(text).toLocaleDateString(lang, {
    day: "numeric",
    month: "short",
    year: "numeric",
    timeZone: "UTC",
  });
}
export function originCount(story: Story) {
  return new Set(story.sources.map((source) => source.origin)).size;
}

export function originLink(raw: string) {
  try {
    const url = new URL(raw);
    return ["https:", "http:"].includes(url.protocol) &&
      !url.username &&
      !url.password
      ? url.href
      : null;
  } catch {
    return null;
  }
}
