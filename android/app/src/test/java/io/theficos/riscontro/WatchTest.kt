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

    @Test fun scopedWatches() {
        val p = Profile(watch = listOf("Sanchez"), watchRules = mapOf("Sanchez" to WatchRule(true, true, listOf("Senado"), "ES")))
        assertNull(report.match(p))
        assertEquals("Sanchez", report.copy(title = "Senado").match(p))
        assertNull(report.copy(title = "Senado", country = "IT").match(p))
        assertNull(report.copy(summary = "Senado").match(p))
        assertTrue(Edit("watch", "Sanchez", false).applyTo(p).watchRules.isEmpty())
    }

    @Test fun overnightChangesProduceOneReceiptAfterClockJump() {
        val hours=QuietHours(true,22,8)
        val before=java.time.ZonedDateTime.parse("2026-03-28T23:00:00+01:00[Europe/Madrid]")
        val delay=hours.delayUntilEnd(before)!!
        assertEquals(8*3600000L,delay)
        val next=before.plus(java.time.Duration.ofMillis(delay))
        assertEquals(8,next.hour)
        assertNull(hours.delayUntilEnd(next))
        val updates=setOf("one","two","three")
        var count=0
        val receipt=deliveredIds(emptySet(),updates) { count++;true }
        assertEquals(updates,deliveredIds(receipt,updates){count++;true})
        assertEquals(1,count)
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
        assertEquals(listOf(Segment("es", "Outlet. Headline"), Segment("it", "Sintesi generata con IA. Riepilogo", 1)),
            narration(listOf(report, translated), "it"))
    }

    @Test fun narrationPreservesTextAndExcludesPrivateMaterial() {
        val secret = "PRIVATE_MARKER"
        val headline = report.copy(title = "A".repeat(3491) + "😀" + "B".repeat(600),
            claims = listOf(Claim("overview", " ", listOf("r")), Claim("answer", secret, listOf("r"))))
        val fixture = Snapshot(session = Session("https://news.example", secret, secret, secret, 42),
            profile = Profile(watch = listOf(secret)), edition = Edition(listOf(headline), Budget(0, 0, 0)))
        val segments = narration(json.decodeFromString<Snapshot>(json.encodeToString(Snapshot.serializer(), fixture))
            .edition!!.events, "it", live = false)
        assertTrue(segments.all { it.language == "it" && !it.text.contains(secret) && it.text.length <= 3500 })
        assertTrue(segments.none { it.text.last().isHighSurrogate() || it.text.first().isLowSurrogate() })
        assertEquals("Outlet. " + headline.title, segments.joinToString("") { it.text })
        assertEquals(listOf("First. ", "Second."), spokenChunks("First. Second.", "en", 9))
    }

    @Test fun localSearchFindsCachedPassagesAndSavedAliases() {
        val saved = report.copy(aliases = listOf("old"), sources = listOf(source.copy(text = "Città di Roma")))
        val snap = Snapshot(edition = Edition(listOf(saved), Budget(0, 0, 0)), profile = Profile(saved = listOf("old")))
        val archive = snap.archivedFor(snap.edition!!.copy(events = emptyList()), snap.profile)
        assertEquals(listOf(saved), archive)
        assertEquals(listOf(saved), Snapshot(archived = archive).searchLocal("citta di roma"))
        assertTrue(snap.searchLocal("  ").isEmpty())
    }

    @Test fun answerAndCacheRequireMatchingContext() {
        val answer = Answer(report.id, report.version, "es", "private", emptyList())
        assertFalse(answer.matches(report, "it"))
        assertFalse(answer.matches(report.copy(version = 7), "es"))
        assertTrue(answer.matches(report, "es"))
        assertFalse(validQuestion(" "))
        assertFalse(validQuestion("a".repeat(1001)))
        assertTrue(validQuestion("a".repeat(1000)))
        val snap = Snapshot(edition = Edition(listOf(report), Budget(0, 0, 0)), editionLanguage = "es", lastRefresh = 1L)
        assertTrue(snap.canReuseEdition(Profile(language = "es"), 2L))
        assertFalse(snap.canReuseEdition(Profile(language = "en"), 2L))
        assertFalse(snap.canReuseEdition(Profile(language = "es"), REFRESH_INTERVAL_MS + 2))
    }

    @Test fun chronologicalAndDiscoveryOrderRemainStable() {
        val chronological = Edit("chronological", enabled = true).applyTo(Profile())
        assertTrue(chronological.chronological)
        assertFalse(Edit("chronological").applyTo(chronological).chronological)
        assertTrue(runCatching { Edit("unsupported").applyTo(Profile()) }.isFailure)
        for (interval in listOf(1, 3, 5, 23, 1000)) {
            val stories = (1..150).map { report.copy(id = it.toString(), country = if (it % interval == 0) "IT" else "ES") }
            val snap = Snapshot(edition = Edition(stories, Budget(0, 0, 0)), profile = Profile(pins = listOf("ES")))
            val pool = stories.sortedByDescending { it.country == "ES" }.toMutableList()
            val expected = List(pool.size) { i ->
                val pick = if (i % 5 == 4) pool.indexOfFirst { it.country != "ES" } else 0
                pool.removeAt(pick.coerceAtLeast(0))
            }
            assertEquals(expected, snap.ranked(0L))
        }
    }

    @Test fun localSearchMatchesEveryWordInAnyOrder() {
        val strike = report.copy(id = "strike", title = "Strike in Rome", summary = "",
            sources = listOf(source.copy(title = "Strike in Rome", text = "Buses stop at noon.", outlet = "Chronicle")))
        val snapshot = Snapshot(edition = Edition(listOf(strike), Budget(0, 0, 0)))
        for (query in listOf("rome strike", "rome noon", "chronicle buses", "\"strike in rome\"", "noon «in Rome»", "\"rome strike"))
            assertEquals(query, listOf(strike), snapshot.searchLocal(query))
        for (query in listOf("rome ferry", "\"rome strike\"", "“rome strike” noon", "\"\""))
            assertTrue(query, snapshot.searchLocal(query).isEmpty())
    }

    @Test fun rejectedAliasesNameTheLimit() {
        assertNull(aliasProblem(listOf("Senate", "Upper house")))
        assertEquals(R.string.watch_aliases_many, aliasProblem(List(6) { "alias $it" }))
        assertEquals(R.string.watch_invalid, aliasProblem(listOf("x")))
        assertEquals(R.string.watch_aliases_repeated, aliasProblem(listOf("Città", "citta")))
    }
}
