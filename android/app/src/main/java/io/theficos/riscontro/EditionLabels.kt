package io.theficos.riscontro

// Standalone document labels follow the web reader. No Android context is needed for rendering.
private val editionLanguages = listOf("it", "en", "es", "fr", "de")
private val editionLabels = mapOf(
    "developments" to listOf("Sviluppi", "Developments", "Novedades", "Évolution", "Entwicklungen"),
    "episodeChanges" to listOf("Dall’ultima lettura", "Since you read", "Desde tu lectura", "Depuis votre lecture", "Seit dem Lesen"),
    "allCoverage" to listOf("Tutta la copertura", "All coverage", "Toda la cobertura", "Toute la couverture", "Alle Berichte"),
    "episodeOutlets" to listOf("Testate", "Outlets", "Medios", "Médias", "Medien"),
    "episodeReports" to listOf("Articoli", "Reports", "Artículos", "Articles", "Artikel"),
    "moreReports" to listOf("Mostra altri articoli", "Show more reports", "Más artículos", "Plus d’articles", "Mehr Artikel"),
    "onlyUpdates" to listOf("Solo le novità", "Only updates", "Solo novedades", "Nouveautés", "Nur Änderungen"),
    "saved" to listOf("Salvati", "Saved", "Guardadas", "Favoris", "Gespeichert"),
    "sources" to listOf("Fonti", "Sources", "Fuentes", "Sources", "Quellen"),
    "compare" to listOf("Confronto", "Comparison", "Comparación", "Comparaison", "Vergleich"),
    "institution" to listOf("Fonte istituzionale", "Institutional source", "Fuente institucional", "Source institutionnelle", "Institutionelle Quelle"),
    "updatedSource" to listOf("Data di aggiornamento", "Update date", "Fecha de actualización", "Date de mise à jour", "Aktualisierungsdatum"),
    "origin" to listOf("Origine", "Origin", "Origen", "Origine", "Herkunft"),
    "storyVersion" to listOf("Versione", "Version", "Versión", "Version", "Version"),
    "titleOnly" to listOf("Solo titolo", "Headline only", "Solo titular", "Titre seul", "Nur Schlagzeile"),
    "original" to listOf("Leggi l’originale", "Read original", "Leer original", "Lire l’original", "Original lesen"),
    "history" to listOf("Cronologia", "Timeline", "Cronología", "Chronologie", "Zeitverlauf"),
    "aiNote" to listOf("Sintesi IA. Verifica le fonti.", "AI summary. Check the original reporting.", "Resumen de IA. Verifica las fuentes.", "Résumé généré par IA. Vérifiez les articles originaux.", "KI-Zusammenfassung. Prüfen Sie die Originalberichte."),
    "downloaded" to listOf("Copia offline", "Offline copy", "Copia sin conexión", "Copie hors ligne", "Offline-Kopie"),
    "demo" to listOf("Edizione demo · Storie e fonti fittizie", "Demo edition · Fictional stories and sources", "Edición demo · Historias y fuentes ficticias", "Édition de démonstration · Actualités et sources fictives", "Demoausgabe · Erfundenes Geschehen und fiktive Quellen"),
    "nextStory" to listOf("Dopo", "Later", "Después", "Après", "Später"),
    "previousStory" to listOf("Prima", "Earlier", "Antes", "Avant", "Früher"),
    "correction" to listOf("Rettifica", "Correction", "Corrección", "Correction", "Korrektur"),
    "disputed" to listOf("Punti controversi", "Disputed points", "Puntos en disputa", "Points contestés", "Strittige Punkte"),
    "uncertain" to listOf("Cosa resta da chiarire", "Open questions", "Preguntas abiertas", "Questions ouvertes", "Offene Fragen"),
    "agreement" to listOf("Dove concordano le fonti", "Where sources agree", "En qué coinciden las fuentes", "Points d’accord", "Übereinstimmungen"),
    "overview" to listOf("Sintesi", "Overview", "Resumen", "Aperçu", "Überblick"),
    "emphasis" to listOf("Cosa aggiunge ogni fonte", "What each source adds", "Qué aporta cada fuente", "Ce que chaque source précise", "Was die Quellen ergänzen"),
    "WORLD" to listOf("Mondo", "World", "Mundo", "Monde", "Welt"),
    "IT" to listOf("Italia", "Italy", "Italia", "Italie", "Italien"),
    "ES" to listOf("Spagna", "Spain", "España", "Espagne", "Spanien"),
    "EU" to listOf("Europa", "Europe", "Europa", "Europe", "Europa"),
    "online" to listOf("Online", "Online", "En línea", "En ligne", "Online"),
    "excerpt" to listOf("Estratto dal feed", "Feed excerpt", "Extracto del canal", "Extrait du flux", "Auszug aus dem Feed"),
    "cited" to listOf("Citato in", "Cited in", "Citado en", "Cité dans", "Zitiert in"),
    "topics" to listOf("Argomenti", "Topics", "Temas", "Sujets", "Themen"),
    "omitted" to listOf("Confronti omessi per fonti mancanti", "Comparisons omitted for missing evidence", "Comparaciones omitidas por falta de fuentes", "Comparaisons omises faute de sources", "Wegen fehlender Belege ausgelassene Vergleiche"),
    "snapshot" to listOf("La copia non riceve aggiornamenti o rettifiche.", "This copy won’t receive updates or corrections.", "Esta copia no recibirá actualizaciones ni rectificaciones.", "Cette copie ne recevra ni mises à jour ni rectifications.", "Diese Kopie erhält keine Aktualisierungen oder Korrekturen."),
    "byDate" to listOf("Per data", "By date", "Por fecha", "Par date", "Nach Datum"),
    "sourceLanguages" to listOf("Lingue delle fonti", "Source languages", "Idiomas de las fuentes", "Langues des sources", "Sprachen der Quellen"),
    "publications" to listOf("Testate", "Publications", "Medios", "Publications", "Medien"),
    "reports" to listOf("Articoli distinti", "Distinct reports", "Artículos distintos", "Articles distincts", "Verschiedene Berichte"),
    "issues" to listOf("Rettifiche e questioni aperte", "Corrections and open issues", "Correcciones y cuestiones abiertas", "Rectifications et questions en suspens", "Korrekturen und offene Punkte"),
)

internal class EditionLabels(language: String) {
    private val index = editionLanguages.indexOf(language).takeIf { it >= 0 } ?: editionLanguages.indexOf("en")
    operator fun invoke(key: String) = editionLabels.getValue(key)[index]
}
