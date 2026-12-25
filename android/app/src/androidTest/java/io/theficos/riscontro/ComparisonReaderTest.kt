package io.theficos.riscontro

import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test

class ComparisonReaderTest {

    private val automation get() = InstrumentationRegistry.getInstrumentation().uiAutomation

    private fun find(text: String, node: AccessibilityNodeInfo? = automation.rootInActiveWindow): AccessibilityNodeInfo? {
        node ?: return null
        if (node.text?.contains(text) == true) return node
        return (0 until node.childCount).firstNotNullOfOrNull { find(text, node.getChild(it)) }
    }

    private fun awaitText(text: String): AccessibilityNodeInfo {
        repeat(80) {
            find(text)?.let { return it }
            Thread.sleep(100)
        }
        error("Missing $text")
    }

    private fun awaitGone(text: String) {
        repeat(80) {
            if (find(text) == null) return
            Thread.sleep(100)
        }
        error("Still visible: $text")
    }

    private fun tap(text: String) {
        var node = awaitText(text)
        while (!node.isClickable) node = node.parent ?: error("No action for $text")
        assertTrue(node.performAction(AccessibilityNodeInfo.ACTION_CLICK))
    }

    @Test fun currentSectionRemainsVisibleOnNarrowPane() {
        val section = mutableStateOf(Section.TODAY)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().width(220.dp)) {
                            SectionBar(section.value, { section.value = it }, false) {}
                        }
                    }
                }
            }
            awaitText("Today")
            tap("More")
            awaitText("Search offline")
            awaitGone("Catch up")
            tap("Search offline")
            awaitText("Search offline")
            scenario.onActivity { section.value = Section.UPDATES }
            awaitText("Updates")
        }
    }

    @Test fun savedSelectionCanBeClearedAndRestrictedToChanges() {
        val report = Source("r", "Daily", "en", "Park reopens", "2026-12-24")
        val story = Story("s", 1, report.title, report.date, "Nature", "IT", listOf(report))
        val snapshot = Snapshot(session = Session("https://example.test", "mock", "id", "user", Long.MAX_VALUE),
            exportedVersions = mapOf("s" to 1))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding()) {
                            SavedExport(listOf(story, story.copy(id = "new", title = "Other story")),
                                snapshot, reader, false)
                        }
                    }
                }
            }
            tap("Choose saved stories")
            awaitText("Stories · 2/2")
            tap("Exclude matches")
            awaitText("Stories · 0/2")
            tap("Include matches")
            awaitText("Stories · 2/2")
            tap("Only new or updated stories")
            awaitText("Stories · 1/2")
        }
    }

    @Test fun appearancePresetAndUndoUpdateThePreview() {
        val bottom = mutableStateOf(false)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    activity.ReaderTheme {
                        ReaderLanguage("en") {
                            val scroll = rememberScrollState()
                            LaunchedEffect(bottom.value) { scroll.scrollTo(if (bottom.value) Int.MAX_VALUE else 0) }
                            Column(Modifier.safeDrawingPadding().verticalScroll(scroll).padding(12.dp)) {
                                AppearanceControls()
                            }
                        }
                    }
                }
            }
            val initial = awaitText("Reading styles ·").text.toString()
            val preset = if (initial.contains("Quick scan")) "Large print" else "Quick scan"
            tap(preset)
            awaitText("Reading styles · $preset")
            scenario.onActivity { bottom.value = true }
            awaitText("Riverside library reopens")
            tap("Undo")
            scenario.onActivity { bottom.value = false }
            awaitText(initial)
        }
    }

    @Test fun refineResetAndInspectListeningQueue() {
        val report = Source("r", "Daily", "en", "Park reopens", "2026-12-24")
        val story = Story("s", 1, report.title, report.date, "Nature", "IT", listOf(report))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            var filters by remember { mutableStateOf(Refinements()) }
                            val stories = listOf(story)
                            val visible = refineEdition(stories, Profile(), filters)
                            EditionFilters(stories, visible.size, filters) { filters = it }
                            Listen(visible, "en", true)
                        }
                    }
                }
            }
            tap("Refine edition")
            tap("Saved")
            awaitText("No stories match")
            tap("Reset filters")
            tap("Refine edition")
            tap("Queue and transcript")
            awaitText("Offline voices only")
            tap("Park reopens")
            awaitText("Play passage 1")
            awaitText("Daily.")
        }
    }

    @Test fun socialLeadsOpenOnlyAnEditionStory() {
        val post = Source("p","@nature.com","en","Solar eclipse visible","2026-12-24",
            url="https://bsky.app/profile/nature.com/post/test",social=true,related=listOf("absent","s"))
        val story = Story("s",1,"Eclissi di sole","2026-12-24","Natura","IT",listOf(
            Source("a","A","it","Eclissi","2026-12-24",origin="A")))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        var selected by remember { mutableStateOf<Story?>(null) }
                        Column(Modifier.safeDrawingPadding()) {
                            SocialDesk(listOf(post), mapOf("s" to story)) { selected=it }
                            selected?.let { EvidenceSignal(it,true) }
                        }
                    }
                }
            }
            tap("Segnalazioni Bluesky")
            awaitText("Solar eclipse visible")
            tap("Eclissi di sole")
            tap("Una sola origine")
            awaitText("L’indicatore descrive")
        }
    }

    @Test fun compactOriginalKeepsExcerptClosedUntilRequested() {
        val report = Source("r", "RaiNews", "it", "Il nuovo parco", "2026-12-24",
            url="https://example.org/report", text="Anteprima riservata", local_only=true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        Column(Modifier.safeDrawingPadding()) { Report(report, compact=true, number=1) }
                    }
                }
            }
            awaitText("Il nuovo parco")
            awaitText("example.org")
            assertNull(find("Anteprima riservata"))
            assertNull(find("Condividi articolo"))
            awaitText("RaiNews")
            tap("Estratto dal feed")
            awaitText("Anteprima riservata")
        }
    }

    @Test fun chooseArticleThenReadCitedTextAndReset() {
        val report = Source("r", "RaiNews", "it", "Il nuovo parco", "2026-12-24")
        val story = Story("s", 1, report.title, report.date, "Natura", "IT", listOf(report))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        var answer by remember { mutableStateOf<Answer?>(null) }
                        var draft by remember { mutableStateOf("") }
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            Exploration(story, answer, mapOf("r" to report), true, false,
                                draft, { draft = it }, { answer = null }) { text, article, web ->
                                check(!web)
                                answer = Answer("s", 1, "it", text,
                                    listOf(Claim("overview", "Articolo ${article?.style} ${article?.depth}", listOf("r"))))
                            }
                        }
                    }
                }
            }
            tap("Approfondisci")
            tap("Verifica le prove")
            awaitText("Taglio dell’articolo · Qualità delle prove")
            tap("Tecnico")
            tap("5 min")
            tap("Leggi l’articolo")
            awaitText("Articolo technical medium")
            tap("Strumenti di lettura")
            tap("Un paragrafo alla volta")
            tap("Strumenti di lettura")
            awaitText("Paragrafo 1")
            tap("Segna · 1")
            awaitText("Togli segno")
            tap("Tutti · 1/1")
            awaitGone("Paragrafo 1")
            tap("RaiNews")
            awaitText("Il nuovo parco")
            tap("Nuova conversazione")
            awaitText("Cancellare la conversazione")
            tap("Chiudi")
            awaitText("Articolo technical medium")
            tap("Nuova conversazione")
            awaitText("Cancellare la conversazione")
            tap("Nuova conversazione")
            awaitText("Che cosa riferisce RaiNews?")
            awaitGone("Articolo technical medium")
        }
    }

    @Test fun privateReportsCanBeComparedWithoutAi() {
        val reports = listOf(
            Source("a", "EL PAÍS", "es", "Primer título", "2026-12-24", local_only = true),
            Source("b", "El Mundo", "es", "Segundo título", "2026-12-24", text = "Otra perspectiva", local_only = true)
        )
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        Column(Modifier.safeDrawingPadding()) { LocalComparison(reports) }
                    }
                }
            }
            tap("Confronto senza IA")
            awaitText("Confronto senza IA")
            awaitText("Primer título")
            awaitText("Otra perspectiva")
            tap("Chiudi")
            awaitGone("Primer título")
            awaitText("Confronto senza IA")
        }
    }

    @Test fun groupedComparisonOpensTheCitedOriginal() {
        val sources = listOf(
            Source("a", "RaiNews", "it", "Stop agli occhiali di Meta nei Paesi Bassi, si riapre il dibattito", "2026-12-24"),
            Source("b", "elDiario.es", "es", "Países Bajos prohíbe la venta de las gafas de Meta por privacidad", "2026-12-24", origin = "EFE")
        ).associateBy { it.id }
        val sections = comparisonSections(listOf(
            Claim("overview", "Secondo i due titoli, i Paesi Bassi hanno imposto uno stop agli occhiali intelligenti di Meta.", listOf("a", "b")),
            Claim("agreement", "Entrambe le testate citano lo stop nei Paesi Bassi.", listOf("a", "b")),
            Claim("emphasis", "elDiario.es precisa che il divieto riguarda la vendita e cita la privacy.", listOf("b")),
            Claim("emphasis", "RaiNews colloca la notizia nel dibattito sugli occhiali intelligenti.", listOf("a"))
        ))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        val theme = Appearance(night = Night.AEGEAN)
                        MaterialTheme(colorScheme = theme.colors(true), typography = theme.typography()) {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(18.dp),
                                    verticalArrangement = Arrangement.spacedBy(14.dp)) {
                                    sections.forEach { ComparisonCard(it, sources) }
                                }
                            }
                        }
                    }
                }
            }
            awaitText("Punti in comune")
            assertNull(find("Entrambe le testate"))
            assertNull(find("Países Bajos"))
            tap("Punti in comune")
            awaitText("Entrambe le testate")
            tap("Punti in comune")
            tap("RaiNews · elDiario.es")
            awaitText("Países Bajos")
        }
    }
}
