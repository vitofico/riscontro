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
    @Test fun frameAllocationsWhileFlinging() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val automation = instrumentation.uiAutomation
        val samples=LongArray(180)
        var count=0
        var last=0L
        val exposure=Exposure()
        val list=androidx.compose.foundation.lazy.LazyListState()
        val callback=object:android.view.Choreographer.FrameCallback {
            override fun doFrame(frameTimeNanos:Long) {
                val now=android.os.Debug.getRuntimeStat("art.gc.bytes-allocated")?.toLongOrNull() ?: return
                if (last!=0L && list.isScrollInProgress && count<samples.size) samples[count++]=now-last
                last=now
                if(count<samples.size) android.view.Choreographer.getInstance().postFrameCallback(this)
            }
        }
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                activity.setContent {
                    ReaderLanguage("en") {
                        EditionList(list,"Edition",false,{ Job() },exposure) {
                            items(2000,key={"story"+it}) { Text("Story $it",Modifier.height(90.dp)) }
                        }
                    }
                }
            }
            automation.waitForIdle(500,5000)
            scenario.onActivity { android.view.Choreographer.getInstance().postFrameCallback(callback) }
            try {
                val bounds=instrumentation.targetContext.resources.displayMetrics
                val x=bounds.widthPixels/2
                val h=bounds.heightPixels
                repeat(3) {
                    val command="input swipe $x "+(h*4/5)+" $x "+(h/5)+" 240"
                    ParcelFileDescriptor.AutoCloseInputStream(automation.executeShellCommand(command)).use { it.readBytes() }
                    Thread.sleep(450)
                }
            } finally {
                scenario.onActivity { android.view.Choreographer.getInstance().removeFrameCallback(callback) }
            }
            org.junit.Assert.assertTrue(list.firstVisibleItemIndex>0)
            org.junit.Assert.assertTrue(count>=3)
            val sorted=samples.take(count).sorted()
            android.util.Log.i("RiscontroBench","scroll_frames=$count allocated_p95="+sorted[(count-1)*95/100])
        }
    }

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
                automation.waitForIdle(200, 3000)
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
