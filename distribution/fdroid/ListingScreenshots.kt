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

    private fun capture(index: Int, label: String) {
        check((1..100).any {
            Thread.sleep(100)
            find(label) != null
        }) { "Missing $label" }
        ui.waitForIdle(500, 5000)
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
        fun story(id: String, topic: String, title: String, summary: String, tag: String): Story {
            val report = Source(id, "The City Ledger", "en", title, date, "https://ledger.example/$id",
                text = summary, origin = "City Ledger")
            return Story(id, 1, title, date, topic, "ES", listOf(report), summary, tags = listOf(tag))
        }
        val rent = story("rent", "Housing", "Spanish lower house backs new cap on rent increases",
            "The bill would limit rent increases to 3% on renewed leases. The Senate will debate it in February.", "Rent")
        val second = Source("vote", "Diario Central", "es", "El Congreso aprueba un nuevo límite al alquiler",
            date, "https://diario.example/vote", "La medida afecta a las renovaciones, pero no a los contratos nuevos.", "Diario Central")
        val lead = rent.copy(sources = rent.sources + second, claims = listOf(
            Claim("agreement", "Both reports say the cap applies to renewed leases.", listOf("rent", "vote")),
            Claim("emphasis", "Diario Central notes that new leases are excluded.", listOf("vote"))))
        val stories = listOf(lead,
            story("rail", "Transport", "Night trains return to the coast",
                "Three trains a week will link the capital to the coast from March.", "Rail"),
            story("homes", "Housing", "Empty offices to become student flats",
                "The first 80 homes are due to open in autumn.", "Rent"),
            story("fare", "Transport", "One pass for buses and regional trains",
                "The monthly ticket covers six regions.", "Rail"),
            story("solar", "Energy", "Public libraries share rooftop solar power",
                "Twelve branches will share the electricity they produce.", "Solar"))
        val screen = Screen(Snapshot(
            session = Session("https://news.example", "fixture", "reader", "Alex", Long.MAX_VALUE),
            profile = Profile(language = "en", paused = true, saved = listOf("rent", "rail")),
            editionLanguage = "en", lastRefresh = System.currentTimeMillis(),
            edition = Edition(stories, Budget(0, 10, 0), route = "mock")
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
            tap("Sources")
            capture(2, second.title)
            ui.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            Thread.sleep(700)
            ui.performGlobalAction(android.accessibilityservice.AccessibilityService.GLOBAL_ACTION_BACK)
            Thread.sleep(700)
            tap("Explore")
            capture(3, "Explore topics")
            tap("Briefing")
            capture(4, "Listen to briefing")
        }
    }
}
