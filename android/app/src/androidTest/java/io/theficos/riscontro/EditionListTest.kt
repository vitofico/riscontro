package io.theficos.riscontro

import android.os.ParcelFileDescriptor
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.Job
import org.junit.Assert.assertEquals
import org.junit.Test

class EditionListTest {
    @Test fun onlyPullingFromTopRefreshesAndPendingRefreshDoesNotRepeat() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val automation = instrumentation.uiAutomation
        val calls = AtomicInteger()
        val pending = Job()
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("it") {
                        EditionList(rememberLazyListState(12), "Oggi", false, {
                            calls.incrementAndGet()
                            pending
                        }) {
                            items(50) { Text("Story $it", Modifier.height(160.dp)) }
                        }
                    }
                }
            }
            automation.waitForIdle(1000, 5000)
            val bounds = instrumentation.targetContext.resources.displayMetrics
            fun pull() {
                val x = bounds.widthPixels / 2
                val h = bounds.heightPixels
                val command = "input swipe $x ${h / 5} $x ${h * 4 / 5} 550"
                ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes() }
                Thread.sleep(1100)
                instrumentation.waitForIdleSync()
            }
            pull()
            assertEquals(0, calls.get())
            repeat(8) { if (calls.get() == 0) pull() }
            assertEquals(1, calls.get())
            pull()
            assertEquals(1, calls.get())
            pending.complete()
            Thread.sleep(1200)
            pull()
            assertEquals(2, calls.get())
        }
    }
}
