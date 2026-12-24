package io.theficos.riscontro

import java.time.*
import org.junit.Assert.*
import org.junit.Test

class EditionQualityTest {
    private val source = Source("1","Daily","es","Title","2026-03-28", origin="A",
        published_at="2026-03-28T23:15:00Z")
    private val story = Story("1", 1, "Title", source.date, "Economy", "ES", listOf(source))
    @Test fun delayedTranslationAndMadridBoundary() {
        val second = source.copy(date="2026-03-30", published_at="2026-03-30T12:00:00Z", lang="it")
        val item = story.copy(sources=listOf(second,source,source.copy(primary=true,origin="Agency")))
        assertEquals("2026-03-29",item.localDay(ZoneId.of("Europe/Madrid")))
        assertEquals(1,item.originCount)
        assertTrue(item.headlineOnly)
    }
    @Test fun liveRankingAndDigestDoNotBackfillToday() {
        val now = LocalDate.parse("2026-03-29").atTime(12,0).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val fresh = story.copy(date="2026-03-29",sources=emptyList())
        val old = story.copy(id="2",date="2026-03-21",country="IT",sources=emptyList())
        val state = Snapshot(profile=Profile(pins=listOf("IT")),edition=Edition(listOf(old,fresh),Budget(0,0,0),live=true))
        assertEquals(listOf(fresh,old),state.ranked(now))
        assertEquals(listOf(fresh),state.digest(10,now))
        assertTrue(state.digest(10,now+3*86400000L).isEmpty())
    }

    @Test fun alertRulesRespectExpiryAndIndependentConfirmation() {
        val prefs = Profile(following=listOf("1"), rules=mapOf("1" to FollowRule("2026-03-30", true)))
        assertFalse(story.followed(prefs,"2026-03-29"))
        val second = story.copy(sources=listOf(source,source.copy(id="2",origin="B",outlet="Daily B")))
        assertTrue(second.followed(prefs,"2026-03-30"))
        assertFalse(second.followed(prefs,"2026-03-31"))
        assertTrue(Edit("following","1",false).applyTo(prefs).rules.isEmpty())
        assertFalse(Edit("confirmation","1",false).applyTo(prefs).rules.getValue("1").confirm)
    }
}
