package io.theficos.riscontro

import java.time.LocalDate
import org.junit.Assert.*
import org.junit.Test

class WatchTest {
    private val source = Source("r", "Outlet", "es", "Sánchez en Madrid", "2026-03-07", primary = true)
    private val report = Story("1", 1, "Headline", source.date, "Política", "ES", listOf(source))

    @Test fun tagKeysMatchAndSocialLeadsDoNot() {
        val story = report.copy(tag_keys = listOf("Clean energy"), sources = listOf(source.copy(social = true)))
        assertEquals("clean energy", story.match(Profile(watch = listOf("Madrid", "clean energy"))))
        assertNull(story.match(Profile(watch = listOf("Madrid"))))
    }

    @Test fun wholePhrasesAcrossAnEdition() {
        val p = Profile(watch = listOf("SANCHEZ, en Madrid"))
        assertTrue(report.update(p))
        assertFalse(report.threadFollowed(p))
        assertFalse(report.update(p.copy(read = mapOf("1" to report.cursor()))))
        assertNull(report.match(Profile(watch = listOf("san", "Madrid headline"))))
        assertTrue(report.followed(Profile(watch = listOf("politica"))))
        assertTrue(report.sources.first().primary)
    }

    @Test fun watchesKeepOtherDeviceChanges() {
        val remote = payload(Revision(1), Profile(watch = listOf("Roma", "Málaga")))
        val edits = listOf(Edit("watch", "Malaga", false), Edit("watch", "España", true))
        val merged = merge(remote, edits + edits, "it")
        assertEquals(listOf("Roma", "España"), merged.watch)
        assertFalse(validWatch("x"))
        assertFalse(validWatch("x".repeat(65)))
        assertFalse(validWatch("!?!"))
        assertEquals(30, (1..35).fold(Profile()) { p, n -> Edit("watch", "topic $n", true).applyTo(p) }.watch.size)
    }

    @Test fun respectsLocalBoundaries() {
        val quiet = QuietHours()
        assertTrue(quiet.contains(22))
        assertTrue(quiet.contains(7))
        assertFalse(quiet.contains(8))
        assertFalse(quiet.contains(21))
        assertFalse(quiet.copy(enabled = false).contains(23))
        assertTrue(QuietHours(true, 12, 14).contains(13))
        assertFalse(QuietHours(true, 12, 14).contains(14))
    }

    @Test fun weekIncludesReadCoverageButNothingFutureOrTooOld() {
        val first = report.copy(id = "2", date = "2026-03-01")
        val stories = listOf(first, report, report.copy(id = "3", date = "2026-02-28"),
            report.copy(id = "4", date = "2026-03-08"))
        val snap = Snapshot(edition = Edition(stories, Budget(0, 5, 50)),
            profile = Profile(read = mapOf("1" to report.cursor())))
        assertEquals(listOf(report, first), snap.week(LocalDate.parse("2026-03-07")))
    }

    @Test fun voiceUsesTheLanguageOfThePassage() {
        val overview = Claim("overview", "Riepilogo", listOf("r"))
        val translated = report.copy(claims = listOf(overview))
        assertEquals(listOf(Segment("es", report.title), Segment("it", overview.text)),
            narration(listOf(report, translated), "it"))
    }
}
