import type { Language } from "./data";

const labels = {
  refine: ["Refine edition", "Affina edizione", "Filtrar edición", "Affiner l’édition", "Ausgabe filtern"],
  results: ["Stories", "Notizie", "Noticias", "Articles", "Artikel"],
  active: ["Active filters", "Filtri attivi", "Filtros activos", "Filtres actifs", "Aktive Filter"],
  unread: ["Unread", "Da leggere", "Sin leer", "Non lus", "Ungelesen"],
  read: ["Read", "Letto", "Leída", "Lu", "Gelesen"],
  updated: ["Updated since reading", "Aggiornato dopo la lettura", "Actualizada tras la lectura", "Mis à jour depuis la lecture", "Nach dem Lesen aktualisiert"],
  saved: ["Saved", "Salvato", "Guardada", "Enregistré", "Gespeichert"],
  followed: ["Followed", "Seguito", "Seguida", "Suivi", "Gefolgt"],
  topic: ["Topic", "Argomento", "Tema", "Sujet", "Thema"],
  language: ["Original language", "Lingua originale", "Idioma original", "Langue originale", "Originalsprache"],
  all: ["All", "Tutti", "Todo", "Tout", "Alle"],
  sort: ["Sort by", "Ordina per", "Ordenar por", "Trier par", "Sortieren nach"],
  default: ["Edition order", "Ordine dell’edizione", "Orden de la edición", "Ordre de l’édition", "Wie in der Ausgabe"],
  newest: ["Newest first", "Più recenti", "Más recientes", "Plus récents", "Neueste zuerst"],
  shortest: ["Shortest read", "Letture più brevi", "Lectura más breve", "Lecture la plus courte", "Kürzeste Lesezeit"],
  reset: ["Reset filters", "Azzera filtri", "Restablecer filtros", "Réinitialiser les filtres", "Filter zurücksetzen"],
  empty: ["No stories match these filters.", "Nessuna notizia corrisponde a questi filtri.", "Ninguna noticia coincide con estos filtros.", "Aucun article ne correspond à ces filtres.", "Keine Artikel entsprechen diesen Filtern."],
  clear: ["Clear search", "Cancella ricerca", "Borrar búsqueda", "Effacer la recherche", "Suche löschen"],
};

export function editionCopy(lang: Language) {
  const index = { en: 0, it: 1, es: 2, fr: 3, de: 4 }[lang];
  return (key: keyof typeof labels) => labels[key][index];
}
