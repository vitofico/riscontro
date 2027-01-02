package io.theficos.riscontro

import android.graphics.Bitmap
import android.view.WindowInsets
import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.time.LocalDate
import org.junit.Test

/** Only for a disposable emulator. Render the native reader with fictional reports. */
class ListingScreenshots {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val ui get() = instrumentation.uiAutomation

    private fun find(label: String, node: AccessibilityNodeInfo? = ui.rootInActiveWindow): AccessibilityNodeInfo? {
        node ?: return null
        if (node.text?.contains(label) == true) return node
        return (0 until node.childCount).firstNotNullOfOrNull { find(label, node.getChild(it)) }
    }

    private fun tap(label: String) {
        ui.waitForIdle(500, 5000)
        repeat(50) {
            val node = generateSequence(find(label)) { it.parent }.firstOrNull { it.isClickable }
            if (node != null && node.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return
            Thread.sleep(100)
        }
        error("Cannot open $label")
    }

    private fun awaitLabel(label: String) {
        check((1..100).any {
            Thread.sleep(100)
            find(label) != null
        }) { "Missing $label" }
        ui.waitForIdle(500, 5000)
    }

    private fun capture(index: Int, label: String) {
        awaitLabel(label)
        val context = instrumentation.targetContext
        check(ui.rootInActiveWindow?.packageName == context.packageName)
        val frame = ui.takeScreenshot()
        val content = Bitmap.createBitmap(frame, 0, top, frame.width, frame.height - top - bottom)
        File(context.cacheDir, "$index.png").outputStream().use {
            check(content.compress(Bitmap.CompressFormat.PNG, 100, it))
        }
    }

    private var top = 0
    private var bottom = 0

    @Test fun reader() {
        val date = LocalDate.now().toString()
        fun story(id: String, outlet: String, title: String, summary: String, topic: String): Story {
            val report = Source(id, outlet, "en", title, date, "https://${outlet.lowercase().replace(" ", "")}.example/$id",
                text = summary, origin = outlet)
            return Story(id, 1, title, date, topic, "ES", listOf(report), summary, tags = listOf("River"))
        }
        val bridge = story("bridge", "City Ledger", "River floods close the old bridge",
            "The crossing will stay closed until engineers inspect its foundations on Monday.", "Transport")
        val second = Source("river", "Diario Central", "es", "El río obliga a cerrar el puente viejo",
            date, "https://diario.example/river", "El puente sigue cerrado. Los peatones pueden usar la pasarela norte.", "Diario Central")
        val reprint = bridge.sources.single().copy(id = "wire", outlet = "Town Post",
            title = "Flood closes bridge to traffic", url = "https://post.example/bridge", text = "")
        val evidence = FactCheck("unknown", bridge.title, revision = 2, gap = "partial", checked_at = date,
            reason = "Two papers share one report. Neither source gives a reopening date.")
        val lead = bridge.copy(sources = bridge.sources + second + reprint,
            insight = Insight("policy", evidence), claims = listOf(
            Claim("agreement", "Both accounts confirm the closure.", listOf("bridge", "river")),
            Claim("emphasis", "Diario Central points pedestrians to the north footbridge.", listOf("river"))))
        val stories = listOf(lead,
            story("bus", "Transit News", "Buses switch to the east bank",
                "Three bus routes will use the east bank until the old bridge reopens.", "Transport"),
            story("park", "River Gazette", "Riverside park closes after heavy rain",
                "After a night of rain, the river flooded the lower paths in the park.", "Environment"),
            story("rail", "Morning Post", "Night trains return to the coast",
                "Three trains a week will link the capital to the coast from March.", "Rail"))
        val plan = EditorialEdition(date, stories.map { EditorialItem(it.id, listOf(it.id)) }, listOf(
            EditorialConnection("bridge", "bus", "Bus diversion",
                "The bridge closure has sent three bus routes to the east bank.", "bridge", "bus"),
            EditorialConnection("bridge", "park", "Flooding",
                "The same rise in water levels closed the bridge and flooded the park.", "bridge", "park")))
        val screen = Screen(Snapshot(
            session = Session("https://news.example", "fixture", "reader", "Alex", Long.MAX_VALUE),
            profile = Profile(language = "en", paused = true, saved = listOf("rail")),
            editionLanguage = "en", lastRefresh = System.currentTimeMillis(),
            edition = Edition(stories, Budget(0, 10, 0), route = "mock", live = true, managed = true, editorial = plan)
        ), ready = true)
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                val reader = (activity.application as Riscontro).reader
                activity.setContent {
                    ReaderLanguage("en") {
                        activity.ReaderTheme {
                            Surface(Modifier.fillMaxSize()) { ReaderPage(reader, screen, 0) {} }
                        }
                    }
                }
            }
            scenario.onActivity { activity ->
                val bars = activity.windowManager.currentWindowMetrics.windowInsets
                    .getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                top = bars.top
                bottom = bars.bottom
            }
            capture(1, lead.title)
            tap(lead.title)
            awaitLabel("Sources · 3")
            tap("Partial evidence")
            capture(5, "Two papers share")
            ui.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            Thread.sleep(700)
            tap("Sources · 3")
            capture(4, second.title)
            ui.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            Thread.sleep(700)
            ui.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            Thread.sleep(700)
            tap("Explore")
            capture(2, "Bus diversion")
            tap("Bus diversion")
            capture(3, "The bridge closure")
        }
    }
}
