package io.theficos.riscontro

import org.junit.Assert.assertEquals
import org.junit.Test

class AudioToolsTest {
    @Test fun preferredVoiceMustStillExistInTheInstalledGroup() {
        val first = AudioVoice("first", "it-IT", 100)
        val second = AudioVoice("second", "it-CH", 200)
        val available = listOf(first, second)
        assertEquals(first, available.choose("first"))
        assertEquals(second, available.choose(null))
        assertEquals(second, available.choose("removed"))
        assertEquals(second, listOf(second).choose("first"))
    }

    @Test fun activePassageIsIncludedAndStopAfterLimitsTheEstimate() {
        val items = listOf(Segment("it", "prima"), Segment("it", "ora ".repeat(150)),
            Segment("en", "next ".repeat(75), 1))
        assertEquals("1:00", audioTime(playbackQueue(items, 1, true).drop(1), 1f))
        assertEquals("1:30", audioTime(playbackQueue(items, 1, false).drop(1), 1f))
        assertEquals("0:45", audioTime(items.drop(1), 2f))
        assertEquals("0:00", audioTime(emptyList(), 1f))
    }
}
