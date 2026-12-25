import {originCount,type Story} from "./data";
export const signalCopy = {
  "it": {
    "level": "Riscontri",
    "conflict": "Versioni discordanti",
    "correction": "Rettifica segnalata",
    "uncertain": "Punti ancora incerti",
    "agreement": "Accordo su alcuni fatti",
    "multiple": "Più origini",
    "single": "Una sola origine",
    "direct": "Solo fonte diretta",
    "unclear": "Origine da verificare",
    "help": "L’indicatore descrive le fonti disponibili. Più testate possono riprendere la stessa agenzia. Post e comunicati non contano come conferme indipendenti. Anche quando le fonti concordano, verifica i dettagli.",
    "leads": "Segnalazioni Bluesky",
    "search": "Cerca tra i post e gli account",
    "notice": "Post pubblici selezionati, da verificare. I collegamenti sono suggeriti per somiglianza tra i titoli.",
    "related": "Notizie da approfondire",
    "none": "Nessuna notizia collegata trovata",
    "find": "Cerca altre notizie",
    "empty": "Nessun post trovato",
    "reports": "Testate e documenti",
    "post": "Post originale"
  },
  "en": {
    "level": "Evidence",
    "conflict": "Conflicting accounts",
    "correction": "Correction reported",
    "uncertain": "Open questions",
    "agreement": "Agreement on some facts",
    "multiple": "Multiple origins",
    "single": "Single origin",
    "direct": "First-party only",
    "unclear": "Origin unclear",
    "help": "This describes the available evidence. Outlets may share one wire report. Posts and official statements do not count as independent confirmation. Check details even when sources agree.",
    "leads": "Bluesky leads",
    "search": "Search posts and accounts",
    "notice": "Selected public posts need verification. Links are suggested by headline similarity.",
    "related": "Stories to explore",
    "none": "No linked story found",
    "find": "Find other stories",
    "empty": "No posts found",
    "reports": "Reports and documents",
    "post": "Original post"
  },
  "es": {
    "level": "Contraste",
    "conflict": "Versiones contradictorias",
    "correction": "Rectificación",
    "uncertain": "Cuestiones abiertas",
    "agreement": "Coincidencia parcial",
    "multiple": "Varios orígenes",
    "single": "Un solo origen",
    "direct": "Solo fuente directa",
    "unclear": "Origen incierto",
    "help": "Este indicador describe las fuentes. Varios medios pueden usar la misma agencia. Las publicaciones sociales y los comunicados no cuentan como confirmaciones independientes. Verifica los detalles aunque coincidan.",
    "leads": "Pistas de Bluesky",
    "search": "Buscar publicaciones y cuentas",
    "notice": "Publicaciones públicas seleccionadas, pendientes de verificar. Enlaces sugeridos por similitud de titulares.",
    "related": "Noticias para profundizar",
    "none": "Sin noticias relacionadas",
    "find": "Buscar otras noticias",
    "empty": "Sin publicaciones",
    "reports": "Medios y documentos",
    "post": "Publicación original"
  },
  "fr": {
    "level": "Recoupement",
    "conflict": "Versions divergentes",
    "correction": "Rectificatif",
    "uncertain": "Questions ouvertes",
    "agreement": "Accord sur certains faits",
    "multiple": "Plusieurs origines",
    "single": "Une seule origine",
    "direct": "Source directe seule",
    "unclear": "Origine incertaine",
    "help": "Cet indicateur décrit les sources. Plusieurs médias peuvent reprendre une dépêche. Les publications sociales et communiqués ne comptent pas comme confirmations indépendantes. Vérifiez les détails même en cas d’accord.",
    "leads": "Pistes Bluesky",
    "search": "Rechercher des publications et des comptes",
    "notice": "Publications publiques sélectionnées à vérifier. Liens suggérés par similarité des titres.",
    "related": "À approfondir",
    "none": "Aucun article associé",
    "find": "Chercher d’autres articles",
    "empty": "Aucune publication",
    "reports": "Articles et documents",
    "post": "Publication originale"
  },
  "de": {
    "level": "Beleglage",
    "conflict": "Widersprüchliche Berichte",
    "correction": "Korrektur gemeldet",
    "uncertain": "Offene Fragen",
    "agreement": "Teilweise Übereinstimmung",
    "multiple": "Mehrere Ursprünge",
    "single": "Ein Ursprung",
    "direct": "Nur Eigenangaben",
    "unclear": "Ursprung unklar",
    "help": "Die Anzeige beschreibt die Quellen. Mehrere Medien können dieselbe Meldung übernehmen. Beiträge und offizielle Mitteilungen zählen nicht als unabhängige Bestätigung. Auch bei Übereinstimmung Details prüfen.",
    "leads": "Bluesky-Hinweise",
    "search": "Beiträge und Konten suchen",
    "notice": "Ausgewählte öffentliche Beiträge müssen geprüft werden. Ähnliche Titel liefern mögliche Verknüpfungen.",
    "related": "Weiterführende Berichte",
    "none": "Kein passender Bericht",
    "find": "Weitere Berichte suchen",
    "empty": "Keine Beiträge",
    "reports": "Berichte und Dokumente",
    "post": "Originalbeitrag"
  }
};

export function signal(story: Story) {
  if (story.claims.some(c => c.kind === "disputed")) return "conflict";
  if (story.claims.some(c => c.kind === "correction")) return "correction";
  if (story.claims.some(c => c.kind === "uncertain")) return "uncertain";
  if (story.claims.some(c => c.kind === "agreement" &&
    originCount({sources: story.sources.filter(s => c.sources.includes(s.id))}) >= 2)) return "agreement";
  const count = originCount(story);
  if (count >= 2) return "multiple";
  if (count === 1) return "single";
  if (story.sources.length && story.sources.every(s => s.primary && !s.social)) return "direct";
  return "unclear";
}

export const normalize = (text:string) => text.normalize("NFD").toLowerCase()
  .replace(/\p{M}/gu,"").replace(/[^\p{L}\p{N}]+/gu," ").trim();
