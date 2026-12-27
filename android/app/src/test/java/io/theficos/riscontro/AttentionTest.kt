package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class AttentionTest {
    @Test fun thresholdJitterPreservesDwellUntilFocusIsLost() {
        val exposure = Exposure()
        assertFalse(exposure.qualifies("x", 64, 100))
        exposure.observe(setOf("x"), 0L, false)
        assertTrue(exposure.qualifies("x", 64, 100))
        assertFalse(exposure.qualifies("x", 59, 100))
        exposure.reset()
        assertFalse(exposure.qualifies("x", 64, 100))
    }

    @Test fun onlySustainedVisibleStoriesCountOnce() {
        val exposure = Exposure()
        exposure.observe(setOf("seen"), 0L, false)
        exposure.observe(setOf("seen", "fast"), 2900L, true)
        exposure.observe(setOf("chosen"), 3000L, true)
        assertEquals(setOf("seen"), exposure.opened("chosen"))
        exposure.observe(setOf("seen", "chosen"), 4000L, false)
        exposure.observe(emptySet(), 8000L, true)
        assertTrue(exposure.opened("next").isEmpty())
    }

    @Test fun interruptionsAndLayoutChangesDoNotCount() {
        val exposure = Exposure()
        exposure.observe(setOf("background"), 0L, false)
        exposure.reset()
        exposure.observe(setOf("removed"), 3000L, false)
        exposure.observe(emptySet(), 9000L, false)
        assertTrue(exposure.opened("chosen").isEmpty())
    }

    @Test fun learningRespectsPausesAndRegions() {
        val italy = Story("a", 1, "Headline", "2026-01-02", "Politica", "IT", emptyList())
        val spain = italy.copy(id = "b", topic = "Política", country = "ES")
        assertEquals(italy.interestKey(), italy.copy(topic = "Politics").interestKey())
        val snapshot = Snapshot(edition = Edition(listOf(italy, spain), Budget(0, 10, 50)))
        val learned = snapshot.learnFromSkips(setOf("a"), 50L)
        assertEquals(spain, learned.ranked(51L).first())
        assertEquals(setOf(italy.interestKey()), learned.interest.keys)
        val paused = snapshot.copy(profile = Profile(paused = true))
        assertEquals(paused, paused.learnFromSkips(setOf("a"), 50L))
        val saved = snapshot.copy(profile = Profile(saved = listOf("a")))
        assertEquals(saved, saved.learnFromSkips(setOf("a"), 50L))
    }
}
