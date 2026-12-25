package io.theficos.riscontro

import java.time.ZoneId
import org.junit.Assert.*
import org.junit.Test

class ReaderContinuityTest {
    private val source = Source("a", "El País", "es", "Córdoba estrena un parque", "2026-03-20", origin = "El País")
    private val other = source.copy(id = "b", outlet = "News", origin = "Wire")
    private val story = Story("new", 2, source.title, source.date, "Economía", "ES",
        listOf(source, other), aliases = listOf("old"), topic_key = "economy")
    private val edition = Edition(listOf(story), Budget(0, 0, 0))
    private val profile = Profile(saved = listOf("old"), following = listOf("old"))
    private val cursor = Cursor(20L, 2, story.date, listOf("a", "b"))

    @Test fun mergedSaveDoesNotDuplicateLiveStoryOrDisplaceUnrelatedArchive() {
        val old = story.copy(id = "old", aliases = emptyList())
        val archive = story.copy(id = "archive", aliases = emptyList())
        val before = Snapshot(edition = edition.copy(events = listOf(old)), archived = listOf(archive))
        val prefs = profile.copy(saved = listOf("old", "archive"))
        val copies = before.archivedFor(edition, prefs)
        assertEquals(listOf(archive), copies)
        val current = Snapshot(edition = edition, archived = copies, profile = prefs)
        assertEquals(listOf(story, archive), current.searchLocal("cordoba"))
        assertTrue(story.saved(prefs))
        assertEquals(listOf(archive), current.archivedFor(edition.copy(events = listOf(old, story.copy(aliases = emptyList()))), prefs))
    }

    @Test fun mostRecentReadControlsDigestUpdatesAndSkipLearning() {
        val prefs = profile.copy(read = mapOf("old" to cursor, "new" to cursor.copy(at = 10L, version = 1)))
        val snapshot = Snapshot(edition = edition, profile = prefs)
        assertFalse(story.update(prefs))
        assertTrue(snapshot.digest(5, 1L).isEmpty())
        val revision = story.copy(version = 3)
        assertTrue(revision.update(prefs))
        assertEquals(listOf(revision), snapshot.copy(edition = edition.copy(events = listOf(revision))).digest(5, 1L))
        for (prior in listOf(Profile(read = mapOf("old" to cursor)), Profile(saved = listOf("old")))) {
            val state = snapshot.copy(profile = prior)
            assertSame(state, state.learnFromSkips(setOf("new"), 1L))
        }
    }

    @Test fun confirmationAlertOnlyOnCrossingUnlessAnotherWatchApplies() {
        val prefs = profile.copy(rules = mapOf("old" to FollowRule(confirm = true)),
            read = mapOf("old" to cursor.copy(version = 1, ids = listOf("a"))))
        assertTrue(story.update(prefs))
        assertFalse(story.copy(sources = listOf(source, other.copy(origin = source.origin))).update(prefs))
        val read = prefs.copy(read = mapOf("old" to cursor))
        val revision = story.copy(version = 3, sources = story.sources + other.copy(id = "c", origin = "Third", outlet = "Press"))
        assertFalse(revision.update(read))
        assertTrue(revision.followed(read))
        assertTrue(revision.update(read.copy(watch = listOf("Córdoba"))))
        assertTrue(revision.update(read.copy(following = listOf("old", "new"))))
    }

    @Test fun confirmationTargetsActualFollowAndKeepsExpiry() {
        val prefs = profile.copy(rules = mapOf("old" to FollowRule(until = "2030-01-01")))
        val key = requireNotNull(story.followKey(prefs))
        assertEquals("old", key)
        val edit = Edit("confirmation", key, true)
        val edited = edit.applyTo(prefs)
        assertEquals(FollowRule("2030-01-01", true), edited.rules[key])
        assertEquals(edited, edit.applyTo(edited))
        assertEquals("new", story.followKey(prefs.copy(following = listOf("old", "new"))))
        val linked = story.copy(aliases = emptyList(), timeline = listOf("old"))
        assertEquals("old", linked.followKey(prefs))
        assertNull(linked.copy(links = listOf(StoryLink("old", "related", ""))).followKey(prefs))
    }

    @Test fun selectedTopicSurvivesLocalizedLabels() {
        val filter = Refinements(topic = story.readingTopic(), saved = true)
        val localized = story.copy(topic = "Wirtschaft")
        assertEquals(listOf(localized), refineEdition(listOf(localized), profile, filter))
    }

    @Test fun reportSearchCombinesTitleAndOutletAndKeepsDateOnlyRecords() {
        assertEquals(listOf(source), ReportFilter("CORDOBA pais").matching(listOf(source, other)))
        val west = ZoneId.of("America/Los_Angeles")
        assertEquals("2026-03-20", source.reportDay(west))
        assertEquals("2026-03-19", source.copy(published_at = "2026-03-20T01:00:00Z").reportDay(west))
    }

    @Test fun quoteFitsQuestionWithoutBrokenEmoji() {
        val draft = quotePrompt("Explain", "😀".repeat(900))
        assertTrue(validQuestion(draft))
        assertTrue(draft.endsWith("…»"))
        assertEquals(draft, draft.toByteArray().decodeToString())
        assertEquals("Explain «Short»", quotePrompt("Explain", "Short"))
    }
}
