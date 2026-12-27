import { storyDay, type Story } from "./data";

const countries: Record<Story["country"], string[]> = {
  ES: ["España", "Spain", "Spagna", "Espagne", "Spanien"],
  IT: ["Italia", "Italy", "Italie", "Italien"],
  EU: [
    "UE",
    "European Union",
    "Unione Europea",
    "Unión Europea",
    "Union européenne",
    "Europäische Union",
  ],
  WORLD: ["Mondo", "Mundo", "World", "Monde", "Welt"],
};
export const normalize = (text: string) =>
  text
    .normalize("NFKD")
    .replace(/[‘’ʼ]/g, "'")
    .replace(/[“”«»]/g, '"')
    .replace(/\s+/gu, " ")
    .replace(/\p{M}/gu, "")
    .toLowerCase();
// Keep search expansion narrow. Distinct card IDs are matched only once,
// even when several language variants contain the same term.
const equivalents = new Map(
  [
    ["gobernabilidad", "governance", "governabilita"],
    ["manovra", "bilancio", "budget", "presupuesto", "haushalt"],
    [
      "congreso",
      "congress",
      "parlamento",
      "parliament",
      "parlement",
      "parlament",
    ],
    [
      "healthcare",
      "health",
      "sanita",
      "salute",
      "salud",
      "sanidad",
      "sante",
      "gesundheit",
    ],
    ["tregua", "ceasefire", "truce", "treve", "waffenruhe"],
    ["migration", "migracion", "migrazione", "migraciones", "migrazioni"],
    ["education", "educacion", "istruzione", "bildung"],
    [
      "affitti",
      "affitto",
      "alquiler",
      "alquileres",
      "rent",
      "rents",
      "loyer",
      "loyers",
      "miete",
      "mieten",
    ],
    ["energia", "energy", "energie"],
    ["ambiente", "environment", "environnement", "umwelt"],
    ["trade", "commercio", "comercio", "commerce", "handel"],
    ["justice", "justicia", "giustizia", "justiz"],
    ["tecnologia", "technology", "technologie"],
    ["cybersecurity", "cybersicurezza", "ciberseguridad"],
    ["politics", "politica", "politique", "politik"],
    ["markets", "mercati", "mercados", "marches", "markte"],
    ["economy", "economia", "economie", "wirtschaft"],
  ].flatMap((row) => row.map((word) => [word, row] as const)),
);
// Editions replace story objects on refresh. Never retain a previous
// reader's catalogue, and invalidate local-day fields after a zone change.
const searchIndexes = new WeakMap<
  Story,
  {
    day: string;
    corpus: string;
    origins: string[];
    hosts: string[];
    tokens: Set<string>;
  }
>();
function searchIndex(e: Story) {
  const day = storyDay(e);
  const cached = searchIndexes.get(e);
  if (cached?.day === day) return cached;
  const reports = e.sources.filter((s) => !s.social);
  const origins = reports.map((s) => normalize(s.origin));
  const hosts = reports.flatMap((s) => {
    try {
      return [new URL(s.url).hostname.toLowerCase()];
    } catch {
      return [];
    }
  });
  const corpus = normalize(
    [
      e.topic,
      e.country,
      ...countries[e.country],
      day,
      e.genre ?? "",
      ...(e.places ?? []),
      ...(e.regions ?? []),
      ...(e.tags ?? []),
      ...(e.tag_keys ?? []),
      e.title,
      e.summary,
      ...reports.flatMap((s) => [s.outlet, s.title, s.text]),
    ].join("\u0000"),
  );
  const tokens = new Set(corpus.split(/[^\p{L}\p{N}]+/u));
  const index = { day, corpus, tokens, origins, hosts };
  searchIndexes.set(e, index);
  return index;
}

type Index = ReturnType<typeof searchIndex>;
type Predicate = (index: Index) => boolean;

function term(value: string): Predicate {
  if (value.startsWith('"') && value.endsWith('"')) {
    const phrase = value.slice(1, -1).trim();
    return (index) => index.corpus.includes(phrase);
  }
  if (value.startsWith("origin:"))
    return (index) => index.origins.includes(value.slice(7));
  if (value.startsWith("host:")) {
    let host: string;
    try {
      host = new URL("https://" + value.slice(5)).hostname.replace(/\.$/, "");
    } catch {
      return () => false;
    }
    return (index) =>
      !!host && index.hosts.some((h) => h === host || h.endsWith("." + host));
  }
  const words = /^\d{4}-\d{2}-\d{2}$/.test(value)
    ? [value]
    : value.split(/\p{Pd}+/u).filter(Boolean);
  return ({ tokens, corpus }) =>
    words.every(
      (word) =>
        tokens.has(word) ||
        (word.length > 2 && !/^\d+$/.test(word) && corpus.includes(word)) ||
        !!equivalents.get(word)?.some((w) => tokens.has(w)),
    );
}

// Uppercase operators keep ordinary Italian and Spanish conjunctions searchable.
export function compileQuery(query: string) {
  const groups: Predicate[][] = [[]];
  for (const raw of query
    .replace(/−/g, "-")
    .replace(/[“”«»]/g, '"')
    .replace(/"[^"]*"|\bmedio\s+ambiente\b/giu, (part) =>
      part.startsWith('"') ? part : "ambiente",
    )
    .match(/-?"[^"]+"|\S+/gu) ?? []) {
    if (["OR", "O", "OU", "ODER"].includes(raw)) {
      if (groups.at(-1)!.length) groups.push([]);
      continue;
    }
    const negative = raw.startsWith("-") && raw.length > 1;
    const token = negative ? raw.slice(1) : raw;
    const test = term(/^host:/i.test(token) ? token.toLowerCase() : normalize(token));
    groups.at(-1)!.push(negative ? (index) => !test(index) : test);
  }
  if (!groups[0].length) return null;
  return (story: Story) => {
    const index = searchIndex(story);
    return groups.some(
      (group) => group.length && group.every((test) => test(index)),
    );
  };
}
