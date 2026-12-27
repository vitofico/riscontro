import type { Language } from "./data";

const labels = {
  storyTools: ["More story actions", "Altre azioni", "Más acciones", "Autres actions", "Weitere Aktionen"],
  tools: ["Edition tools", "Strumenti", "Herramientas", "Outils", "Werkzeuge"],
  related: ["Related stories", "Notizie collegate", "Noticias relacionadas", "Articles associés", "Ähnliche Beiträge"],
  multilingual:["Multiple languages","Più lingue","Varios idiomas","Plusieurs langues","Mehrsprachig"],
  primary:["Primary record","Fonte primaria","Fuente primaria","Source primaire","Primärquelle"],
  otherTopics:["Include other topics","Includi altri temi","Incluir otros temas","Inclure d’autres thèmes","Weitere Themen einbeziehen"],
  short: ["Up to 1 min", "Fino a 1 min", "Hasta 1 min", "1 min max.", "Bis 1 Min."],
  corrections: ["With corrections", "Con rettifiche", "Con rectificaciones", "Avec rectifications", "Mit Korrekturen"],
  show: ["Show results", "Mostra risultati", "Mostrar resultados", "Afficher les résultats", "Ergebnisse anzeigen"],
  more: ["Show more stories", "Altre notizie", "Ver más noticias", "Voir plus d’articles", "Weitere Artikel"],
  top: ["Back to top", "Torna in alto", "Volver arriba", "Retour en haut", "Nach oben"],
  clearAll: ["Clear search and filters", "Azzera ricerca e filtri", "Borrar búsqueda y filtros", "Effacer la recherche et les filtres", "Suche und Filter zurücksetzen"],
  noSaves: ["Save a story to read or export it here.", "Salva una notizia per leggerla o esportarla qui.", "Guarda una noticia para leerla o exportarla aquí.", "Enregistrez un article pour le lire ou l’exporter ici.", "Speichere Beiträge, um sie hier zu lesen oder zu exportieren."],
  resume: ["Continue reading","Riprendi la lettura","Seguir leyendo","Reprendre la lecture","Weiterlesen"],
  noHistory: ["Stories you start reading appear here.", "Qui trovi le letture iniziate.", "Aquí aparecen las lecturas iniciadas.", "Vos lectures commencées apparaissent ici.", "Hier erscheinen angefangene Artikel."],
  checked: ["Last refreshed", "Ultimo aggiornamento", "Última actualización", "Dernière actualisation", "Zuletzt aktualisiert"],
  help: ["Search tips", "Come cercare", "Consejos de búsqueda", "Aide à la recherche", "Suchhilfe"],
  keyboard: ["Alt + / to search · Enter to jump to results", "Alt + / per cercare · Invio per i risultati", "Alt + / para buscar · Intro para ir a los resultados", "Alt + / pour chercher · Entrée pour les résultats", "Alt + / zum Suchen · Eingabe für Ergebnisse"],
  paused: ["Catch-up and discovery need reading history.", "Recupero e scoperta richiedono la cronologia.", "Para ponerte al día y descubrir medios se necesita el historial.", "Le rattrapage et la découverte nécessitent l’historique.", "Rückblick und Entdecken benötigen den Leseverlauf."],
  refine: ["Refine edition", "Affina edizione", "Filtrar edición", "Affiner l’édition", "Ausgabe filtern"],
  results: ["Stories", "Notizie", "Noticias", "Articles", "Artikel"],
  active: ["Active filters", "Filtri attivi", "Filtros activos", "Filtres actifs", "Aktive Filter"],
  unread: ["Unread", "Da leggere", "Sin leer", "Non lus", "Ungelesen"],
  read: ["Read", "Letto", "Leída", "Lu", "Gelesen"],
  updated: ["Updated since reading", "Aggiornato dopo la lettura", "Actualizada tras la lectura", "Mis à jour depuis la lecture", "Nach dem Lesen aktualisiert"],
  saved: ["Saved", "Salvato", "Guardada", "Enregistré", "Gespeichert"],
  followed: ["Followed", "Seguito", "Seguida", "Suivi", "Gefolgt"],
  marketSector: ["Market coverage", "Sezione mercati", "Sección de mercados", "Rubrique marchés", "Marktbereich"],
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
