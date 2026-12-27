package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class ListeningTest {
    @Test fun shorterRetryStartsAtFailure() {
        val base = listOf(Segment("en","a ".repeat(70),1),Segment("en","word ".repeat(28),2))
        val retry = retryPassages(base,1)
        assertSame(base.first(),retry.first())
        assertTrue(retry.size > 2)
        assertEquals(2,retry[1].story)
        assertTrue(retry.drop(1).all { it.text.length <= 80 })
    }
    @Test fun reconnectWaitsForDeliberatePlay() {
        var stops=0
        val playback=SpeechRun()
        val run=playback.generation
        val audio=SpeechInterruption { stops++; playback.cancel() }
        assertTrue(privateOutput(android.media.AudioDeviceInfo.TYPE_BLUETOOTH_A2DP))
        assertTrue(privateOutput(android.media.AudioDeviceInfo.TYPE_WIRED_HEADPHONES))
        assertFalse(privateOutput(android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER))
        audio.disconnected()
        audio.focus(-1)
        audio.focus(1)
        assertEquals(1,stops)
        assertFalse(playback.accepts(run))
    }
    @Test fun syntheticStartupAndFirstUtteranceUseSeparateClocks() {
        assertEquals(220L to 30L, speechLatency(100,320,350))
        assertEquals(20L to 230L, speechLatency(100,120,350))
    }

    @Test fun shorterRetryRetainsWordsAndStory() {
        val segment = Segment("en", "spring ".repeat(42).trim(), 3)
        val short = listeningPassages(listOf(segment), 80)
        assertTrue(short.all { it.story == 3 && it.text.length <= 80 })
        assertEquals(segment.text, short.joinToString(" ") { it.text.trim() })
    }

    @Test fun passagesStayWithinTheirStoryAndSpeedChangesEstimate() {
        val segments = listeningPassages(listOf(
            Segment("en", "One. Two! Three?", 1),
            Segment("it", "Altro.", 4)
        ))
        assertEquals(listOf("One.", "Two!", "Three?", "Altro."), segments.map { it.text })
        assertEquals(listOf(1,1,1,4), segments.map { it.story })
        assertEquals(segments.take(3), playbackQueue(segments, 1, true))
        assertEquals(segments, playbackQueue(segments, 1, false))
        assertEquals(segments, playbackQueue(segments, 3, true))
        val minute = listOf(Segment("en", "word ".repeat(150)))
        assertEquals(2, listeningMinutes(minute, .75f))
        assertEquals(1, listeningMinutes(minute, 1f))
        assertEquals(1, listeningMinutes(minute + minute, 2f))
    }

    @Test fun extendedListeningOnlyIncludesPublicCitedMaterial() {
        val source = Source("r", "Outlet", "en", "Headline", "2026-03-07")
        val story = Story("id", 1, "Headline", source.date, "News", "IT", listOf(source),
            claims = listOf(Claim("overview", "Summary", listOf("r")),
                Claim("answer", "Private", listOf("r")),
                Claim("uncertain", "Unverified", listOf("missing")),
                Claim("correction", "Revised", listOf("r"))))
        val labels = mapOf("answer" to "Answer", "uncertain" to "Uncertain", "correction" to "Correction")
        val speech = narration(listOf(story), "en", extraLabels = labels).single().text
        assertTrue(speech.contains("Correction. Revised"))
        assertFalse(speech.contains("Private"))
        assertFalse(speech.contains("Unverified"))
        assertFalse(narration(listOf(story), "en").single().text.contains("Revised"))
    }
}
