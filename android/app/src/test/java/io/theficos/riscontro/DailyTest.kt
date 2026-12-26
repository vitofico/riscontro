package io.theficos.riscontro

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import org.junit.Assert.*
import org.junit.Test

class DailyTest {
    @Test fun replayPreservesRemotePinsAndClearsObsoleteRules() {
        val base = Profile(following = listOf("a"), rules = mapOf("a" to FollowRule(confirm = true)))
        val local = Snapshot(profile = base).edit(Edit("following", "a", false))
            .edit(Edit("following", "a", true)).edit(Edit("pins", values = listOf("IT")))
        val remote = base.copy(pins = listOf("ES"))
        val replay = local.edits.fold(remote) { p, edit -> edit.applyTo(p) }
        assertEquals(listOf("ES", "IT"), replay.pins)
        assertTrue(replay.rules.isEmpty())
    }

    @Test fun frozenOrderFollowsMergedStoriesWithoutReopeningThem() {
        val c = story("c").copy(aliases = listOf("b"))
        val d = story("d")
        val stories = listOf(c, d)
        val snapshot = reader(stories)
        val index = stories.associateBy { it.id }
        assertEquals(c, snapshot.resolveStory(index, "b"))
        assertEquals(d, snapshot.nextStory(index, listOf("b", "d"), c))
        assertEquals(d, snapshot.nextStory(index, listOf("c", "b", "d"), c))
    }

    @Test fun relatedStoriesDoNotSuppressEachOther() {
        val a = story("a").copy(timeline = listOf("b"), links = listOf(StoryLink("b", "related", "context")))
        assertEquals(2, reader(listOf(a, story("b"))).digest(5, 0L).size)
    }

    private fun story(id: String, region: String = "IT") =
        Story(id, 1, "Report $id", "2026-03-20", "Politica", region, emptyList())

    private fun reader(items: List<Story>, profile: Profile = Profile(pins = listOf("IT", "ES"))) =
        Snapshot(profile = profile, edition = Edition(items, Budget(0, 0, 0)))

    @Test fun budgetIncludesArticleTextWithoutFetchingLinks() {
        val long = story("long").copy(summary = "Text ".repeat(1200))
        val next = story("follow").copy(timeline = listOf("initial"))
        val items = listOf(long, next, story("initial"), story("es", "ES"), story("world", "WORLD")) +
            (1..80).map { story(it.toString()) }
        val state = reader(items)
        val short = state.digest(5, 0L)
        assertEquals(listOf("IT", "ES", "WORLD"), short.take(3).map { it.country })
        assertFalse(short.contains(long))
        assertTrue(short.contains(next))
        assertFalse(short.any { it.id == "initial" })
        assertTrue(short.sumOf { it.seconds() } <= 300)
        val longer = state.digest(20, 0L)
        assertTrue(longer.sumOf { it.seconds() } <= 1200)
        assertTrue(longer.contains(long))
        assertTrue(longer.size > short.size)
    }

    @Test fun catchUpIncludesCorrectionsButSkipsPreviouslyReadVersions() {
        val revised = story("revised").copy(date = "2026-03-02", version = 3)
        val old = story("old").copy(date = "2026-02-02")
        val read = story("read")
        val fresh = story("fresh")
        val profile = Profile(read = mapOf(
            read.id to read.cursor(), revised.id to revised.cursor().copy(version = 1)
        ))
        val picks = reader(listOf(revised, old, read, fresh), profile)
            .digest(10, 0L, LocalDate.parse("2026-03-19"))
        assertEquals(setOf(revised, fresh), picks.toSet())
    }

    @Test fun briefingResumesLocallyAndDefaultsToTodayWithoutActiveHistory() {
        val today = LocalDate.parse("2026-03-23")
        val zone = ZoneId.of("Europe/Madrid")
        val at = Instant.parse("2026-03-20T23:30:00Z").toEpochMilli()
        val p = Profile(read = mapOf("news" to story("news").cursor().copy(at = at)))
        assertEquals(LocalDate.parse("2026-03-21"), p.briefingStart(today, zone))
        assertNull(Profile().briefingStart(today, zone))
        assertNull(p.copy(paused = true).briefingStart(today, zone))
    }
}
