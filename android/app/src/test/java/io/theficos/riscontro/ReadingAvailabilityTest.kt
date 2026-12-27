package io.theficos.riscontro

import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

class ReadingAvailabilityTest {
    @Test fun markingReadDoesNotBlockTheReader() {
        assertFalse(arrayOf(Edit("read", "a")).needsForeground())
        assertTrue(arrayOf(Edit("read", "a"), Edit("language", "es")).needsForeground())
    }

    @Test fun oneTapWhileSyncingReservesUntilCompletion() {
        val ui = MutableStateFlow(Screen(ready = true))
        val queued = Job()
        assertFalse(ui.value.busy)
        assertSame(queued, ui.startGeneration { queued })
        assertTrue(ui.value.busy)
        assertTrue(ui.startGeneration { error("duplicate request") }.isCompleted)
        ui.value = ui.value.copy(foreground = true)
        ui.value = ui.value.copy(foreground = false)
        assertTrue(ui.value.busy)
        queued.complete()
        assertFalse(ui.value.busy)
        val retry = Job()
        ui.startGeneration { retry }
        retry.cancel()
        assertFalse(ui.value.busy)
    }

    @Test fun generationCannotOverrideOtherForegroundWork() {
        val ui = MutableStateFlow(Screen(foreground = true))
        ui.startGeneration { error("busy") }
        assertFalse(ui.value.generating)
        assertTrue(ui.value.busy)
    }
}
