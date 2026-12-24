package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ReaderTest {
    private fun story(id: String, country: String = "IT", version: Int = 1) =
        Story(id, version, "Report", "2026-01-02", "Local", country, emptyList())

    @Test fun serverMustBeAnHttpsOrigin() {
        assertEquals("https://news.example.org", origin("https://NEWS.example.org:443/"))
        assertEquals("https://news.example.org:7443", origin("https://news.example.org:7443"))
        for (invalid in listOf("http://feed.example", "https://a@b", "https://a/b",
            "https://a?redirect=x", "https://a#x", "https://a/../", "https://a\\@b")) {
            assertTrue(runCatching { origin(invalid) }.isFailure)
        }
    }

    @Test fun authenticationChallengeContainsNoVerifier() {
        val secret = verifier()
        assertTrue(secret.matches(Regex("[a-f0-9]{64}")))
        val pending = Pending("https://news.example.org", secret, 12L)
        val url = pending.url()
        assertTrue(url.startsWith("https://news.example.org/auth/login/oidc?mobile_challenge="))
        assertTrue(url.substringAfter('=').matches(Regex("[a-f0-9]{64}")))
        assertFalse(url.contains(secret))
        assertNotEquals(url, pending.copy(verifier = verifier()).url())
    }

    @Test fun remoteSettingsAndIndependentSavesSurviveReplay() {
        val prior = Revision(7, buildJsonObject {
            put("saved", buildJsonArray { add("web") })
            put("future", true)
            put("language", "es")
        })
        val edits = listOf(Edit("saved", "mobile", true), Edit("saved", "mobile", true))
        val profile = merge(prior, edits, "it")
        assertEquals("es", profile.language)
        assertEquals(listOf("web", "mobile"), profile.saved)
        val proposed = payload(prior, profile)
        assertTrue(proposed.profile!!.getValue("future").jsonPrimitive.boolean)
        assertFalse("interest" in proposed.profile)
        assertEquals(profile, merge(proposed, edits, "en"))
    }

    @Test fun latestReadWinsAndUpdatesFollowLinkedStories() {
        val old = story("old")
        val next = story("new").copy(timeline = listOf("old"))
        val p = Profile(following = listOf("old"))
        assertTrue(next.update(p))
        val read = Edit("read", "new", cursor = next.cursor().copy(at = 50)).applyTo(p)
        assertFalse(next.update(read))
        assertTrue(next.copy(version = 2).update(read))
        assertEquals(read, Edit("read", "new", cursor = old.cursor().copy(at = 10)).applyTo(read))
    }

    @Test fun pausedLearningRoundTrips() {
        val edited = Snapshot().edit(Edit("paused", enabled = true))
        val merged = merge(Revision(2), edited.edits, "it")
        assertTrue(merged.paused)
        assertFalse(Edit("paused", enabled = false).applyTo(merged).paused)
    }

    @Test fun globalCoverageGetsDiscoverySlot() {
        val events = (1..9).map { story(it.toString()) } + story("world", "WORLD")
        val snapshot = Snapshot(edition = Edition(events, Budget(0, 10, 50)),
            profile = Profile(pins = listOf("IT")))
        val ordered = snapshot.ranked(0)
        assertEquals("world", ordered[4].id)
        assertEquals(events.toSet(), ordered.toSet())
    }

    @Test fun archiveRetainsOnlySavedStoriesAndRespectsMutedOutlets() {
        val source = Source("source", "Paper", "es", "Title", "2026-01-03")
        val archived = story("saved").copy(sources = listOf(source))
        val before = Edition(listOf(archived, story("other")), Budget(0, 10, 0))
        val next = before.copy(events = emptyList())
        val state = Snapshot(edition = before)
        val profile = Profile(saved = listOf("saved"))
        assertEquals(listOf(archived), state.archivedFor(next, profile))
        assertTrue(state.archivedFor(before, profile).isEmpty())
        val filtered = next.copy(sources = Selection(listOf("Paper"), listOf("Paper")))
        assertTrue(state.archivedFor(filtered, profile).isEmpty())
    }

    @Test fun boundReadHistoryBeforeSync() {
        val read = (1..800).associate { it.toString() to Cursor(it.toLong(), 1, "2026-01-01", emptyList()) }
        val update = payload(Revision(1), Profile(read = read))
        val p = merge(update, emptyList(), "es")
        assertEquals(500, p.read.size)
        assertTrue("800" in p.read)
        assertFalse("1" in p.read)
    }
}
