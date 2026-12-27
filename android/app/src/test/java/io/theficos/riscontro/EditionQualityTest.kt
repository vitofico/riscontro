package io.theficos.riscontro

import java.time.*
import org.junit.Assert.*
import org.junit.Test

class EditionQualityTest {
    private val source = Source("1","Daily","es","Title","2026-03-28", origin="A",
        published_at="2026-03-28T23:15:00Z")
    private val story = Story("1", 1, "Title", source.date, "Economy", "ES", listOf(source))
    @Test fun freshMarketsCanSurfaceBesideScienceWithoutTakingOver() {
        val rows = (1..30).map { story.copy(id = it.toString(), topic_key = when (it) {
            25 -> "Environment"
            26 -> "Markets"
            27 -> "Science"
            else -> "Politics"
        }) }
        val state = Snapshot(edition = Edition(rows, Budget(0,0,0), live = true))
        val ranked = state.ranked(Instant.parse(source.published_at).toEpochMilli())
        assertTrue(ranked.take(10).containsAll(rows.slice(24..26)))
        assertEquals(rows.size, ranked.distinct().size)
    }

    @Test fun mixedTopicsInTodaysEdition() {
        val now = Instant.parse(source.published_at).toEpochMilli()
        val rows = (1..30).map { story.copy(id = it.toString(), topic = "Politica", topic_key = when (it) {
            25 -> "Environment"
            26 -> "Technology"
            27 -> "Science"
            else -> "Politics"
        }) }
        val state = Snapshot(edition = Edition(rows, Budget(0,0,0), live = true))
        val ranked = state.ranked(now)
        assertTrue(ranked.take(10).containsAll(rows.slice(24..26)))
        assertEquals(rows.size, ranked.distinct().size)
        assertEquals(rows, state.copy(profile = Profile(chronological = true)).ranked(now))
    }

    @Test fun updateOnlyIsNotAPublication() {
        val updated = source.copy(update_only=true, joint_agencies=listOf("EFE","Reuters"))
        assertEquals("EFE · Reuters", updated.credit)
        assertEquals(story.date, story.copy(sources=listOf(updated)).localDay(ZoneId.of("Europe/Madrid")))
        assertNull(updated.reportTime())
    }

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

    @Test fun reportingOriginsMatchWebRulesForSyndicationAndUnverifiedReports() {
        val agency = source.copy(origin = " Wire ")
        val syndicated = source.copy(origin = "wire", outlet = "Second")
        val unusable = listOf(source.copy(primary = true), source.copy(social = true),
            source.copy(origin = " UNKNOWN "), source.copy(origin = " "),
            source.copy(outlet = " Unknown "), source.copy(outlet = ""))
        assertEquals(0, story.copy(sources = unusable).originCount)
        assertEquals(1, story.copy(sources = unusable + agency + syndicated).originCount)
        assertEquals(1, story.copy(sources = listOf(agency, source.copy(outlet = " daily "))).originCount)
        assertEquals(2, story.copy(sources = listOf(agency, syndicated, source.copy(outlet = "Third"))).originCount)
    }

    @Test fun multipleFirstIsLocalStableAndKeepsTodayAheadOfOlderCoverage() {
        val now = LocalDate.parse(story.date).atTime(12, 0).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val single = story.copy(sources = listOf(source.copy(published_at = "")))
        val multi = single.copy(id = "2", sources = single.sources + source.copy(id = "other", origin = "B", outlet = "Second", published_at = ""))
        val old = multi.copy(id = "3", date = "2026-03-26")
        val state = Snapshot(edition = Edition(listOf(single, multi, old), Budget(0, 0, 0), live = true))
        assertEquals(listOf(single, multi, old), state.todayStories(now))
        val preferred = state.copy(multipleFirst = true)
        val restored = json.decodeFromString<Snapshot>(json.encodeToString(Snapshot.serializer(), preferred))
        assertEquals(listOf(multi, single, old), restored.todayStories(now))
        val multiple = Refinements(multiple = true)
        assertEquals(listOf(multi, old), refineEdition(restored.todayStories(now), restored.profile, multiple))
        assertEquals(listOf(single, multi, old), restored.ranked(now))
        assertFalse(json.decodeFromString<Snapshot>("{}").multipleFirst)
        assertTrue(refineEdition(listOf(single), state.profile, multiple).isEmpty())
        assertEquals(listOf(single), refineEdition(listOf(single), state.profile, Refinements()))
    }

    @Test fun newspaperLinksAreLanguageSpecificHomePagesWithoutQueries() {
        val homes = languages.flatMap { language ->
            newspaperHomes(language).also { assertEquals(2, it.size) }
        }
        assertEquals(10, homes.map { it.second }.distinct().size)
        for ((_, address) in homes) {
            val uri = java.net.URI(address)
            assertEquals("https", uri.scheme)
            assertEquals("/", uri.path)
            assertNull(uri.query)
            assertNull(uri.fragment)
        }
        assertEquals(newspaperHomes("en"), newspaperHomes("unknown"))
    }

    @Test fun personalHeadlinesRemainReadableButNeverCountAsAiEvidence() {
        val legacy = json.decodeFromString<Source>(
            """{"id":"r","outlet":"Daily","lang":"es","title":"Headline","date":"2026-03-28","origin":"A"}""")
        assertFalse(legacy.local_only)
        val local = legacy.copy(id = "p", outlet = "Personal", origin = "B", local_only = true)
        val restricted = story.copy(sources = listOf(local, legacy.copy(social = true),
            legacy.copy(title = " ", text = "")))
        assertFalse(restricted.hasAiSource)
        assertEquals(0, restricted.aiOriginCount)
        val mixed = story.copy(sources = listOf(legacy, local))
        val restored = json.decodeFromString<Story>(json.encodeToString(Story.serializer(), mixed))
        assertTrue(restored.hasAiSource)
        assertEquals(2, restored.originCount)
        assertEquals(1, restored.aiOriginCount)
        assertEquals(local, restored.sources.last())
    }
}
