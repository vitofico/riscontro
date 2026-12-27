import type { Article, Story } from "./data";
import { normalize } from "./signals";

export const defaultFilters = {
  query: "",
  account: "",
  language: "",
  related: "",
  order: "",
};

function published(post: Article) {
  const instant = Date.parse(post.published_at ?? "");
  return Number.isFinite(instant) ? instant : Date.parse(post.date);
}

export function filterLeads(
  posts: Article[],
  events: Story[],
  filters: typeof defaultFilters,
) {
  const byId = new Map(events.map((story) => [story.id, story]));
  const aliases = new Map<string, Story | null>();
  for (const story of events) {
    for (const id of new Set(story.aliases ?? []))
      aliases.set(id, aliases.has(id) ? null : story);
  }
  const terms = normalize(filters.query).split(" ");
  const results = posts.flatMap((post) => {
    if (filters.account && post.outlet !== filters.account) return [];
    if (filters.language && post.lang !== filters.language) return [];
    const text = normalize(post.outlet + " " + post.title);
    if (!terms.every((term) => text.includes(term))) return [];
    const links = [...new Set((post.related ?? []).flatMap(id => byId.get(id) ?? aliases.get(id) ?? []))];
    if (filters.related === "linked" && !links.length) return [];
    if (filters.related === "unlinked" && links.length) return [];
    return [{ post, links }];
  });
  if (filters.order) {
    const direction = filters.order === "oldest" ? 1 : -1;
    results.sort((a, b) => {
      const first = published(a.post);
      const second = published(b.post);
      if (!Number.isFinite(first) || !Number.isFinite(second))
        return Number(Number.isFinite(second)) - Number(Number.isFinite(first));
      return direction * (first - second);
    });
  }
  return results;
}

export const filterLabels = {
  it: {
    account: "Tutti gli account", language: "Tutte le lingue dei feed",
    related: "Tutti i post", linked: "Con notizie collegate", unlinked: "Senza notizie collegate",
    order: "Ordine del feed", newest: "Prima i più recenti", oldest: "Prima i meno recenti",
    reset: "Azzera filtri",
  },
  es: {
    account: "Todas las cuentas", language: "Todos los idiomas del canal",
    related: "Todas las publicaciones", linked: "Con noticias relacionadas", unlinked: "Sin noticias relacionadas",
    order: "Orden del canal", newest: "Más recientes primero", oldest: "Más antiguas primero",
    reset: "Borrar filtros",
  },
  en: {
    account: "All accounts", language: "All feed languages",
    related: "All posts", linked: "With related stories", unlinked: "Without related stories",
    order: "Feed order", newest: "Newest first", oldest: "Oldest first",
    reset: "Reset filters",
  },
  fr: {
    account: "Tous les comptes", language: "Toutes les langues des flux",
    related: "Toutes les publications", linked: "Avec articles associés", unlinked: "Sans articles associés",
    order: "Ordre du flux", newest: "Plus récentes d’abord", oldest: "Plus anciennes d’abord",
    reset: "Effacer les filtres",
  },
  de: {
    account: "Alle Konten", language: "Alle Feed-Sprachen",
    related: "Alle Beiträge", linked: "Mit passenden Artikeln", unlinked: "Ohne passende Artikel",
    order: "Feed-Reihenfolge", newest: "Neueste zuerst", oldest: "Älteste zuerst",
    reset: "Filter zurücksetzen",
  },
};
