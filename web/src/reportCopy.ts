import type { Language } from "./data";

const labels = {
  filters: ["Filter reports", "Filtra articoli", "Filtrar artículos", "Filtrer les articles", "Berichte filtern"],
  query: ["Publisher or headline", "Testata o titolo", "Medio o titular", "Média ou titre", "Medium oder Schlagzeile"],
  all: ["All languages", "Tutte le lingue", "Todos los idiomas", "Toutes les langues", "Alle Sprachen"],
  only: ["With excerpts only", "Solo con estratto", "Solo con extracto", "Avec extrait uniquement", "Nur mit Auszug"],
  newest: ["Newest first", "Più recenti prima", "Más recientes primero", "Plus récents en premier", "Neueste zuerst"],
  reset: ["Reset filters", "Azzera filtri", "Restablecer filtros", "Réinitialiser les filtres", "Filter zurücksetzen"],
  empty: ["No matching reports", "Nessun articolo corrispondente", "Ningún artículo coincide", "Aucun article correspondant", "Keine passenden Berichte"],
  excluded: ["Excluded from AI", "Escluso dall’IA", "Excluido de la IA", "Exclu de l’IA", "Von der KI ausgeschlossen"],
  pinned: ["Cited separately", "Citato separatamente", "Citado por separado", "Cité séparément", "Separat zitiert"],
};

export function reportCopy(lang: Language) {
  const index = ["en", "it", "es", "fr", "de"].indexOf(lang);
  return (key: keyof typeof labels) => labels[key][index];
}
