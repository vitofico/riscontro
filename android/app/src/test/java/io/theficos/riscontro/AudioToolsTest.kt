package io.theficos.riscontro

import org.junit.Assert.*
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

    @Test fun listeningChoiceSurvivesStorageAndMissingEngines() {
        val choice = ListeningChoice(1.5f, "org.example.speech", mapOf("it" to "Alba"))
        assertEquals(choice, listeningChoice(choice.encode(), setOf("org.example.speech")))
        assertEquals(ListeningChoice(1.5f), listeningChoice(choice.encode(), setOf("org.example.other")))
        assertEquals(1f, listeningChoice(choice.copy(rate = 9f).encode(), setOf("org.example.speech")).rate)
        for (saved in listOf(null, "", "[]")) assertEquals(ListeningChoice(), listeningChoice(saved, emptySet()))
        // A voice removed later leaves the best remaining one.
        val left = listOf(AudioVoice("Bruno", "it-IT", 1), AudioVoice("Carla", "it-IT", 3))
        assertEquals("Carla", left.choose(choice.voices["it"]).name)
    }

    @Test fun settingsPagesAreTriedInOrder() {
        val tried = mutableListOf<String>()
        fun open(page: String, available: String?) { tried += page; check(page == available) }
        assertTrue(openFirst(listOf("speech", "voices", "accessibility")) { open(it, "voices") })
        assertEquals(listOf("speech", "voices"), tried)
        assertFalse(openFirst(listOf("speech", "voices", "accessibility")) { open(it, null) })
    }
}
