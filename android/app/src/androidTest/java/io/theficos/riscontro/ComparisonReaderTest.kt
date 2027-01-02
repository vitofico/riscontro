package io.theficos.riscontro

import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.view.accessibility.AccessibilityNodeInfo
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.Density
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
import org.junit.After
import org.junit.Assert.*
import org.junit.Test
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import okhttp3.ResponseBody.Companion.toResponseBody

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
        // A redraw can replace the node between finding and pressing it.
        await("a press on $text") {
            generateSequence(find(text)) { it.parent }.firstOrNull { it.isClickable }
                ?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
        }
    }

    private fun nodes(node: AccessibilityNodeInfo? = automation.rootInActiveWindow): List<AccessibilityNodeInfo> =
        if (node == null) emptyList() else listOf(node) + (0 until node.childCount).flatMap { nodes(node.getChild(it)) }

    private fun await(label: String, condition: () -> Boolean) {
        repeat(80) {
            if (condition()) return
            Thread.sleep(100)
        }
        error("Timed out: $label")
    }

    private fun enabled(button: String): Boolean {
        val label = nodes().first { it.text?.toString() == button }
        return label.isEnabled && label.parent?.isEnabled != false
    }

    // Selectable article text is reported as editable too, but it takes no input.
    private fun field() = nodes().firstOrNull { AccessibilityNodeInfo.AccessibilityAction.ACTION_SET_TEXT in it.actionList }

    private fun type(value: String) {
        val text = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, value) }
        await("a text field") {
            field()?.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, text) == true
        }
    }

    @After fun forgetDrafts() {
        (InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro).reader.drafts.clear()
    }

    private fun capture(name: String) {
        if (InstrumentationRegistry.getArguments().getString("readingScreens") != "true") return
        automation.waitForIdle(400, 5000)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        context.openFileOutput("reading-$name.png", 0).use { output ->
            automation.takeScreenshot().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, output)
        }
    }

    private fun select(text: String, length: Int) {
        val node = awaitText(text)
        node.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
        val range = Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 0)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, length)
        }
        assertTrue(node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, range))
    }

    private fun swipe(down: Boolean) {
        val bounds = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics
        val x = bounds.widthPixels / 2
        val upper = bounds.heightPixels / 4
        val lower = upper * 3
        val command = if (down) "input swipe $x $lower $x $upper 500" else "input swipe $x $upper $x $lower 500"
        ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes() }
    }

    private val source = Source("r", "Chronicle", "en", "The park reopens", "2026-12-24",
        url = "https://example.org/park", origin = "a", text = "The park has reopened.")
    private val park = Story("park", 1, source.title, source.date, "Nature", "IT", listOf(source),
        summary = "Riverside paths have reopened. The bridge will stay closed until March.")

    private fun sample(vararg stories: Story) = Screen(Snapshot(
        session = Session("https://example.test", "mock", "id", "user", Long.MAX_VALUE),
        profile = Profile(language = "en", paused = true), editionLanguage = "en",
        lastRefresh = System.currentTimeMillis(),
        edition = Edition(stories.toList(), Budget(0, 10, 0), route = "mock", live = true, managed = true)
    ), ready = true)

    @Test fun exploreFollowsTheEventAndItsOriginalReports() {
        val lead = park.copy(episode = Episode("park", "open", 2))
        val copy = source.copy(id = "wire", outlet = "Town Post", title = "The park opens its gates")
        val wire = lead.copy(id = "copy", title = copy.title, sources = listOf(copy))
        val unrelated = park.copy(id = "garden", title = "Garden paths close")
        val screen = sample(lead, wire, unrelated)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            tap("Explore")
            awaitText("Event map")
            tap("Town Post")
            awaitText(copy.title)
            assertNull(find(unrelated.title))
            automation.waitForIdle(500,5000)
            capture("selected-report")
            tap("Open story")
            awaitText("Follow a question")
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("Close")
            awaitText(copy.title)
            tap("Close")
            awaitText("Event map")
        }
    }

    @Test fun mapShowsTheReportsOnBothEndsAndRecentres() {
        fun story(id: String, title: String, outlet: String) = park.copy(id=id,title=title,
            sources=listOf(source.copy(id=id,title=title,outlet=outlet,origin=outlet,url="https://example.org/$id")))
        val bridge=story("bridge","Floods close the river bridge","City Post")
        val buses=story("bus","Buses divert via the east bank","Transit News")
        val closed=story("park","Flood shuts riverside park","River Gazette")
        val wire=story("wire","River crossing shut after overnight rain","Daily Wire")
        val footpath=story("path","Walkers diverted away from the closed park","Evening News")
        val plan=EditorialEdition(bridge.date,listOf(EditorialItem("bridge",listOf("bridge","wire")),
            EditorialItem("bus",listOf("bus")),EditorialItem("park",listOf("park")),EditorialItem("path",listOf("path"))),
            listOf(EditorialConnection("bridge","bus","Diversion","Buses were rerouted when the bridge closed.","bridge","bus"),
                EditorialConnection("bridge","park","Same flood","Both sites closed during the same flood.","bridge","park"),
                EditorialConnection("park","path","Footpaths","Walkers had to avoid the closed park.","park","path")))
        val original=sample(bridge,buses,closed,wire,footpath)
        val screen=original.copy(snapshot=original.snapshot.copy(edition=original.snapshot.edition!!.copy(editorial=plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader,screen,0) {} }
            tap("Explore")
            awaitText("Diversion")
            automation.waitForIdle(500,5000)
            capture("network")
            tap("Same flood")
            // Refresh UiAutomation's cached descendants of the same lazy-list item.
            fun shown(text: String) = await(text) {
                if (android.os.Build.VERSION.SDK_INT >= 34) automation.clearCache()
                find(text) != null
            }
            shown("Both sites closed")
            automation.waitForIdle(500,5000)
            capture("flood")
            tap("Close")
            shown(closed.title)
            assertNull(find(footpath.title))
            tap(closed.title)
            shown("Back to")
            shown(footpath.title)
            awaitGone(buses.title)
            tap(footpath.title)
            shown("Footpaths")
            tap("Footpaths")
            shown("Walkers had to avoid")
            tap("Close")
            shown("Back to")
            awaitGone(bridge.title)
            tap("Back to")
            shown(bridge.title)
            shown("Footpaths")
            tap("Footpaths")
            shown("Walkers had to avoid")
            tap("Close")
            shown("Back to")
            tap("Back to")
            shown(buses.title)
            tap("Same flood")
            shown("Both sites closed")
        }
    }

    @Test fun exploreOpensSharedStoriesAndRestoresTheTopic() {
        val edition = sample(
            park.copy(topic = "Economy", tags = listOf("Energy"), title = "Solar power cuts bills"),
            park.copy(id = "fares", topic = "Economy", tags = listOf("Transport"), title = "New regional fares"),
            park.copy(id = "market", topic = "Economy", tags = listOf("Culture"), title = "Museum tickets stay free"),
            park.copy(id = "trains", topic = "Economy", tags = listOf("Public spending"), title = "More trains in January"),
            park.copy(id = "wind", topic = "Energy", tags = listOf("Environment"), title = "New wind turbines"))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            fun attach() = scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) { Newspaper(reader, edition, 0) {} }
                            }
                        }
                    }
                }
            }
            attach()
            awaitText("Solar power cuts bills")
            tap("Explore")
            awaitText("Event map")
            tap("Browse by topic")
            awaitText("Explore topics")
            awaitText("Stories · 4")
            capture("map")
            tap("Energy")
            // UiAutomation can cache the old descendants of the same lazy-list header.
            await("shared topics") {
                if (android.os.Build.VERSION.SDK_INT >= 34) automation.clearCache()
                find("Economy + Energy") != null
            }
            awaitText("Solar power cuts bills")
            assertNull(find("New wind turbines"))
            capture("shared")
            scenario.recreate()
            attach()
            awaitText("Economy + Energy")
            tap("Solar power cuts bills")
            awaitText("Follow a question")
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("Economy + Energy")
            tap("Show all stories")
            awaitText("New wind turbines")
            tap("Today")
            awaitText("Solar power cuts bills")
            assertNull(find("Quiet reading"))
        }
    }

    @Test fun outsideSelectionHasALeftLinkWithBothCitations() {
        val prior = park.copy(id = "prior", title = "River rises", summary = "Flood warning", timeline = listOf(park.id),
            sources = listOf(source.copy(id = "river", title = "River rises", outlet = "Town Post", url = "https://example.org/river")),
            links = listOf(StoryLink(park.id, "follow-up", "coverage", "river")))
        val lead = park.copy(timeline = listOf(prior.id), links = listOf(StoryLink(prior.id, "background", "coverage", source.id)))
        val plan = EditorialEdition(park.date, listOf(EditorialItem(lead.id, listOf(lead.id))))
        val data = sample(lead,prior)
        val screen = data.copy(snapshot = data.snapshot.copy(edition = data.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            awaitText("Related coverage · 1")
            assertNull(find(prior.title))
            capture("left-link")
            tap(lead.title)
            awaitText("Explore further")
            tap("Related coverage · 1")
            awaitText("Background")
            awaitText("Back to the story")
            automation.waitForIdle(500,5000)
            if (android.os.Build.VERSION.SDK_INT >= 34) automation.clearCache()
            tap("Background")
            awaitText("Why these events connect")
            awaitText("Town Post provides background for this story.")
            awaitText("Chronicle")
            automation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            awaitGone("Why these events connect")
            awaitText("Back to the story")
            tap("Back to the story")
            await("collapsed article graph") {
                if (android.os.Build.VERSION.SDK_INT >= 34) automation.clearCache()
                find("Background") == null && find("Related coverage · 1") != null
            }
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitGone("Explore further")
            tap("Related coverage · 1")
            awaitText("Event map")
            awaitText("Background")
        }
    }

    @Test fun fivePapersCanHavePartialEvidenceAndASharedOrigin() {
        val reports = (1..5).map { i ->
            source.copy(id = "r$i", outlet = "Paper $i", title = "Park report $i",
                text = if (i == 1) "" else "Details about path $i", url = "https://example.org/$i",
                origin = if (i < 3) "Wire" else "Desk $i")
        }
        val check = FactCheck("unknown", park.title, revision = 2, gap = "partial",
            checked_at = park.date, reason = "The reports do not establish the reopening date.")
        val lead = park.copy(sources = reports, insight = Insight("policy", check))
        val plan = EditorialEdition(park.date, listOf(EditorialItem(lead.id, listOf(lead.id))))
        val data = sample(lead)
        val screen = data.copy(snapshot = data.snapshot.copy(edition = data.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            awaitText("Partial evidence")
            tap(lead.title)
            awaitText("Sources · 5")
            assertNull(find("Unrated"))
            tap("Partial evidence")
            awaitText(check.reason)
            awaitText("Source reports · 5")
            awaitText("With excerpts · 4")
            awaitText("Reporting origins · 4")
            awaitText("Headline only")
            assertNull(find("5/5"))
            capture("evidence")
        }
    }

    @Test fun dailyReaderKeepsTheOriginalsTogetherAndQuestionsOptional() {
        val lead = park.copy(episode = Episode("park", "open", 2), insight = Insight("policy", FactCheck("unknown", park.title, revision = 2)))
        val extra = source.copy(id = "other", outlet = "Town Post", title = "The park opens its gates")
        val second = park.copy(id = "second", title = extra.title, sources = listOf(extra),
            episode = Episode("park", "plan", 1))
        val plan = EditorialEdition(park.date, listOf(EditorialItem(lead.id, listOf(lead.id, second.id))))
        val sample = sample(lead, second)
        val screen = sample.copy(snapshot = sample.snapshot.copy(edition = sample.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            tap(lead.title)
            awaitText("Explore further")
            awaitText("Length and sources")
            awaitText("Search the web")
            fun searchSwitch() = generateSequence(find("Search the web")) { it.parent }.firstOrNull { it.isCheckable }
            await("visible web search choice") { searchSwitch()?.isChecked == true }
            tap("Search the web")
            await("web search disabled") { searchSwitch()?.isChecked == false }
            tap("Unrated")
            awaitText("Source reports · 1")
            assertNull(find("Source reports · 2"))
            automation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            awaitGone("Source reports · 1")
            assertNull(find("Quiet reading"))
            tap("Sources · 2")
            awaitText(extra.title)
            awaitText("Close")
            automation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            awaitGone("Close")
            awaitText("Explore further")
            tap("Ask a question")
            awaitText("Search the web")
            assertEquals(1, nodes().count { it.text?.toString() == "Search the web" })
            assertEquals(false, searchSwitch()?.isChecked)
        }
    }

    @Test fun dailySearchBackRestoresTheEventBeforeLeavingTheReader() {
        val lookup = StoryResearch()
        val found = park.copy(id = "research-extra", title = "Repairs in the park", insufficient = true)
        runBlocking { lookup.load(true) { found } }
        val screen = sample(park)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) {
                Detail(app.reader, screen, park, false, null, {}, {}, lookup, {}, daily = true, finish = {})
            }
            awaitText(found.title)
            awaitText("Finish edition")
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitGone(found.title)
            awaitText(park.summary)
            assertFalse(lookup.requested)
        }
    }

    @Test fun singleTopicConnectsStoriesWithoutARepeatedTopicButton() {
        val bridge = park.copy(id = "bridge", title = "River bridge reopens")
        val plan = EditorialEdition(park.date, listOf(
            EditorialItem(park.id, listOf(park.id)), EditorialItem(bridge.id, listOf(bridge.id))
        ), listOf(EditorialConnection(park.id, bridge.id, "Flooding", "The river closed both the bridge and the park.")))
        val sample = sample(park, bridge)
        val screen = sample.copy(snapshot = sample.snapshot.copy(edition = sample.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            tap("What connects these stories")
            awaitText("Story 2")
            awaitText("Flooding")
            awaitText("The river closed both the bridge and the park.")
            assertEquals(1, nodes().count { it.text?.contains("Flooding") == true })
            tap("Connections")
            tap("All topics")
            awaitText("Choose a topic")
            awaitGone("Story 2")
        }
    }

    @Test fun dailyMapKeepsTheSelectedTopicOnReturnFromRelatedReading() {
        fun story(id: String, title: String) = park.copy(id = id, title = title,
            sources = listOf(source.copy(id = id, title = title, url = "https://example.org/$id")))
        val bridge = story(id = "bridge", title = "River bridge reopens")
        val tram = story(id = "tram", title = "Tram service resumes")
        val ferry = story(id = "ferry", title = "New ferry route opens")
        val plan = EditorialEdition(park.date, listOf(
            EditorialItem(park.id, listOf(park.id)), EditorialItem(bridge.id, listOf(bridge.id)),
            EditorialItem(tram.id, listOf(tram.id), EditorialConnection(tram.id, ferry.id, "Flooding", "The flood changed both routes."))
        ), listOf(EditorialConnection(park.id, bridge.id, "Flooding", "The river closed both the bridge and the park.")))
        val sample = sample(park, bridge, tram, ferry)
        val screen = sample.copy(snapshot = sample.snapshot.copy(edition = sample.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            tap("More")
            awaitText("Settings")
            assertNull(find("Read the edition"))
            automation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            awaitGone("Settings")
            tap("Related · Flooding")
            awaitText("The flood changed both routes.")
            tap("Close")
            awaitText("Event map")
            assertNull(find(bridge.title))
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("What connects these stories")
            tap("Explore")
            awaitText("Event map")
            tap("Connections")
            awaitText(bridge.title)
            awaitText("Open story")
            assertNull(find(ferry.title))
            awaitText("1 / 2")
            await("next published connection") {
                generateSequence(nodes().firstOrNull { it.contentDescription?.toString() == "Next connection" }) { it.parent }
                    .firstOrNull { it.isClickable }
                    ?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
            }
            awaitText("2 / 2")
            awaitText(tram.title)
            awaitText(ferry.title)
            tap("Open story")
            awaitGone("Open story")
            awaitText(tram.title)
            awaitText(tram.summary)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("2 / 2")
            awaitText(tram.title)
            awaitText(ferry.title)
            assertNull(find(bridge.title))
            await("previous published connection") {
                generateSequence(nodes().firstOrNull { it.contentDescription?.toString() == "Previous connection" }) { it.parent }
                    .firstOrNull { it.isClickable }
                    ?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
            }
            awaitText("1 / 2")
            awaitText(bridge.title)
            awaitGone("The flood changed both routes.")
        }
    }

    @Test fun returningFromLastLeadAcknowledgesOnlyToday() {
        val other = park.copy(id = "more", title = "The market is open")
        val leads = listOf(park) + (2..5).map { park.copy(id = "story$it", title = "Story $it", summary = "Report $it") }
        val initial = sample(*leads.toTypedArray(), other).snapshot
        val plan = EditorialEdition(park.date, leads.map { EditorialItem(it.id, listOf(it.id)) })
        val start = initial.copy(profile = initial.profile.copy(paused = false, initialized = true),
            edition = initial.edition!!.copy(editorial = plan))
        withReader("finish-today", start) { reader, _ ->
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                show(scenario) {
                    val screen by reader.state.collectAsState()
                    Newspaper(reader, screen, 0) {}
                }
                tap(park.title)
                awaitText(park.summary)
                for (i in 1..4) {
                    await("read $i leads") { reader.state.value.snapshot.profile.read.size == i }
                    assertNull(find("You’re caught up"))
                    tap("Next story")
                    awaitText("Report " + (i + 1))
                }
                awaitText("You’re caught up")
                scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
                awaitText("Back to the edition")
                awaitText("You’re caught up")
                awaitText("5 of 5 read")
                capture("complete")
                tap("Back to the edition")
                tap(park.title)
                tap("Finish edition")
                awaitText("You’re caught up")
                tap("Show all stories")
                awaitText(other.title)
                awaitGone("You’re caught up")
                assertFalse(other.id in reader.state.value.snapshot.profile.read)
            }
        }
    }

    @Test fun allStoriesKeepsNavigationAndSeparatesDays() {
        val reports = (0..19).map { i ->
            val day = if (i < 4) park.date else "2026-12-22"
            val title = listOf("River bridge reopens", "Library opens on Sundays", "Buses divert east",
                "New market in the square", "Flood defences approved", "Solar panels for schools",
                "Tram service resumes", "New ferry route opens").getOrElse(i) { "Local report $i" }
            val id = "row" + i.toString().padStart(2, '0')
            park.copy(id = id, title = title, date = day, summary = "Report number $i",
                sources = listOf(source.copy(id = id,title = title,date = day,published_at = day + "T13:00:00Z")))
        }
        val plan = EditorialEdition(park.date,reports.take(2).map { EditorialItem(it.id,listOf(it.id)) })
        val original = sample(*reports.toTypedArray())
        val screen = original.copy(snapshot = original.snapshot.copy(edition = original.snapshot.edition!!.copy(editorial = plan)))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader,screen,0) {} }
            tap("Show all stories")
            awaitGone("Show all stories")
            awaitText("Following")
            assertNull(find("Briefing"))
            if (find("Dec 22") == null) swipe(true)
            awaitText("Dec 22")
            capture("continuous")
            for (step in 1..10) {
                if (find(reports.last().title) != null) break
                swipe(true)
            }
            awaitText(reports.last().title)
            awaitGone(reports[4].title)
            awaitGone("Dec 24")
            awaitText("Dec 22")
            capture("pinned")
            tap(reports.last().title)
            awaitText(reports.last().summary)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("Following")
            awaitText(reports.last().title)
            awaitText("Dec 22")
            tap("Explore")
            awaitText("Event map")
            tap("Browse by topic")
            awaitText("Nature")
            awaitText("Following")
            capture("topics")
            tap("More")
            tap("Saved")
            awaitText("Following")
            capture("saved")
            tap("Today")
            awaitText(reports.last().title)
        }
    }

    @Test fun fiveStoriesThenTheRestAndSourcedContextBeforeResearch() {
        val earlier = park.copy(id = "works", title = "Repairs begin at the riverside", date = "2026-12-22",
            episode = Episode("park", "works", 1), summary = "Two paths will close.",
            sources = listOf(source.copy(id = "works", outlet = "Town Gazette", date = "2026-12-22",
                url = "https://example.org/works", published_at = "2026-12-22T13:00:00Z")))
        val lead = park.copy(episode = Episode("park", "reopens", 1),
            sources = listOf(source.copy(published_at = park.date + "T13:00:00Z")))
        val rest = listOf("New trains for Milan", "Library opens on Sundays", "Market moves to the square",
            "Flood defences approved", "Solar panels for schools").mapIndexed { i, title ->
            park.copy(id = "story$i", topic = "Topic $i", title = title, summary = "Details for $title",
                sources = listOf(source.copy(id = "story$i", title = title)))
        }
        val edition = sample(lead, earlier, *rest.toTypedArray())
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, edition, 0) {} }
            awaitText(lead.title)
            capture("front-page")
            tap(lead.title)
            awaitText("Town Gazette")
            awaitText("Earlier")
            awaitText("Dec 22")
            awaitText(rest.first().title)
            capture("event")
            if (find("Explore further") != null)
                assertTrue(bounds("Next story").bottom <= bounds("Explore further").top)
            tap(earlier.title)
            awaitText(earlier.summary)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("Next story")
            tap("Next story")
            awaitText(rest.first().summary)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText(lead.title)
            if (find("Show all stories") == null) swipe(true)
            awaitText("Show all stories · 6")
            assertNull(find(rest.last().title))
            capture("front-end")
            tap(rest[3].title)
            awaitText("End of today’s selection")
            assertNull(find("Next story"))
            tap("End of today’s selection")
            awaitText(lead.title)
            if (find("Show all stories") == null) swipe(true)
            awaitText("Show all stories · 6")
            tap("Show all stories")
            awaitGone("Show all stories")
            if (find(rest.last().title) == null) swipe(true)
            tap(rest.last().title)
            awaitText(rest.last().summary)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText(rest.last().title)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText(lead.title)
            if (find("Show all stories") == null) swipe(true)
            awaitText("Show all stories · 6")
        }
    }

    @Test fun shortReadingIncludesEarlierContextBeforeCompletion() {
        val earlier = park.copy(id = "past", title = "Earlier repairs ".repeat(9), date = "2026-12-22",
            episode = Episode("park", "repairs", 1),
            sources = listOf(source.copy(id = "past", date = "2026-12-22",
                url = "https://example.org/past", published_at = "2026-12-22T13:00:00Z")))
        val lead = park.copy(episode = Episode("park", "open", 1), summary = "The park is open.",
            sources = listOf(source.copy(published_at = park.date + "T13:00:00Z")))
        val initial = sample(lead, earlier).snapshot
        val expanded = mutableStateOf(false)
        withReader("short-context", initial.copy(profile = initial.profile.copy(paused = false))) { reader, _ ->
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                show(scenario) {
                    val screen by reader.state.collectAsState()
                    Box(if (expanded.value) Modifier.fillMaxSize() else Modifier.height(245.dp)) {
                        Detail(reader, screen, lead, false, null, {}, {}, open = {})
                    }
                }
                awaitText(lead.summary)
                Thread.sleep(650)
                assertTrue(reader.state.value.snapshot.profile.read.isEmpty())
                scenario.onActivity { expanded.value = true }
                awaitText("Earlier repairs")
                await("completion at the end of the context") {
                    reader.state.value.snapshot.profile.read.keys.containsAll(listOf(earlier.id, lead.id))
                }
            }
        }
    }

    @Test fun todayKeepsTheLeadSummaryAndOpensEvidenceSeparately() {
        val check = FactCheck("unknown", "Public access has resumed.", checked_at = park.date, revision = 2)
        val lead = park.copy(insight = Insight("safety", check))
        val next = park.copy(id = "walk", title = "A riverside footpath opens", summary = "The path is three miles long.",
            insight = Insight("policy", check.copy(fact = "The footpath is open.", status = "scored", level = 3)))
        val corrected = park.copy(id = "plaza", title = "The market moves to the square", topic = "Markets",
            insight = Insight("other", check.copy(fact = "The new location is disputed.", status = "conflict")))
        val edition = sample(lead, next, corrected)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        activity.ReaderTheme {
                            Column(Modifier.safeDrawingPadding()) { Newspaper(reader, edition, 0) {} }
                        }
                    }
                }
            }
            awaitText("Riverside paths")
            awaitText(next.title)
            assertNull(find("three miles"))
            awaitText("Reliability 3/5")
            awaitText("Conflicting accounts")
            capture("today")
            tap("Unrated")
            awaitText(check.fact)
            assertNull(find("Follow a question"))
            tap("Unrated")
            awaitGone(check.fact)
            tap(next.title)
            awaitText("three miles")
        }
    }

    @Test fun questionOpensItsStoryAndSurvivesRecreation() {
        val other = park.copy(id = "walk", title = "A new footpath", summary = "A short walk")
        val data = sample(park, other)
        val inbox = mutableIntStateOf(0)
        val edition = data.copy(snapshot = data.snapshot.copy(questions = listOf(FollowedQuestion(park.id, null, "price"))))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            fun attach() = scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding()) {
                            Newspaper(reader, edition, inbox.intValue) { inbox.intValue = 0 }
                        }
                    }
                }
            }
            attach()
            tap("My questions")
            awaitText("How much will it cost?")
            tap(park.title)
            awaitText("Follow a question")
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("My questions")
            scenario.recreate()
            attach()
            tap("My questions")
            awaitText("How much will it cost?")
            tap(park.title)
            awaitText("Follow a question")
            scenario.onActivity { inbox.intValue++ }
            awaitText("Updates")
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText("Follow a question")
        }
    }

    @Test fun pendingExportSurvivesRecreationAndRejectsChangedVersion() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            val start=sample(park).snapshot
            val data=start.copy(profile=start.profile.copy(saved=listOf(park.id)))
            val request=ExportRequest(data.session!!,mapOf(park.id to park.version),"en")
            scenario.onActivity { (it.application as Riscontro).reader.pendingExport.value=request }
            scenario.recreate()
            scenario.onActivity {
                val reader=(it.application as Riscontro).reader
                try {
                    val restored=reader.pendingExport.value!!
                    assertEquals(listOf(park),data.resolveExport(restored))
                    assertNull(data.copy(edition=data.edition!!.copy(events=listOf(park.copy(version=2)))).resolveExport(restored))
                } finally { reader.pendingExport.value=null }
            }
        }
    }

    @Test fun retryPendingPreferencesInsideSettings() {
        val db=androidx.room.Room.inMemoryDatabaseBuilder(
            InstrumentationRegistry.getInstrumentation().targetContext, ReaderDb::class.java).build()
        try {
            val dao=db.vault()
            val sql=db.openHelper.writableDatabase
            val iv=ByteArray(12)
            val edit=Edit("saved", "park", true)
            val initial=sample(park)
            val pending=initial.snapshot.edit(edit)
            val bytes=json.encodeToString(Snapshot.serializer(),pending).toByteArray()
            sql.execSQL("CREATE TRIGGER reject_write BEFORE INSERT ON VaultRow BEGIN SELECT RAISE(ABORT, 'fixture full'); END")
            assertTrue(runCatching { dao.put(iv,bytes) }.isFailure)
            val retry=java.util.concurrent.CountDownLatch(1)
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                scenario.onActivity { activity ->
                    val reader=(activity.application as Riscontro).reader
                    activity.setContent {
                        ReaderLanguage("en") {
                            ReaderSettings(reader, initial.copy(retryEdits=listOf(edit),problem=R.string.vault_unsaved),
                                true, {}, retryChanges={ retry.countDown() }) {}
                        }
                    }
                }
                awaitText("Retry saving changes")
                sql.execSQL("DROP TRIGGER reject_write")
                tap("Retry saving changes")
                assertTrue(retry.await(5,java.util.concurrent.TimeUnit.SECONDS))
                dao.put(iv,bytes)
                assertEquals(listOf("park"),json.decodeFromString<Snapshot>(joinRows(dao.get()).decodeToString()).profile.saved)
            }
        } finally { db.close() }
    }

    @Test fun oversizedDismissalDoesNotLearnASkip() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader=(activity.application as Riscontro).reader
                activity.setContent {
                    val density=LocalDensity.current
                    ReaderLanguage("en") {
                        CompositionLocalProvider(LocalDensity provides Density(density.density,2f)) {
                            Newspaper(reader,sample(park.copy(title="Long headline ".repeat(20))),0) {}
                        }
                    }
                }
            }
            tap("⋯")
            tap("Hide for now")
            awaitGone("Hide for now")
            val exposure=Exposure()
            assertFalse(exposure.qualifies("park",400,1200))
            exposure.observe(emptySet(),5000,true)
            assertTrue(exposure.opened("another").isEmpty())
        }
    }

    @Test fun declinedDecimalTranslationShowsOriginalWithWarning() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val item = json.decodeFromString<ReadingItem>(
                    """{"id":"r","text":"Tasa 10,5%","headline":false,"translated":false,"translation_withheld":true}"""
                )
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding()) {
                            SourceReading(listOf(item), mapOf("r" to source.copy(lang="es", text=item.text)))
                        }
                    }
                }
            }
            awaitText("Translation failed validation")
            awaitText("Tasa 10,5%")
        }
    }

    @Test fun selectNewsTextToStartAnEditableTranslation() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().imePadding()) {
                            Detail(reader, sample(park), park, false, null, {}, {}, open = {})
                        }
                    }
                }
            }
            select(park.title, "The park".length)
            awaitText("Explain")
            tap("Translate")
            val field = awaitText("Translate this passage into English. «The park»")
            assertTrue(field.isEditable)
            assertTrue(field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, "Please also explain the context")
            }))
            awaitText("Please also explain the context")
        }
    }

    @Test fun selectingGeneratedTextNeverSendsTheDraft() {
        var requests = 0
        val quote = "Two paths are open."
        val answer = Answer(park.id, 1, "en", "Report", listOf(Claim("answer", quote, listOf(source.id))))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        var draft by remember { mutableStateOf("Earlier question") }
                        Column(Modifier.safeDrawingPadding().imePadding().verticalScroll(rememberScrollState()).padding(16.dp)) {
                            Exploration(park, answer, mapOf(source.id to source), true, false,
                                draft, { draft = it }, {}) { _, _, _ -> requests++ }
                        }
                    }
                }
            }
            select(quote, 9)
            awaitText("Explain")
            assertNull(find("Translate"))
            tap("Explain")
            assertTrue(awaitText("Can you explain this passage in more detail? «Two paths»").isEditable)
            assertEquals(0, requests)
        }
    }

    @Test fun darkNarrowReaderAtLargeTypeRestoresNavigationWhenScrollingBack() {
        val edition = sample(park.copy(summary = park.summary + " " +
            "Visitors can use the north gate and the footpath alongside the gardens. " +
            "A temporary route connects the station to the riverside market. " +
            "The council has published a map of the accessible entrances."))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    val look = Appearance(mode = Mode.DARK, size = 21, serif = true)
                    SideEffect {
                        androidx.core.view.WindowCompat.getInsetsController(activity.window, activity.window.decorView)
                            .isAppearanceLightStatusBars = false
                    }
                    CompositionLocalProvider(LocalAppearance provides look,
                        LocalDensity provides Density(LocalDensity.current.density * 1.24f, 1.3f)) {
                        MaterialTheme(colorScheme = look.colors(true), typography = look.typography()) {
                            Surface(Modifier.fillMaxSize()) {
                                ReaderLanguage("en") {
                                    Column(Modifier.safeDrawingPadding()) { Newspaper(reader, edition, 0) {} }
                                }
                            }
                        }
                    }
                }
            }
            tap(park.title)
            awaitText("← Today")
            capture("dark")
            val header = bounds("← Today")
            automation.waitForIdle(400, 5000)
            swipe(true)
            awaitGone("More ⋯")
            // The completion card has its own “← Today” link below the story.
            await("the header leaving the viewport") {
                find("← Today") == null || !android.graphics.Rect.intersects(header, bounds("← Today"))
            }
            swipe(false)
            awaitText("More ⋯")
            await("the back button returning to the header") {
                find("← Today") != null && android.graphics.Rect.intersects(header, bounds("← Today"))
            }
        }
    }

    @Test fun linkedStoryAndSearchSurviveSavedStateRestorationAndInbox() {
        val linked = park.copy(id = "bridge", title = "The bridge repairs", summary = "Renovation began in July.")
        val edition = sample(park.copy(timeline = listOf(linked.id)), linked)
        val inbox = mutableIntStateOf(0)
        val attached = mutableStateOf(true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        val holder = rememberSaveableStateHolder()
                        if (attached.value) holder.SaveableStateProvider("reader") {
                            Column(Modifier.safeDrawingPadding()) {
                                Newspaper(reader, edition, inbox.intValue) { inbox.intValue = 0 }
                            }
                        }
                    }
                }
            }
            tap("More")
            tap("Search offline")
            awaitText("Search downloaded stories")
            fun editable(node: AccessibilityNodeInfo): AccessibilityNodeInfo? =
                if (node.isEditable) node else (0 until node.childCount).firstNotNullOfOrNull { node.getChild(it)?.let(::editable) }
            val field = checkNotNull(editable(automation.rootInActiveWindow))
            assertTrue(field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, "Riverside")
            }))
            tap(park.title)
            awaitText("Sources · 1")
            awaitGone(linked.title)
            swipe(true)
            tap("Timeline")
            tap(linked.title)
            awaitText(linked.summary)
            scenario.onActivity { attached.value = false }
            awaitGone(linked.summary)
            scenario.onActivity { attached.value = true }
            awaitText(linked.summary)
            scenario.onActivity { inbox.intValue = 1 }
            awaitText("caught up")
            fun back() = scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            back()
            awaitText(linked.summary)
            back()
            awaitText(park.summary)
            back()
            awaitText("Riverside")
            awaitText(park.title)
        }
    }

    @Test fun openStoryAndReachOriginalReportsFromTheReadingActions() {
        val lead = Source("a", "La Piazza", "it", "Riapre il parco lungo il fiume", "2026-12-24",
            url = "https://example.org/parco", origin = "a", text = "Il parco è di nuovo aperto.")
        val other = lead.copy(id = "b", outlet = "Il Diario", title = "Nuovi percorsi lungo il fiume", origin = "b")
        val story = Story("park", 1, lead.title, lead.date, "Ambiente", "IT", listOf(lead, other),
            summary = "Dopo sei mesi di lavori tornano accessibili i sentieri e la pista ciclabile. Il ponte pedonale resta chiuso.")
        val next = story.copy(id = "train", title = "Due nuove corse serali per Milano", topic = "Trasporti",
            summary = "Il nuovo orario parte lunedì. I treni fermeranno anche a Lodi e a Pavia.", sources = listOf(other))
        val snapshot = Snapshot(session = Session("https://example.test", "mock", "id", "user", Long.MAX_VALUE),
            profile = Profile(language = "it", paused = true), editionLanguage = "it",
            lastRefresh = System.currentTimeMillis() - REFRESH_INTERVAL_MS - 1000,
            edition = Edition(listOf(story, next), Budget(0, 10, 0), route = "mock", live = true, managed = true))
        val screen = mutableStateOf(Screen(snapshot, ready = true))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) {
                                    Newspaper(reader, screen.value, 0) {}
                                }
                            }
                        }
                    }
                }
            }
            awaitText("Filtri")
            awaitText(lead.title)
            assertNull(find("Solo con almeno 2 fonti"))
            awaitText("Ultimo aggiornamento")
            val fresh = snapshot.copy(lastRefresh = System.currentTimeMillis())
            scenario.onActivity { screen.value = Screen(fresh, ready = true) }
            awaitGone("Ultimo aggiornamento")
            capture("feed")
            tap("Filtri")
            awaitText("Ultimo aggiornamento")
            tap("Filtri")
            awaitGone("Ultimo aggiornamento")
            scenario.onActivity { screen.value = screen.value.copy(problem = R.string.offline) }
            awaitText("Ultimo aggiornamento")
            scenario.onActivity { screen.value = screen.value.copy(problem = null) }
            tap(lead.title)
            awaitText("La Piazza ↗")
            awaitText("Salva")
            assertNull(find("Filtra articoli"))
            assertFalse(nodes().any { it.text?.toString() == "Segui" })
            capture("story")
            tap("Altro ⋯")
            await("story follow action") { nodes().any { it.text?.toString() == "Segui" } }
            awaitText("Impostazioni")
            automation.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            awaitGone("Impostazioni")
            tap("Fonti · 2")
            awaitText("Filtra articoli")
            awaitText(other.title)
            awaitText("Cerca per parole chiave")
            tap("Chiudi")
            awaitGone("Filtra articoli")
            tap("Prossima notizia")
            awaitText(next.title)
            tap("Fonti · 1")
            awaitText("Estratto dal feed")
            assertNull(find("Filtra articoli"))
        }
    }

    @Test fun inlineResearchKeepsManualSearchOptionalAndOffersReadableContext() {
        val lookup = StoryResearch()
        val second = source.copy(id = "s", outlet = "Bulletin", text = "The gate opens at eight.", local_only = true)
        val restricted = park.copy(sources = listOf(source.copy(local_only = true), second))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState())) {
                            Discovery(reader, sample(restricted), story = restricted, state = lookup)
                        }
                    }
                }
            }
            awaitText("Explore further")
            assertNull(find("Google News"))
            tap("ⓘ")
            awaitText("Personal feed text stays private")
            awaitText("Find sources only · Free")
            awaitText("Google News · Wikipedia · GOV.UK · Europe PMC")
            tap("ⓘ")
            kotlinx.coroutines.runBlocking { lookup.load(true) { null } }
            awaitText("No matching public coverage")
            awaitText(second.text)
            assertNull(find("Keywords"))
            tap("Search by keyword")
            awaitText("Keywords")
            kotlinx.coroutines.runBlocking { lookup.load(true) { park.copy(id = "research-public") } }
            awaitText(park.summary)
            awaitGone("Keywords")
            assertNull(find(second.text))
            awaitText("Read with these sources")
            kotlinx.coroutines.runBlocking { lookup.load(false) { null } }
            awaitGone("Read with these sources")
            awaitGone(park.summary)
        }
    }

    @Test fun privateStoryStartsWithReadingAndOnePrimaryAction() {
        val second = source.copy(id = "s", outlet = "Bulletin", text = "The gate opens at eight.", local_only = true)
        val restricted = park.copy(sources = listOf(source.copy(local_only = true), second))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        val look = Appearance(mode = Mode.DARK)
                        MaterialTheme(colorScheme = look.colors(true), typography = look.typography()) {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) { Newspaper(reader, sample(restricted), 0) {} }
                            }
                        }
                    }
                }
            }
            tap(park.title)
            awaitText(park.summary)
            awaitText("Explore further · 1 AI request")
            awaitText("Sources · 2")
            assertNull(find("Personal feed text"))
            assertNull(find("Filter reports"))
            assertNull(find("Google News"))
            capture("private")
            tap("Sources · 2")
            awaitText("Bulletin")
        }
    }

    // Compact rows show a check beside the headline. Its spoken label
    // stays localized even though the row no longer repeats it visually.
    private fun readBadge() = nodes().firstOrNull {
        it.text?.toString() == "✓" && it.contentDescription?.toString() == "Letta"
    }

    @Test fun syncedParagraphAndCompletionMark() {
        val today = java.time.LocalDate.now().toString()
        val story = park.copy(date = today, title = "Riapre il parco lungo il fiume")
        val key = java.util.UUID.randomUUID().toString()
        val paragraphs = (0..20).map { Claim("overview", "Tappa $it. " +
            "Il parco riapre oggi al pubblico. I lavori continuano sulla sponda orientale. ".repeat(2), listOf("r")) }
        val state = sample(story)
        val profile = Profile(language = "it", places = mapOf(story.id to Place(System.currentTimeMillis(), 1, 10, key)))
        val screen = state.copy(snapshot = state.snapshot.copy(editionLanguage = "it", profile = profile),
            answer = Answer(story.id, 1, "it", "Approfondisci", paragraphs, article = true, receipt = key))
        val done = mutableStateOf(false)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) {
                                    if (done.value) Newspaper(reader, screen.copy(answer = null,
                                        snapshot = screen.snapshot.copy(profile = profile.copy(places = emptyMap(),
                                            read = mapOf(story.id to story.cursor())))), 0) {}
                                    else Detail(reader, screen, story, false, null, {}, {}, open = {})
                                }
                            }
                        }
                    }
                }
            }
            awaitText("Tappa 10.")
            awaitGone("Tappa 1.")
            assertNull(readBadge())
            capture("resume")
            scenario.onActivity { done.value = true }
            await("the spoken read label and check") { readBadge() != null }
            val badge = android.graphics.Rect()
            val title = android.graphics.Rect()
            requireNotNull(readBadge()).getBoundsInScreen(badge)
            awaitText(story.title).getBoundsInScreen(title)
            assertTrue("Read badge precedes the headline", badge.right <= title.left &&
                badge.centerY() in title.top..title.bottom)
            capture("completed")
        }
    }

    @Test fun welcomeAndReadingShortcuts() {
        val today = java.time.LocalDate.now().toString()
        val news = listOf("Il primo treno della notte attraversa le Alpi", "Una biblioteca tra gli alberi",
            "Il parco riapre dopo sei mesi di lavori", "Torna il tram sul lungomare").mapIndexed { i, title ->
            val item = source.copy(id = "s$i", lang = "it", outlet = "Il Diario", title = title, date = today)
            park.copy(id = "id$i", title = title, date = today, topic = listOf("Trasporti","Cultura","Ambiente","Città")[i],
                summary = listOf("Il collegamento tra Milano e Parigi sarà attivo ogni sera. La prima partenza è prevista per venerdì.",
                    "La sala di lettura sarà aperta anche nei fine settimana.",
                    "Riaprono le piste ciclabili lungo il fiume. Per il ponte servirà ancora un mese.",
                    "Corse ogni dieci minuti dal centro alla spiaggia.")[i],
                sources = if (i == 0) listOf(item, item.copy(id = "second", origin = "b", outlet = "La Voce")) else listOf(item))
        }
        val screen = sample(*news.toTypedArray())
        val edition = screen.copy(snapshot = screen.snapshot.copy(session = null, editionLanguage = "it",
            profile = Profile(language = "it", chronological = true, read = mapOf(news[1].id to news[1].cursor())),
            checkpoints = mapOf(news[2].id to Checkpoint(System.currentTimeMillis(), 1, 0, 0))))
        val welcome = mutableStateOf(true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) {
                                    if (welcome.value) SignIn(reader, Screen(ready = true)) else Newspaper(reader, edition, 0) {}
                                }
                            }
                        }
                    }
                }
            }
            awaitText("Continua con Authentik")
            capture("welcome")
            tap("Password")
            awaitText("Accedi con password")
            scenario.onActivity { welcome.value = false }
            awaitText("Da leggere  3")
            await("completed story") { readBadge() != null }
            capture("today")
            tap("Da leggere  3")
            awaitGone(news[1].title)
            assertNull(readBadge())
            tap("Tutte  4")
            awaitText(news[1].title)
            // The expanded feed spells out the read label beside the date.
            awaitText("✓ Letta")
            tap("Riprendi la lettura")
            awaitText("← Oggi")
            awaitText(news[2].title)
            capture("continued")
            tap("← Oggi")
            awaitText("Da leggere  3")
        }
    }

    @Test fun slowPassiveRefreshDoesNotBlockPreferencesOrMoveAnActiveFeed() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "slow.db", "riscontro.test.slow")
        val initial = sample(park).snapshot
        val profile = initial.profile.copy(initialized = true)
        val newer = initial.edition!!.copy(events = listOf(park.copy(id = "new"), park))
        val downloading = java.util.concurrent.CountDownLatch(1)
        val release = java.util.concurrent.CountDownLatch(1)
        val http = okhttp3.OkHttpClient.Builder().addInterceptor { chain ->
            val request = chain.request()
            val body = if (request.url.encodedPath.endsWith("/profile"))
                json.encodeToString(Revision.serializer(), payload(Revision(1), profile))
            else {
                downloading.countDown()
                check(release.await(10, java.util.concurrent.TimeUnit.SECONDS))
                json.encodeToString(Edition.serializer(), newer)
            }
            okhttp3.Response.Builder().request(request).protocol(okhttp3.Protocol.HTTP_1_1)
                .code(200).message("OK").header("ETag", "next").body(body.toResponseBody()).build()
        }.build()
        try {
            vault.write(initial.copy(profile = profile, lastRefresh = 1, followSystem = false))
            val reader = Reader(app, { vault }, http)
            val request = reader.resume()
            try {
                assertTrue(downloading.await(5, java.util.concurrent.TimeUnit.SECONDS))
                reader.interacted()
                runBlocking { kotlinx.coroutines.withTimeout(3000) { reader.preferMultiple(!initial.multipleFirst).join() } }
                assertEquals(!initial.multipleFirst, vault.read().multipleFirst)
                assertFalse(reader.state.value.busy)
                assertNull(reader.state.value.progress)
            } finally {
                release.countDown()
                runBlocking { request.join() }
            }
            assertEquals(1, reader.state.value.newStories())
            assertEquals(!initial.multipleFirst, vault.read().multipleFirst)
            assertEquals("next", vault.read().editionTag)
            assertEquals(1, reader.state.value.displayed().snapshot.edition!!.events.size)
            reader.leave()
            assertNull(reader.state.value.held)
            // A fresh launch with no input should reveal a fast result automatically.
            vault.write(initial.copy(profile = profile, lastRefresh = 1, followSystem = false))
            val fresh = Reader(app, { vault }, http)
            runBlocking { fresh.loadArchive().join() }
            runBlocking { fresh.resume().join() }
            assertEquals("next",fresh.state.value.snapshot.editionTag)
            assertNull(fresh.state.value.held)
            assertEquals("new",fresh.state.value.displayed().snapshot.edition!!.events.first().id)
            fresh.leave()
        } finally {
            vault.erase()
        }
    }

    @Test fun offlineOpenThenQuietUpdateDuringReading() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "quiet.db", "riscontro.test.quiet")
        val today = java.time.LocalDate.now().toString()
        val lead = park.copy(date = today)
        val added = park.copy(id = "ferry", date = today, title = "A new ferry starts service",
            sources = listOf(source.copy(id = "new", title = "The new ferry", origin = "ferry")))
        val initial = sample(lead).snapshot.copy(lastRefresh = 1, editionTag = "old", followSystem = false)
        val profile = initial.profile.copy(initialized = true)
        val patch = initial.edition!!.copy(events = listOf(added), delta = EditionDelta("old", 1, listOf(-1, 0)))
        val online = java.util.concurrent.atomic.AtomicBoolean(false)
        val requests = java.util.concurrent.atomic.AtomicInteger()
        val http = okhttp3.OkHttpClient.Builder().addInterceptor { chain ->
            requests.incrementAndGet()
            if (!online.get()) throw java.io.IOException("offline")
            val request = chain.request()
            val body = if (request.url.encodedPath.endsWith("/profile"))
                json.encodeToString(Revision.serializer(),payload(Revision(1), profile))
            else {
                check(request.header("If-None-Match") == "old")
                json.encodeToString(Edition.serializer(),patch)
            }
            okhttp3.Response.Builder().request(request).protocol(okhttp3.Protocol.HTTP_1_1)
                .code(200).message("OK").header("ETag","next").body(body.toResponseBody()).build()
        }.build()
        try {
            vault.write(initial.copy(profile = profile))
            val reader = Reader(app, { vault }, http)
            runBlocking { reader.resume().join() }
            assertEquals(1, requests.get())
            assertNull(reader.state.value.problem)
            assertFalse(reader.state.value.busy)
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                scenario.onActivity { activity ->
                    activity.setContent {
                        val screen by reader.state.collectAsState()
                        ReaderLanguage("en") {
                            activity.ReaderTheme {
                                Surface(Modifier.fillMaxSize()) {
                                    Column(Modifier.safeDrawingPadding()) { Newspaper(reader, screen, 0) {} }
                                }
                            }
                        }
                    }
                }
                tap(lead.title)
                awaitText("← Today")
                online.set(true)
                assertTrue(runBlocking { reader.warm() })
                assertNull(reader.state.value.progress)
                assertEquals("next",vault.read().editionTag)
                assertEquals(added.id,vault.read().edition!!.events.first().id)
                awaitText("← Today")
                tap("← Today")
                awaitText("↑ 1 new story")
                awaitGone(added.title)
                capture("updates")
                tap("↑ 1 new story")
                awaitText(added.title)
                awaitGone("↑ 1 new story")
                reader.leave()
                val count = requests.get()
                runBlocking { reader.resume().join() }
                assertEquals(count, requests.get())
            }
        } finally {
            vault.erase()
        }
    }

    @Test fun frontPageOpensLeadAndSwitchesToSaved() {
        val today = java.time.LocalDate.now().toString()
        val lead = Story("a", 1, "A new night train connects Milan and Barcelona", today, "Transport", "IT",
            listOf(Source("a1", "Il Giornale Locale", "en", "Night train launches", today, origin = "a1"),
                Source("a2", "Diario Central", "es", "Nuevo tren nocturno", today, origin = "a2")),
            summary = "The first departures are scheduled for spring, with stops along the Mediterranean coast.")
        val saved = Story("b", 1, "Madrid opens its riverbanks to a second urban forest", today, "Climate", "ES",
            listOf(Source("b1", "Diario Central", "en", "A riverside forest", today, origin = "b1")),
            summary = "Residents will help plant the first trees this winter.")
        val snapshot = Snapshot(profile = Profile(language = "en", saved = listOf(saved.id), paused = true, chronological = true),
            editionLanguage = "en", lastRefresh = System.currentTimeMillis(),
            edition = Edition(listOf(lead, saved), Budget(0, 0, 0), live = true))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) {
                                    Newspaper(reader, Screen(snapshot, ready = true), 0) {}
                                }
                            }
                        }
                    }
                }
            }
            awaitText(lead.title)
            capture("edition")
            tap(lead.title)
            awaitText("← Today")
            capture("lead")
            tap("← Today")
            tap("Saved")
            awaitText(saved.title)
            awaitGone(lead.title)
        }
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

    @Test fun marketFiltersAppearOnlyWhenNeeded() {
        val report = Source("r", "Daily", "en", "Market report", "2026-12-24")
        val market = Story("m", 1, report.title, report.date, "Markets", "IT", listOf(report),
            topic_key = "Markets", tag_keys = listOf("Markets", "Stocks and bonds", "Economy"),
            tags = listOf("Markets", "Stocks and bonds", "Economy"))
        val stories = listOf(market, market.copy(id = "p", tag_keys = listOf("Markets", "Personal finance"),
            tags = listOf("Markets", "Personal finance")), market.copy(id = "t", topic_key = "Technology",
            topic = "Technology", tag_keys = emptyList(), tags = emptyList()))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            var filters by remember { mutableStateOf(Refinements()) }
                            val visible = refineEdition(stories, Profile(), filters)
                            EditionFilters(stories, Snapshot().frontPage(stories, filters, emptySet()), filters) { filters = it }
                            androidx.compose.material3.Text("Showing " + visible.joinToString { it.id })
                        }
                    }
                }
            }
            tap("Filters")
            awaitGone("Markets · All")
            tap("Topic · All")
            tap("Markets")
            awaitText("Topic · Markets")
            tap("Markets · All")
            tap("Personal finance")
            awaitText("Showing p")
            capture("markets")
            tap("Reset filters")
            awaitText("Showing m, p, t")
            awaitGone("Markets · All")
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
                            EditionFilters(stories, Snapshot().frontPage(stories, filters, emptySet()), filters) { filters = it }
                            Listen(visible, "en", true)
                        }
                    }
                }
            }
            tap("Filters")
            tap("Only 2+ reporting sources")
            awaitText("No stories have two distinct")
            tap("Saved")
            awaitText("Active filters · 2")
            tap("Reset filters")
            tap("Filters")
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
                            var leads by remember { mutableStateOf(false) }
                            SectionBar(Section.TODAY, {}, false, { leads = true }) {}
                            if (leads) SocialDesk(listOf(post), mapOf("s" to story), {}, { leads = false }) { selected = it }
                            selected?.let { EvidenceSignal(it) }
                        }
                    }
                }
            }
            tap("Altro")
            tap("Segnalazioni Bluesky")
            awaitText("Solar eclipse visible")
            tap("Eclissi di sole")
            tap("Una sola origine")
            awaitText("L’indicatore descrive")
        }
    }

    @Test fun fullCitationShowsTheOriginalOnceAndOnlyPartialQuotesNeedAnExcerpt() {
        val report = Source("r", "RaiNews", "it", "Il nuovo parco", "2026-12-24",
            url="https://example.org/report", text="Il parco apre sabato.")
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            fun show(quote: String) = scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        Column(Modifier.safeDrawingPadding()) {
                            Report(report, compact=true, number=1, excerpts=listOf(EvidencePassage(report.id, quote)))
                        }
                    }
                }
            }
            show(report.text)
            awaitText("«Il parco apre sabato.»")
            awaitText("example.org")
            assertNull(find("Estratto dal feed"))
            show("apre sabato")
            awaitText("«apre sabato»")
            tap("Estratto dal feed")
            awaitText("Il parco apre sabato.")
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

    @Test fun manualSearchRestoresPaidReadingAndLastCreditHidesQuestionAndToken() {
        val lookup = StoryResearch()
        val found = source.copy(id = "s", outlet = "Second", title = "Un altro punto di vista")
        val match = park.copy(id = "research-reload", title = found.title, sources = listOf(found),
            summary = "Risultato pubblico.", display_lang = "it")
        val original = park.copy(display_lang = "it")
        fun answer(story: Story, body: String) = Answer(story.id, story.version, "it", "Leggi",
            listOf(Claim("overview", body, listOf(story.sources.first().id))), article = true)
        val paid = answer(match, "Una lettura già addebitata.")
        val primary = answer(original, "La lettura principale.")
        val active = mutableStateOf(paid)
        val exhausted = mutableStateOf(false)
        kotlinx.coroutines.runBlocking { lookup.load(false) { match } }
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        val base = sample(original)
                        val edition = checkNotNull(base.snapshot.edition).copy(managed = !exhausted.value,
                            budget = Budget(if (exhausted.value) 1 else 0, 1, 0))
                        val screen = base.copy(snapshot = base.snapshot.copy(editionLanguage = "it", edition = edition,
                            profile = base.snapshot.profile.copy(language = "it")), answer = active.value)
                        Column(Modifier.safeDrawingPadding()) {
                            Detail(reader, screen, original, false, null, {}, {}, lookup, {})
                        }
                    }
                }
            }
            awaitText("Una lettura già addebitata.")
            awaitText("Chiedi su questa storia")
            assertNull(find("Cerca sul web"))
            tap("Torna alla notizia")
            awaitText("Altre fonti trovate · 1")
            awaitGone("Una lettura già addebitata.")
            tap("Altre fonti trovate · 1")
            awaitText("Una lettura già addebitata.")
            scenario.onActivity { exhausted.value = true }
            awaitGone("Chiedi su questa storia")
            awaitGone("Token per questa richiesta")
            awaitText("Le richieste IA di oggi sono esaurite")
            awaitText("Fonti · 2")
            tap("Torna alla notizia")
            scenario.onActivity { active.value = primary; exhausted.value = false }
            awaitText("La lettura principale.")
            assertNull(find("Le richieste IA di oggi sono esaurite"))
            tap("Altre fonti trovate · 1")
            awaitText("Risultato pubblico.")
            awaitGone("La lettura principale.")
        }
    }

    @Test fun ninePublicResultsStayReadableAfterRejection() {
        val lookup = StoryResearch()
        val reports = (1..9).map { source.copy(id = "s$it", title = "Titolo $it", outlet = "Testata $it",
            url = "https://example.org/$it", lang = "es", local_only = false) }
        val reading = listOf(ReadingItem("s3", "Il negoziato è ripreso a Roma.", false, true),
            ReadingItem("s2", "Le parti si incontreranno domani.", true, true))
        val match = park.copy(id = "research-results", sources = reports, source_reading = reading)
        val restricted = park.copy(sources = listOf(source.copy(local_only = true)))
        val result = Answer(match.id, match.version, "it", "Leggi con le fonti trovate · 2 min",
            emptyList(), fallback = true, reading = reading)
        val shown = mutableStateOf<Answer?>(null)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        val base = sample(restricted)
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            Discovery(reader, base.copy(snapshot = base.snapshot.copy(editionLanguage = "it",
                                profile = base.snapshot.profile.copy(language = "it")), answer = shown.value),
                                story = restricted, state = lookup)
                        }
                    }
                }
            }
            kotlinx.coroutines.runBlocking { lookup.load(true) { match } }
            awaitText(reading.first().text)
            awaitText("Traduzione automatica")
            awaitText("Leggi con le fonti trovate")
            scenario.onActivity { shown.value = result }
            awaitText("Fonti · 9")
            awaitGone("Aggiorna la rassegna")
            awaitText("Dalle fonti")
            awaitText(reading.last().text)
            awaitGone("Fonti citate")
            awaitGone("2 min")
            awaitGone("Nessun paragrafo corrispondente")
            capture("findings")
            tap("Fonti · 9")
            awaitText("Titolo 1")
            tap("Chiudi")
            awaitGone("Titolo 1")
            scenario.onActivity { shown.value = null }
            kotlinx.coroutines.runBlocking { lookup.load(true) { match.copy(insufficient = true, coverage = "headlines") } }
            awaitText("Solo titoli")
            awaitText("Nessuna richiesta IA addebitata")
            awaitText(reading.first().text)
            awaitGone("Leggi con le fonti trovate")
            awaitGone("1 richiesta IA")
            capture("insufficient")
        }
    }

    @Test fun unverifiedArticleShowsSearchResultsInSources() {
        val report = Source("r", "RaiNews", "it", "La tregua a Kherson", "2026-12-25")
        val story = Story("s", 1, report.title, report.date, "Mondo", "IT", listOf(report))
        val found = report.copy(id = "web", outlet = "DIRE", title = "Il contesto della tregua", url = "https://example.org/news")
        val result = Answer("s", 1, "it", "Approfondisci", emptyList(), background = listOf(found), fallback = true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            Exploration(story, result, emptyMap(), true, false, "", {}, {}) { _, _, _ -> error("Retry") }
                        }
                    }
                }
            }
            awaitText("La richiesta è stata conteggiata")
            awaitGone("Verifica il tuo account")
            capture("fallback")
            tap("Fonti · 2")
            awaitText(found.title)
        }
    }

    @Test fun generatedArticleUsesNumberedReferencesAndKeepsTheOriginalsAccessible() {
        val first = source.copy(id = "a", outlet = "La Piazza", lang = "it", title = "Riapre il parco lungo il fiume",
            text = "Il sentiero torna accessibile sabato.")
        val second = first.copy(id = "b", outlet = "The Daily", lang = "en", title = "Bridge reopening",
            text = "The bridge is still closed.")
        val third = first.copy(id = "c", outlet = "La Riva", title = "Nuova pista ciclabile", text = "")
        val story = park.copy(title = first.title, sources = listOf(first), summary = "Estratto iniziale del giornale.",
            display_lang = "it")
        val claims = listOf(
            Claim("overview", "Da sabato si potrà tornare a percorrere il sentiero sulla riva del fiume. " +
                "I lavori hanno richiesto sei mesi, durante i quali il parco è rimasto chiuso.", listOf("a")),
            Claim("context", "Per attraversare il fiume bisognerà ancora usare il ponte della stazione. " +
                "La passerella del parco resterà chiusa fino a marzo.", listOf("b"),
                listOf(EvidencePassage("b", "The bridge is still closed.", "Il ponte è ancora chiuso."),
                    EvidencePassage("b", "Bridge reopening", "Riapertura del ponte"))),
            Claim("context", "Chi arriva in bicicletta potrà invece entrare dal cancello nord, collegato alla nuova pista ciclabile.", listOf("c", "a"))
        )
        val edition = sample(story)
        val answer = Answer(story.id, story.version, "it", "Approfondisci · 2 min", claims,
            background = listOf(second, third), article = true, coverage = "multiple",
            sections = listOf(ReadingSection("question", "E il ponte?", listOf(
                Claim("context", "Il ponte resta chiuso.", listOf("b"))))))
        val screen = edition.copy(snapshot = edition.snapshot.copy(editionLanguage = "it",
            profile = edition.snapshot.profile.copy(language = "it")), answer = answer)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("it") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) {
                                Column(Modifier.safeDrawingPadding()) {
                                    Detail(reader, screen, story, false, null, {}, {}, open = {})
                                }
                            }
                        }
                    }
                }
            }
            awaitText("Lettura IA")
            awaitText("[3,1]")
            awaitText("Più fonti")
            awaitText("E il ponte?")
            awaitGone("Il ponte resta chiuso.")
            awaitGone("2 min")
            awaitGone(story.summary)
            awaitGone(second.outlet)
            awaitGone("Altre fonti trovate")
            capture("article")
            var node = awaitText("Per attraversare")
            while (node.actionList.none { it.label?.contains("Fonti citate [2]") == true }) {
                node = node.parent ?: error("No paragraph citation action")
            }
            val action = node.actionList.first { it.label?.contains("Fonti citate [2]") == true }
            assertTrue(node.performAction(action.id))
            awaitText("«Il ponte è ancora chiuso.»")
            awaitText("«Riapertura del ponte»")
            awaitGone(second.title)
            awaitGone(second.text)
            awaitGone(third.title)
            capture("sources")
            tap("Originale · EN")
            awaitText("«Bridge reopening»")
            awaitText(second.text)
            tap("Chiudi")
            awaitGone(second.title)
            tap("E il ponte?")
            awaitText("Il ponte resta chiuso.")
            capture("sections")
            tap("E il ponte?")
            awaitGone("Il ponte resta chiuso.")
        }
    }

    @Test fun previewStaysVisibleUntilTheReaderOpensTheBroaderVersion() {
        val report = Source("r", "RaiNews", "it", "Il nuovo parco", "2026-12-24")
        val story = Story("s", 1, report.title, report.date, "Natura", "IT", listOf(report))
        val preview = Answer("s", 1, "it", "Approfondisci",
            listOf(Claim("overview", "Prima lettura del parco", listOf("r"))),
            article = true, coverage = "single")
        val final = Answer("s", 1, "it", "Approfondisci",
            listOf(Claim("overview", "Nuove fonti sul parco", listOf("r"))),
            article = true, coverage = "limited")
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        var early by remember { mutableStateOf(true) }
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(12.dp)) {
                            Exploration(story, if (early) preview else final, mapOf("r" to report), true, false,
                                "", {}, {}, preview = early, openUpdate = { early = false }) { _, _, _ -> error("Retry") }
                        }
                    }
                }
            }
            awaitText("Prima lettura del parco")
            awaitGone("Nuove fonti sul parco")
            tap("Leggi la versione con più fonti")
            awaitText("Nuove fonti sul parco")
            awaitGone("Prima lettura del parco")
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
                                check(web)
                                answer = Answer("s", 1, "it", text,
                                    listOf(Claim("overview", "Articolo ${article?.style} ${article?.depth}", listOf("r"))),
                                    article = article != null)
                            }
                        }
                    }
                }
            }
            awaitGone("Cerca sul web")
            tap("Formato e fonti")
            awaitText("Cerca sul web")
            tap("Formato e fonti")
            awaitText("1 richiesta IA")
            awaitGone("Leggi con IA")
            awaitGone("Tecnico")
            tap("Approfondisci")
            awaitText("Lettura IA")
            awaitGone("3 parole")
            awaitGone("2 min")
            awaitText("Articolo news short")
            awaitGone("Strumenti di lettura")
            tap("Fonti · 1")
            tap("Strumenti di lettura")
            tap("Un paragrafo alla volta")
            tap("Strumenti di lettura")
            awaitText("Paragrafo 1")
            tap("Segna · 1")
            awaitText("Togli segno")
            tap("Tutti · 1/1")
            awaitGone("Paragrafo 1")
            tap("Fonti · 1")
            awaitText("Il nuovo parco")
            tap("Chiudi")
            awaitGone("Il nuovo parco")
            tap("Fonti · 1")
            tap("Strumenti di lettura")
            tap("Nuova conversazione")
            awaitText("Cancellare la conversazione")
            tap("Chiudi")
            awaitText("Articolo news short")
            tap("Nuova conversazione")
            awaitText("Cancellare la conversazione")
            tap("Nuova conversazione")
            tap("Formato e fonti")
            awaitText("Cerca sul web")
            awaitText("Cosa è successo, perché conta")
            awaitGone("Articolo news short")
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

    @Test fun usedUpAllowanceIsExplainedWhereTheReadingWouldBe() {
        val base = sample(park)
        val screen = base.copy(snapshot = base.snapshot.copy(edition = base.snapshot.edition!!.copy(budget = Budget(3, 3, 0))))
        val across = mutableStateOf(false)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding()) {
                            if (across.value) AcrossSearch(reader, screen, "What changed?") {}
                            else Detail(reader, screen, park, false, null, {}, {}, open = {})
                        }
                    }
                }
            }
            awaitText("They renew at midnight UTC")
            assertNull(field())
            scenario.onActivity { across.value = true }
            awaitText("What changed?")
            awaitText("They renew at midnight UTC")
            assertFalse(enabled("Ask"))
        }
    }

    @Test fun failedReadingStopsPreparingAndAnAnswerIsAnnounced() {
        val busy = mutableStateOf(false)
        val answer = mutableStateOf<Answer?>(null)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState())) {
                            Exploration(park, answer.value, mapOf(source.id to source), !busy.value, busy.value,
                                "", {}, {}) { _, _, _ -> busy.value = true }
                        }
                    }
                }
            }
            tap("Explore further")
            assertEquals(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE, awaitText("Preparing your reading").liveRegion)
            scenario.onActivity { busy.value = false }
            awaitGone("Preparing your reading")
            // A save makes the reader busy too.
            scenario.onActivity { busy.value = true }
            await("a busy reader") { !enabled("Explore further · 1 AI request") }
            assertNull(find("Preparing your reading"))
            scenario.onActivity { busy.value = false }
            await("an idle reader") { enabled("Explore further · 1 AI request") }
            tap("Explore further")
            awaitText("Preparing your reading")
            scenario.onActivity {
                answer.value = Answer(park.id, 1, "en", "Report", listOf(Claim("overview", "Two paths are open.", listOf(source.id))), article = true)
                busy.value = false
            }
            assertEquals(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE, awaitText("Your reading is ready").liveRegion)
            awaitText("Two paths are open.")
            assertNull(find("Preparing your reading"))

            scenario.onActivity { answer.value = null }
            tap("Explore further")
            awaitText("Preparing your reading")
            scenario.onActivity {
                answer.value = Answer(park.id, 1, "en", "Report", emptyList(), article = true, insufficient = true)
                busy.value = false
            }
            assertEquals(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE,
                awaitText("Too little material for an AI article").liveRegion)
            assertNull(find("Your reading is ready"))
        }
    }

    @Test fun menusMarkExactlyOneCurrentChoice() {
        val voices = listOf(AudioVoice("Alba", "en-GB", 1), AudioVoice("Bruno", "en-US", 2))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState())) {
                            var choice by remember { mutableStateOf("a") }
                            StudioMenu("Tone", mapOf("a" to "Plain", "b" to "Formal"), choice, true) { choice = it }
                            var voice by remember { mutableStateOf<String?>(null) }
                            VoicePicker("en", voices, voice, true) { voice = it }
                            var filters by remember { mutableStateOf(Refinements()) }
                            EditionFilters(listOf(park), Snapshot().frontPage(listOf(park), filters, emptySet()), filters) { filters = it }
                        }
                    }
                }
            }
            fun expect(current: String) {
                await("one choice, $current") {
                    val marked = nodes().filter { it.isCheckable && it.isChecked }
                    marked.size == 1 && find(current, marked.single()) != null
                }
                assertNull(find("✓ "))
            }
            tap("Tone · Plain")
            expect("Plain")
            capture("menu")
            tap("Formal")
            tap("Tone · Formal")
            expect("Formal")
            tap("Plain")
            awaitText("Local voice · English")
            tap("Bruno")
            expect("Bruno (en-US)")
            tap("Alba (en-GB)")
            awaitText("Alba ▾")
            tap("Filters")
            tap("Original language · All")
            expect("All")
            tap("English")
            awaitText("Original language · English")
        }
    }

    @Test fun unsentQuestionSurvivesRecreationAndSignOutForgetsIt() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "drafts.db", "riscontro.test.drafts")
        try {
            vault.write(sample(park).snapshot)
            val reader = Reader(app, { vault })
            fun show(activity: MainActivity) = activity.setContent {
                ReaderLanguage("en") {
                    Column(Modifier.safeDrawingPadding().imePadding()) {
                        Detail(reader, sample(park), park, false, null, {}, {}, open = {})
                    }
                }
            }
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                scenario.onActivity(::show)
                awaitText("Ask a question")
                type("Who paid for the works?")
                awaitText("Who paid for the works?")
                scenario.recreate()
                scenario.onActivity(::show)
                awaitText("Who paid for the works?")
                assertFalse(json.encodeToString(Snapshot.serializer(), vault.read()).contains("Who paid"))
                runBlocking { reader.logout().join() }
                awaitGone("Who paid for the works?")
                assertTrue(reader.drafts.isEmpty())
            }
        } finally { vault.erase() }
    }

    @Test fun savedArchiveIsSearchedAfterAColdStart() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "archive.db", "riscontro.test.archive")
        val saved = park.copy(id = "ferry", title = "A ferry returns to the lake", summary = "The crossing takes ten minutes.")
        try {
            val initial = sample(park).snapshot
            vault.write(initial.copy(archived = listOf(saved),
                profile = initial.profile.copy(saved = listOf(saved.id), read = mapOf(saved.id to saved.cursor()))))
            for (section in listOf("Search offline", "Reading history")) {
                val reader = Reader(app, { vault })
                ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                    scenario.onActivity { activity ->
                        activity.setContent {
                            val screen by reader.state.collectAsState()
                            ReaderLanguage("en") {
                                Column(Modifier.safeDrawingPadding()) { if (screen.ready) Newspaper(reader, screen, 0) {} }
                            }
                        }
                    }
                    awaitText(park.title)
                    assertTrue(reader.state.value.archiveDeferred)
                    tap("More")
                    tap(section)
                    if (section == "Search offline") type("ferry")
                    awaitText(saved.title)
                }
            }
        } finally { vault.erase() }
    }

    @Test fun backReturnsToTodayBeforeLeaving() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") { Column(Modifier.safeDrawingPadding()) { Newspaper(reader, sample(park), 0) {} } }
                }
            }
            awaitText(park.title)
            scenario.onActivity { assertFalse(it.onBackPressedDispatcher.hasEnabledCallbacks()) }
            tap("Saved")
            awaitGone(park.title)
            scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
            awaitText(park.title)
            scenario.onActivity {
                assertFalse(it.isFinishing)
                assertFalse(it.onBackPressedDispatcher.hasEnabledCallbacks())
            }
        }
    }

    @Test fun hiddenStoryStaysHiddenUntilItsEvidenceChanges() {
        val second = park.copy(id = "bridge", title = "The bridge repairs")
        val edition = mutableStateOf(sample(park, second))
        val attached = mutableStateOf(true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        val holder = rememberSaveableStateHolder()
                        if (attached.value) holder.SaveableStateProvider("reader") {
                            Column(Modifier.safeDrawingPadding()) { Newspaper(reader, edition.value, 0) {} }
                        }
                    }
                }
            }
            awaitText(second.title)
            val hidden = if (nodes().mapNotNull { it.text?.toString() }.first { it == park.title || it == second.title } == park.title) park else second
            tap("⋯")
            tap("Hide for now")
            awaitGone(hidden.title)
            scenario.onActivity { attached.value = false }
            awaitGone("Restore hidden stories")
            val ferry = park.copy(id = "ferry", title = "A new ferry starts")
            scenario.onActivity { edition.value = sample(park, second, ferry); attached.value = true }
            awaitText(ferry.title)
            assertNull(find(hidden.title))
            awaitText("Restore hidden stories")
            scenario.onActivity {
                edition.value = sample(*listOf(park, second, ferry).map { if (it.id == hidden.id) it.copy(version = 2) else it }.toTypedArray())
            }
            awaitText(hidden.title)
            awaitGone("Restore hidden stories")
        }
    }

    @Test fun briefingLengthIsRememberedOnTheDevice() {
        val launch = mutableIntStateOf(0)
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val choices = context.getSharedPreferences("reading", android.content.Context.MODE_PRIVATE)
        choices.edit().clear().commit()
        fun chosen() = nodes().filter { it.isCheckable && it.isChecked }.mapNotNull { chip -> nodes(chip).firstNotNullOfOrNull { it.text } }
        try {
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                scenario.onActivity { activity ->
                    val reader = (activity.application as Riscontro).reader
                    activity.setContent {
                        ReaderLanguage("en") {
                            Column(Modifier.safeDrawingPadding()) {
                                key(launch.intValue) { Newspaper(reader, sample(park), 0) {} }
                            }
                        }
                    }
                }
                tap("Briefing")
                await("five minutes") { chosen().singleOrNull()?.contains("5") == true }
                tap("20 min")
                await("twenty minutes") { chosen().singleOrNull()?.contains("20") == true }
                scenario.onActivity { launch.intValue++ }
                await("a new reader") { chosen().isEmpty() }
                tap("Briefing")
                await("twenty minutes again") { chosen().singleOrNull()?.contains("20") == true }
            }
        } finally { choices.edit().clear().commit() }
    }

    @Test fun problemCanBeClosedAndLeavesWithItsSection() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "problem.db", "riscontro.test.problem")
        try {
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                // A callback without a pending attempt explains itself on the real screen.
                runBlocking { app.reader.callback(null, false).join() }
                awaitText("Start signing in from this app")
                await("a close button") {
                    nodes().firstOrNull { it.contentDescription?.toString() == "Dismiss message" }?.parent
                        ?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
                }
                awaitGone("Start signing in from this app")
                vault.write(sample(park).snapshot)
                val reader = Reader(app, { vault })
                scenario.onActivity { activity ->
                    activity.setContent {
                        val screen by reader.state.collectAsState()
                        ReaderLanguage("en") {
                            Column(Modifier.safeDrawingPadding()) {
                                screen.problem?.let { ProblemBanner(it, reader::dismissProblem) }
                                if (screen.ready) Newspaper(reader, screen, 0) {}
                            }
                        }
                    }
                }
                awaitText(park.title)
                runBlocking { reader.refresh().join() }
                awaitText("Cannot reach the server")
                tap("Saved")
                awaitGone("Cannot reach the server")
            }
        } finally { vault.erase() }
    }

    @Test fun revokedSessionFoundByASearchSignsOut() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro
        val vault = Vault(app, "revoked.db", "riscontro.test.revoked")
        try {
            val session = sample(park).snapshot.session!!
            vault.write(sample(park).snapshot)
            val reader = Reader(app, { vault })
            runBlocking {
                reader.loadArchive().join()
                reader.rejected(session.copy(id = "earlier"), Failure(401, "session")).join()
                reader.rejected(session, Failure(429, "rate_limited")).join()
                assertEquals(session.id, reader.state.value.snapshot.session?.id)
                assertNull(reader.state.value.problem)
                reader.rejected(session, Failure(401, "session")).join()
            }
            assertNull(reader.state.value.snapshot.session)
            assertEquals(R.string.expired, reader.state.value.problem)
        } finally { vault.erase() }
    }

    @Test fun lockedStorageFitsANarrowScreenAtLargeType() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            var margin = 0f
            var width = 0
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                width = activity.resources.displayMetrics.widthPixels
                margin = width / 320f * 20
                activity.setContent {
                    CompositionLocalProvider(LocalDensity provides Density(width / 320f, 2f)) {
                        ReaderLanguage("de") {
                            activity.ReaderTheme {
                                Surface(Modifier.fillMaxSize()) {
                                    Column(Modifier.safeDrawingPadding()) {
                                        ProblemBanner(R.string.unlock_failed, null)
                                        LockedStorage(reader, false)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            fun inside(text: String) {
                val bounds = android.graphics.Rect().also { awaitText(text).getBoundsInScreen(it) }
                assertTrue("$text $bounds", bounds.left >= margin && bounds.right <= width - margin && bounds.height() > 0)
            }
            assertTrue(awaitText("Gespeicherte Daten lassen sich nicht").isHeading)
            capture("locked")
            for (button in listOf("Lokale Daten erneut öffnen", "Lokale Daten löschen und erneut anmelden")) {
                repeat(6) {
                    // One page at a time. A swipe can fling past the button.
                    if (find(button) == null) nodes().firstOrNull { it.isScrollable }
                        ?.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)
                    automation.waitForIdle(300, 3000)
                }
                inside(button)
            }
            capture("locked-end")
        }
    }

    @Test fun firstDownloadIsExplainedAndCanBeRetried() {
        val empty = sample().let { it.copy(snapshot = it.snapshot.copy(edition = null)) }
        val screen = mutableStateOf(empty.copy(foreground = true))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") { Column(Modifier.safeDrawingPadding()) { Newspaper(reader, screen.value, 0) {} } }
                }
            }
            awaitText("Downloading your edition")
            awaitText("available offline")
            assertNull(find("Retry edition download"))
            scenario.onActivity { screen.value = empty.copy(problem = R.string.offline) }
            awaitText("Retry edition download")
            assertNull(find("Downloading your edition"))
        }
    }

    @Test fun onlySignInFieldsOfferSavedCredentials() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        Column(Modifier.safeDrawingPadding()) {
                            Secret("", {}, R.string.token)
                            SignIn(reader, Screen(ready = true))
                        }
                    }
                }
            }
            tap("Password")
            awaitText("Username")
            scenario.onActivity { activity ->
                fun roots(view: android.view.View): List<androidx.compose.ui.node.RootForTest> =
                    listOfNotNull(view as? androidx.compose.ui.node.RootForTest) +
                        ((view as? android.view.ViewGroup)?.let { group -> (0 until group.childCount).flatMap { roots(group.getChildAt(it)) } }.orEmpty())
                fun fields(node: SemanticsNode): List<SemanticsNode> =
                    listOf(node).filter { SemanticsActions.SetText in it.config } + node.children.flatMap(::fields)
                val types = fields(roots(activity.window.decorView).single().semanticsOwner.rootSemanticsNode)
                    .map { it.config.getOrNull(SemanticsProperties.ContentType) }
                assertEquals(listOf(null, null, androidx.compose.ui.autofill.ContentType.Username,
                    androidx.compose.ui.autofill.ContentType.Password), types)
            }
        }
    }

    private val app get() = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as Riscontro

    private fun show(scenario: ActivityScenario<MainActivity>, content: @Composable () -> Unit) = scenario.onActivity { activity ->
        activity.setContent {
            ReaderLanguage("en") {
                activity.ReaderTheme {
                    Surface(Modifier.fillMaxSize()) { Column(Modifier.safeDrawingPadding()) { content() } }
                }
            }
        }
    }

    private fun bounds(text: String): android.graphics.Rect {
        var node = awaitText(text)
        while (!node.isClickable) node = node.parent ?: error("No row for $text")
        return android.graphics.Rect().also(node::getBoundsInScreen)
    }

    // Answers like the server. A handler returns null for the default reply or throws.
    private fun withReader(name: String, start: Snapshot, handle: (okhttp3.Request) -> Pair<Int, String>? = { null }, block: suspend (Reader, Vault) -> Unit) {
        val vault = Vault(app, "$name.db", "riscontro.test.$name")
        // The next sync starts with a GET. Return the last acknowledged profile
        // so a second batch of read cursors does not undo the first one.
        val remote = java.util.concurrent.atomic.AtomicReference(payload(Revision(1), start.profile.copy(initialized = true)))
        val http = okhttp3.OkHttpClient.Builder().addInterceptor { chain ->
            val request = chain.request()
            val (code, body) = handle(request) ?: (200 to when {
                request.method == "PUT" -> {
                    val sent = okio.Buffer().also { request.body!!.writeTo(it) }.readUtf8()
                    val update = json.decodeFromString<Revision>(sent)
                    val saved = update.copy(revision = update.revision + 1)
                    if (request.url.encodedPath.endsWith("/profile")) remote.set(saved)
                    json.encodeToString(Revision.serializer(), saved)
                }
                request.url.encodedPath.endsWith("/profile") ->
                    json.encodeToString(Revision.serializer(), remote.get())
                request.url.encodedPath.endsWith("/edition") -> json.encodeToString(Edition.serializer(), start.edition!!)
                else -> "{}"
            })
            okhttp3.Response.Builder().request(request).protocol(okhttp3.Protocol.HTTP_1_1)
                .code(code).message("Reply").header("ETag", "next").body(body.toResponseBody()).build()
        }.build()
        try {
            vault.write(start.copy(followSystem = false))
            val reader = Reader(app, { vault }, http)
            runBlocking {
                reader.loadArchive().join()
                block(reader, vault)
            }
        } finally { vault.erase() }
    }

    @Test fun wideListKeepsAReadableWidthInTheCentre() {
        val pixels = InstrumentationRegistry.getInstrumentation().targetContext.resources.displayMetrics.widthPixels
        val scale = pixels / 1280f
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) {
                CompositionLocalProvider(LocalDensity provides Density(scale, 1f)) { Newspaper(app.reader, sample(park), 0) {} }
            }
            val row = bounds(park.title)
            assertEquals(760 * scale, row.width().toFloat(), 2f)
            assertEquals((pixels - row.right).toFloat(), row.left.toFloat(), 2f)
            capture("wide")
        }
    }

    @Test fun everyListOffersSavingAndOnlyTodayHides() {
        val gone = park.copy(id = "gone", title = "The old bridge closes")
        val base = sample(park).snapshot
        val screen = Screen(base.copy(archived = listOf(gone), profile = base.profile.copy(saved = listOf(gone.id))), ready = true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { Newspaper(app.reader, screen, 0) {} }
            tap("⋯")
            awaitText("Save")
            tap("Hide for now")
            tap("Saved")
            awaitText(gone.title)
            tap("⋯")
            awaitText("Remove")
            assertNull(find("Hide for now"))
            tap("Remove")
            awaitText("Remove the only saved copy on this device?")
            tap("Close")
            tap("More")
            tap("Search offline")
            type("riverside park")
            tap("⋯")
            awaitText("Save")
            assertNull(find("Hide for now"))
        }
    }

    @Test fun launchIntentIsNotRepeatedWhenTheActivityIsRestored() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        fun problem() = app.reader.state.value.problem
        val callback = android.net.Uri.parse("riscontro://auth/callback?error=denied")
        val first = instrumentation.startActivitySync(android.content.Intent(android.content.Intent.ACTION_VIEW, callback, app, MainActivity::class.java)
            .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
        await("the sign-in reply") { problem() == R.string.login_here }
        app.reader.dismissProblem()
        val monitor = instrumentation.addMonitor(MainActivity::class.java.name, null, false)
        instrumentation.runOnMainSync {
            // After process death Android restores the activity with the original intent.
            first.intent.data = callback
            first.recreate()
        }
        val second = checkNotNull(instrumentation.waitForMonitorWithTimeout(monitor, 10_000))
        try {
            awaitText("Riscontro")
            Thread.sleep(1000)
            assertNull(problem())
        } finally {
            instrumentation.runOnMainSync { second.finish() }
            app.reader.dismissProblem()
        }
    }

    @Test fun progressDoesNotMoveThePage() {
        val base = sample(park)
        val screen = mutableStateOf(base)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            show(scenario) { ReaderPage(app.reader, screen.value, 0) {} }
            val before = bounds(park.title)
            scenario.onActivity { screen.value = base.copy(foreground = true) }
            automation.waitForIdle(300, 3000)
            assertEquals(before, bounds(park.title))
            scenario.onActivity { screen.value = base.copy(foreground = true, progress = 40) }
            awaitText("Cancel download · 40%")
            assertEquals(before, bounds(park.title))
            capture("progress")
            scenario.onActivity { screen.value = base }
            awaitGone("Cancel download")
            assertEquals(before, bounds(park.title))
        }
    }

    @Test fun savingDoesNotWaitForAReading() {
        val asked = java.util.concurrent.Semaphore(0)
        val release = java.util.concurrent.Semaphore(0)
        val reply = json.encodeToString(Synthesis.serializer(), Synthesis(listOf(Claim("answer", "Two paths are open.", listOf(source.id))), Budget(1, 10, 0)))
        withReader("reading", sample(park).snapshot, { request ->
            if (request.url.encodedPath.endsWith("/ask")) {
                asked.release()
                check(release.tryAcquire(20, java.util.concurrent.TimeUnit.SECONDS))
                200 to reply
            } else null
        }) { reader, vault ->
            fun ask() = reader.ask(park, "Which paths are open?", "").also {
                assertTrue(asked.tryAcquire(5, java.util.concurrent.TimeUnit.SECONDS))
            }
            val reading = ask()
            kotlinx.coroutines.withTimeout(3000) { reader.edit(Edit("saved", park.id, true)).join() }
            assertTrue(reader.state.value.generating)
            assertFalse(reader.state.value.foreground)
            // Only one AI request runs at a time.
            assertTrue(reader.askAcross("What changed?", "").isCompleted)
            release.release()
            reading.join()
            assertEquals("Two paths are open.", reader.state.value.answer!!.claims.single().text)
            assertEquals(1, vault.read().edition!!.budget.spent)
            assertEquals(listOf(park.id), vault.read().profile.saved)
            assertNull(reader.state.value.problem)

            val late = ask()
            kotlinx.coroutines.withTimeout(3000) { reader.logout().join() }
            release.release()
            late.join()
            assertNull(reader.state.value.snapshot.session)
            assertNull(reader.state.value.answer)
            assertNull(reader.state.value.problem)
        }
    }

    @Test fun signOutAsksToRevokeOnlyASessionThatMayStillExist() {
        withReader("signout", sample(park).snapshot, { 401 to """{"error":"session"}""" }) { reader, _ ->
            reader.logout().join()
            assertNull(reader.state.value.snapshot.session)
            assertNull(reader.state.value.problem)
        }
        withReader("signout", sample(park).snapshot, { throw java.io.IOException("offline") }) { reader, _ ->
            reader.logout().join()
            assertEquals(R.string.local_only, reader.state.value.problem)
        }
    }

    @Test fun choosingALanguageShowsTheDownload() {
        val downloading = java.util.concurrent.CountDownLatch(1)
        val release = java.util.concurrent.CountDownLatch(1)
        withReader("language", sample(park).snapshot, { request ->
            if (request.url.encodedPath.endsWith("/edition")) {
                downloading.countDown()
                check(release.await(20, java.util.concurrent.TimeUnit.SECONDS))
            }
            null
        }) { reader, _ ->
            val change = reader.edit(Edit("language", "es"))
            assertTrue(downloading.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertTrue(reader.state.value.foreground)
            assertNotNull(reader.state.value.progress)
            release.countDown()
            change.join()
            assertEquals("es", reader.state.value.snapshot.editionLanguage)
            assertTrue(reader.state.value.snapshot.edits.isEmpty())
            assertNull(reader.state.value.progress)
        }
    }

    @Test fun savingOfflineStaysQuietAndPending() {
        val attempts = java.util.concurrent.atomic.AtomicInteger()
        // Without an exception the server answers, but is in maintenance.
        for (failure in listOf(java.io.IOException("offline"), java.net.SocketTimeoutException(), null))
            withReader("offline", sample(park).snapshot.copy(notifications = true, quiet = QuietHours(false), lastRefresh = 1), {
                attempts.incrementAndGet()
                if (failure != null) throw failure
                503 to "<html>"
            }) { reader, _ ->
                val before = attempts.get()
                reader.edit(Edit("saved", park.id, true)).join()
                await("the background sync") { attempts.get() > before }
                assertFalse(reader.flushEdits())
                assertFalse(reader.background())
                assertNull(reader.state.value.problem)
                assertEquals(1, reader.state.value.snapshot.edits.size)
            }
    }

    class HeldDigest(context: android.content.Context, params: androidx.work.WorkerParameters) : androidx.work.Worker(context, params) {
        override fun doWork(): Result {
            release.await(30, java.util.concurrent.TimeUnit.SECONDS)
            return Result.success()
        }
        companion object { val release = java.util.concurrent.CountDownLatch(1) }
    }

    @Test fun waitingDigestFollowsNewQuietHoursAndEndsAtSignOut() {
        val work = androidx.work.WorkManager.getInstance(app)
        fun waiting() = work.getWorkInfosForUniqueWork("morning-digest").get().filterNot { it.state.isFinished }
        val hour = java.time.LocalTime.now().hour
        val quiet = QuietHours(true, hour, (hour + 2) % 24)
        work.cancelUniqueWork("morning-digest").result.get()
        withReader("digest", sample(park).snapshot.copy(notifications = true, quiet = quiet)) { reader, _ ->
            assertTrue(reader.background())
            val first = waiting().single()
            reader.quiet(quiet.copy(end = (hour + 4) % 24)).join()
            val moved = waiting().single()
            assertEquals(2 * 3600_000.0, (moved.initialDelayMillis - first.initialDelayMillis).toDouble(), 60_000.0)

            // The digest that is running now meets quiet hours again.
            work.enqueueUniqueWork("morning-digest", androidx.work.ExistingWorkPolicy.REPLACE,
                androidx.work.OneTimeWorkRequestBuilder<HeldDigest>().build()).result.get()
            await("a running digest") { waiting().singleOrNull()?.state == androidx.work.WorkInfo.State.RUNNING }
            repeat(2) { assertTrue(reader.background()) }
            assertEquals(2, waiting().size)
            HeldDigest.release.countDown()
            await("the next digest") { waiting().singleOrNull()?.state == androidx.work.WorkInfo.State.ENQUEUED }
            assertTrue(waiting().single().initialDelayMillis > 2 * 3600_000L)

            reader.logout().join()
            assertTrue(waiting().isEmpty())
        }
    }

    @Test fun settingsSearchFindsEveryControlAndTheAccountShowsTheVersion() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent { ReaderLanguage("en") { ReaderSettings(app.reader, sample(park), true, {}) {} } }
            }
            for ((query, section) in listOf("Keep articles" to "Coverage and order", "Clear reading history" to "Coverage and order",
                "Corrections only" to "Follow-up notifications", "Estimate local storage" to "Account")) {
                type(query)
                awaitText(section)
                await("only $section") { listOf("Reading language", "Appearance", "AI allowance").none { find(it) != null } }
            }
            tap("Account")
            val installed = app.packageManager.getPackageInfo(app.packageName, 0)
            awaitText("Version ${installed.versionName} (")
            awaitText("Estimate local storage")
            type("AI allowance")
            tap("AI requests today")
            awaitText("Daily requests")
            assertNull(find("Estimate local storage"))
        }
    }

    @Test fun leavingAnArticleKeepsTheLastPlace() {
        val paragraphs = (0..20).map { Claim("overview", "Stage $it. " +
            "The park reopens to the public today. Work continues on the eastern bank. ".repeat(3), listOf(source.id)) }
        val base = sample(park).snapshot
        withReader("place", base.copy(profile = base.profile.copy(paused = false))) { reader, _ ->
            val answer = Answer(park.id, 1, "en", "Details", paragraphs, article = true, receipt = java.util.UUID.randomUUID().toString())
            val open = mutableStateOf(true)
            fun place() = reader.state.value.snapshot.checkpoints[park.id]
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                show(scenario) {
                    val state by reader.state.collectAsState()
                    if (open.value) Detail(reader, state.copy(answer = answer), park, false, null, {}, {}, open = {})
                }
                awaitText("Stage 0.")
                await("the first saved place") { place() != null }
                val first = place()!!
                swipe(true)
                Thread.sleep(1600)
                scenario.onActivity { open.value = false }
                await("the last place") { place()!!.paragraph > first.paragraph }
                assertTrue("saved on leaving, not by the timer", place()!!.at - first.at < 3000)
            }
        }
    }

    @Test fun aPlaceIsWrittenWithTheNextSaveOrOnLeaving() {
        val puts = java.util.concurrent.atomic.AtomicInteger()
        val other = park.copy(id = "other", title = "The harbour opens")
        val base = sample(park, other).snapshot
        withReader("held", base.copy(profile = base.profile.copy(paused = false), lastRefresh = System.currentTimeMillis()), { request ->
            if (request.method == "PUT") puts.incrementAndGet()
            null
        }) { reader, vault ->
            fun point() = Checkpoint(System.currentTimeMillis(), 1, 2, 0)
            fun places(snapshot: Snapshot) = snapshot.checkpoints.keys
            val session = base.session!!.id
            reader.resume().join()
            reader.saveCheckpoint(session, park, point()).join()
            assertEquals(setOf(park.id), places(reader.state.value.snapshot))
            assertTrue(places(vault.read()).isEmpty())
            reader.edit(Edit("saved", park.id, true)).join()
            assertEquals(setOf(park.id), places(vault.read()))
            await("the first sync") { reader.state.value.snapshot.edits.isEmpty() }

            reader.saveCheckpoint(session, other, point()).join()
            assertEquals(setOf(park.id), places(vault.read()))
            val before = puts.get()
            reader.leave()
            await("the last place in the vault") { places(vault.read()) == setOf(park.id, other.id) }
            await("the last place on the server") { puts.get() > before }
            // The article can report its place after the app has left the screen.
            val late = point().copy(item = 5)
            reader.saveCheckpoint(session, other, late).join()
            assertEquals(late, vault.read().checkpoints[other.id])

            reader.resume().join()
            await("the late sync") { reader.state.value.snapshot.edits.isEmpty() }
            reader.saveCheckpoint(session, park, point()).join()
            val sent = puts.get()
            reader.logout().join()
            assertEquals(sent + 1, puts.get())
            reader.leave()
            Thread.sleep(500)
            assertNull(vault.read().session)
            assertTrue(places(vault.read()).isEmpty())
        }
    }

    @Test fun signingOutDoesNotWaitForAServerThatDoesNotAnswer() {
        val base = sample(park).snapshot
        withReader("stuck", base.copy(profile = base.profile.copy(paused = false)), { request ->
            if (request.url.encodedPath.endsWith("/profile")) Thread.sleep(20_000)
            null
        }) { reader, vault ->
            reader.resume().join()
            reader.saveCheckpoint(base.session!!.id, park, Checkpoint(System.currentTimeMillis(), 1, 2, 0)).join()
            kotlinx.coroutines.withTimeout(8000) { reader.logout().join() }
            assertNull(reader.state.value.snapshot.session)
            assertNull(vault.read().session)
        }
    }

    @Test fun skippingAnEventLowersItsInterest() {
        val today = java.time.LocalDate.now().toString()
        val event = (0..1).map { park.copy(id = "event$it", title = "Harbour talks, day $it", date = today, topic = "Transport",
            episode = Episode("harbour", "step$it", it), sources = listOf(source.copy(id = "e$it", title = "Harbour talks, day $it", date = today, origin = "e$it"))) }
        val others = (0..12).map { park.copy(id = "other$it", title = "Report number $it", date = today, topic = "Topic $it",
            sources = listOf(source.copy(id = "o$it", title = "Report number $it", date = today, origin = "o$it"))) }
        val base = sample(*(event + others).toTypedArray()).snapshot
        withReader("skips", base.copy(profile = base.profile.copy(paused = false))) { reader, _ ->
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                show(scenario) {
                    val state by reader.state.collectAsState()
                    if (state.ready) Newspaper(reader, state, 0) {}
                }
                // On a tall phone all five headlines can stay in view. Use
                // the full feed so the first event can genuinely scroll away.
                awaitText("Harbour talks")
                if (find("Show all stories") == null) swipe(true)
                tap("Show all stories")
                awaitGone("Show all stories")
                swipe(false)
                awaitText("Harbour talks")
                Thread.sleep(3500)
                repeat(3) { if (find("Harbour talks") != null) swipe(true) }
                awaitGone("Harbour talks")
                Thread.sleep(500)
                tap("Report number")
                await("a lower interest") { (reader.state.value.snapshot.interest[event[0].interestKey()]?.score ?: 0.0) < 0 }
            }
        }
    }

    private fun keepsScreenOn(scenario: ActivityScenario<MainActivity>): Boolean {
        var result = false
        fun any(view: android.view.View): Boolean = view.keepScreenOn ||
            view is android.view.ViewGroup && (0 until view.childCount).any { any(view.getChildAt(it)) }
        scenario.onActivity { result = any(it.window.decorView) }
        return result
    }

    @Test fun narrationKeepsItsSpeedItsPlaceAndTheScreen() {
        app.listeningPreferences().edit().clear().commit()
        val long = park.copy(summary = "Riverside paths have reopened after months of careful work by the city gardeners. ".repeat(12))
        val visible = mutableStateOf(true)
        fun passage() = awaitText("Passage ").text.toString().substringAfter("Passage ").substringBefore(" /").toInt()
        fun speed(label: String) {
            tap("Queue and transcript")
            tap(label)
            tap("Close")
        }
        try {
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                show(scenario) { Listen(listOf(long), "en", true) }
                speed("1.5×")
                scenario.recreate()
                show(scenario) { if (visible.value) Listen(listOf(long), "en", true) }
                awaitText("· 1.5×")
                assertFalse(keepsScreenOn(scenario))
                tap("Listen to briefing")
                awaitText("Pause")
                await("the second passage") { passage() > 1 }
                assertTrue(keepsScreenOn(scenario))
                tap("Pause")
                awaitText("Resume")
                assertFalse(keepsScreenOn(scenario))
                val paused = passage()
                speed("1.25×")
                awaitText("· 1.25×")
                assertEquals(paused, passage())
                tap("Resume")
                awaitText("Pause")
                assertTrue(passage() >= paused)
                assertTrue(keepsScreenOn(scenario))
                capture("listening")
                scenario.onActivity { visible.value = false }
                awaitGone("Pause")
                assertFalse(keepsScreenOn(scenario))
            }
            withReader("listening", sample(park).snapshot) { reader, _ ->
                assertFalse(app.listeningPreferences().all.isEmpty())
                reader.logout().join()
                assertTrue(app.listeningPreferences().all.isEmpty())
            }
        } finally { app.listeningPreferences().edit().clear().commit() }
    }

    @Test fun readingToolsStayWhenTheyScrollOutOfView() {
        val report = source
        fun answer(text: String) = Answer(park.id, park.version, "en", "Read",
            listOf(Claim("paragraph", text, listOf(report.id)), Claim("paragraph", "The bridge stays closed.", listOf(report.id))), article = true)
        val current = mutableStateOf(answer("The park has reopened."))
        lateinit var list: androidx.compose.foundation.lazy.LazyListState
        lateinit var scope: kotlinx.coroutines.CoroutineScope
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            val notes = mutableStateMapOf<String, String>()
            show(scenario) {
                list = androidx.compose.foundation.lazy.rememberLazyListState()
                scope = rememberCoroutineScope()
                val density = LocalDensity.current
                CompositionLocalProvider(LocalDensity provides Density(density.density, 2f)) {
                    androidx.compose.foundation.lazy.LazyColumn(state = list) {
                        item(key = "reading") {
                            Exploration(park, current.value, mapOf(report.id to report), true, false, "", {}, {}, drafts = notes) { _, _, _ -> }
                        }
                        items(60) { androidx.compose.material3.Text("Row $it") }
                    }
                }
            }
            fun scroll(index: Int, offset: Int = 0) = scenario.onActivity { scope.launch { list.scrollToItem(index, offset) } }
            fun away() { scroll(60); awaitText("Row 59"); awaitGone("The bridge stays closed.") }
            tap("Sources · ")
            tap("Reading tools")
            tap("Mark · 2")
            type("bridge")
            awaitText("1/2")
            away()
            scroll(0)
            awaitText("Unmark · 2")
            awaitText("1/2")
            capture("tools")
            away()
            scenario.onActivity { current.value = answer("The park closes again.") }
            scroll(0)
            awaitText("The park closes again.")
            assertNull(find("Mark · "))
            assertNull(find("Unmark · "))
        }
    }

    @Test fun watchOptionsNameCountriesAndPickADate() {
        val start = sample(park).snapshot.let { it.copy(profile = it.profile.copy(watch = listOf("Senate"))) }
        withReader("watch", start) { reader, _ ->
            ActivityScenario.launch(MainActivity::class.java).use { scenario ->
                scenario.onActivity { activity ->
                    activity.setContent {
                        ReaderLanguage("de") {
                            val density = LocalDensity.current
                            val pixels = activity.resources.displayMetrics.widthPixels
                            CompositionLocalProvider(LocalDensity provides Density(pixels / 320f, density.fontScale)) {
                                Surface { Column(Modifier.safeDrawingPadding()) { WatchControls(reader, Screen(start, ready = true)) } }
                            }
                        }
                    }
                }
                val texts = app.createConfigurationContext(android.content.res.Configuration(app.resources.configuration)
                    .apply { setLocale(java.util.Locale.GERMAN) })
                tap("1/30")
                tap("Optionen")
                val width = app.resources.displayMetrics.widthPixels
                for (label in listOf("Alle Länder", "Spanien", "Italien")) bounds(label).let { assertTrue(label, it.left > 0 && it.right < width) }
                capture("watch")
                tap("Italien")
                tap(texts.getString(R.string.watch_resume))
                awaitText("Datum auswählen")
                capture("calendar")
                // Two months ahead is always in the future. The calendar scrolls to each month.
                val day = java.time.LocalDate.now(java.time.ZoneOffset.UTC).plusMonths(2).withDayOfMonth(15)
                val label = day.format(java.time.format.DateTimeFormatter.ofPattern("d. MMMM yyyy", java.util.Locale.GERMAN))
                await(label) {
                    if (find(label) == null) {
                        tapDescribed("nächsten Monat")
                        Thread.sleep(800)
                    }
                    find(label) != null
                }
                automation.waitForIdle(400, 5000)
                tap(label)
                await("a chosen date") { enabled("OK") }
                tap("OK")
                awaitText("15.")
                tap("Speichern")
                await("the saved rule") { reader.state.value.snapshot.profile.watchRules["Senate"]?.resume == day.toString() }
                assertEquals("IT", reader.state.value.snapshot.profile.watchRules["Senate"]?.country)
            }
        }
    }

    private fun tapDescribed(label: String) = await("a control named $label") {
        nodes().firstOrNull { node -> node.isClickable && nodes(node).any { it.contentDescription?.contains(label) == true } }
            ?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true
    }

    // One document, as a file picker returns it. Everything else is not needed.
    private class Document(val file: java.io.File) : android.content.ContentProvider() {
        var broken = false
        override fun onCreate() = true
        override fun query(uri: android.net.Uri, columns: Array<String>?, where: String?, values: Array<String>?, order: String?) =
            android.database.MatrixCursor(arrayOf(android.provider.OpenableColumns.SIZE)).apply { addRow(arrayOf(file.length())) }
        override fun openFile(uri: android.net.Uri, mode: String): ParcelFileDescriptor {
            if (broken) throw java.io.FileNotFoundException("storage full")
            return ParcelFileDescriptor.open(file, ParcelFileDescriptor.parseMode(mode))
        }
        override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
            if (method == "android:deleteDocument") file.delete()
            return Bundle()
        }
        override fun getType(uri: android.net.Uri) = "text/html"
        override fun insert(uri: android.net.Uri, values: android.content.ContentValues?) = null
        override fun delete(uri: android.net.Uri, where: String?, values: Array<String>?) = 0
        override fun update(uri: android.net.Uri, new: android.content.ContentValues?, where: String?, values: Array<String>?) = 0
    }

    @Test fun failedExportRemovesOnlyTheFileItCreated() {
        val file = java.io.File(app.cacheDir, "export-test.html")
        val document = Document(file)
        val host = object : android.app.Application() {
            init { attachBaseContext(app) }
            private val resolver = android.content.ContentResolver.wrap(document)
            override fun getContentResolver() = resolver
        }
        val uri = android.net.Uri.parse("content://export.test/document/one")
        val start = sample(park).snapshot.let { it.copy(profile = it.profile.copy(saved = listOf(park.id))) }
        val session = start.session!!
        val vault = Vault(app, "export.db", "riscontro.test.export")
        try {
            vault.write(start)
            val reader = Reader(host, { vault })
            fun export(version: Int): Boolean {
                var result = false
                runBlocking {
                    reader.loadArchive().join()
                    reader.exportSaved(ExportRequest(session, mapOf(park.id to version), "en"), uri) { result = it }.join()
                }
                return result
            }
            file.writeText("")
            assertFalse(export(park.version + 1))
            assertFalse(file.exists())
            file.writeText("")
            document.broken = true
            assertFalse(export(park.version))
            assertFalse(file.exists())
            // The picker can return an earlier export.
            file.writeText("earlier")
            assertFalse(export(park.version))
            runBlocking { reader.discardExport(uri).join() }
            assertEquals("earlier", file.readText())
            document.broken = false
            assertTrue(export(park.version))
            assertTrue(file.readText().trimEnd().endsWith("</html>"))
            file.writeText("")
            runBlocking { reader.discardExport(uri).join() }
            assertFalse(file.exists())
        } finally { vault.erase(); file.delete() }
    }
}
