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

    @Test fun savedStoriesStayInReadingHistoryAfterLeavingTheEdition() {
        val archive = story.copy(id = "archive", aliases = emptyList())
        val unread = story.copy(id = "unread", aliases = emptyList())
        val snapshot = Snapshot(edition = edition.copy(events = listOf(story, unread)), archived = listOf(archive),
            profile = profile.copy(read = mapOf("old" to cursor, "archive" to cursor.copy(at = 30L))))
        assertEquals(listOf(archive, story), snapshot.recentlyRead())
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

    @Test fun restoreOnlyTheRightRevisionAndDiscardStalePositions() {
        val now = System.currentTimeMillis()
        val point = Place(now, story.version, 7, java.util.UUID.randomUUID().toString())
        val edit = Edit("place", story.id, place = point)
        val current = Snapshot(edition = edition, profile = profile).edit(edit)
        assertEquals(7, current.unfinished(story)?.paragraph)
        assertEquals(point.receipt, current.unfinished(story)?.article)
        assertNull(current.unfinished(story.copy(version = 3)))
        assertNull(current.edit(Edit("paused", enabled = true)).unfinished(story))
        assertNull(current.edit(Edit("retention", "0")).unfinished(story))
        assertNull(current.edit(Edit("read", story.id, cursor = cursor.copy(at = now+1))).edit(edit).unfinished(story))
        assertTrue(current.edit(Edit("clearReading", (now + 1).toString())).edit(edit).profile.places.isEmpty())
    }

    @Test fun priorityLeavesExplicitChronologyUntouched() {
        val otherStory = story.copy(id = "fresh", aliases = emptyList())
        val current = Snapshot(edition = edition.copy(events = listOf(story, otherStory)),
            profile = profile.copy(read = mapOf(story.id to cursor)))
        assertEquals(otherStory, current.ranked(100).first())
        assertEquals(story, current.edit(Edit("chronological", enabled = true)).ranked(100).first())
    }

    @Test fun headlineWithMetadataFinishesAtFirstCheckpointOnlyWhenItsEndWasSeen() {
        val headline = story.copy(title = "Il futuro della tecnologia e i timori di una bolla",
            summary = "Solo titolo · Testata · Tecnologia", summary_kind = "metadata")
        assertTrue(headline.titleOnlyPreview)
        assertTrue(headline.copy(summary = "", summary_kind = "").titleOnlyPreview)
        assertFalse(headline.copy(summary_kind = "headline").titleOnlyPreview)
        assertFalse(headline.copy(sources = listOf(source.copy(text = "An excerpt"))).titleOnlyPreview)
        val time = ActiveReading(headline.title.length, headline.titleOnlyPreview)
        repeat(5) { assertFalse(time.sample(500, true)) }
        assertFalse(time.finished)
        assertTrue(time.sample(500, true))
        assertTrue(time.finished)
        val clipped = ActiveReading(65, titleOnly = true)
        val long = ActiveReading(200, titleOnly = true)
        repeat(6) { clipped.sample(500, false); long.sample(500, true) }
        assertFalse(clipped.finished)
        assertFalse(long.finished)
        val initial = Snapshot(edition = edition, profile = profile)
            .checkpoint(headline, Checkpoint(100, headline.version, 0, 0))
        assertEquals(ReadingState.IN_PROGRESS, initial.readingState(headline))
        val done = initial.edit(Edit("read", headline.id, cursor = headline.cursor()))
        assertEquals(ReadingState.READ, done.readingState(headline))
        assertFalse(headline in refineEdition(listOf(headline), done.profile, Refinements(unread = true)) {
            done.unfinished(it) != null
        })
    }

    @Test fun activeTimeAndEndAreBothRequired() {
        val time = ActiveReading(10)
        repeat(5) { assertFalse(time.sample(500, true)) }
        assertFalse(time.sample(100_000, true))
        assertTrue(time.sample(500, true))
        repeat(6) { time.sample(500, false) }
        assertFalse(time.finished)
        time.sample(500, true)
        assertTrue(time.finished)
        val longer = ActiveReading(1000)
        repeat(15) { longer.sample(500, true) }
        assertFalse(longer.finished)
    }

    @Test fun partialPositionsAreLocalAndLeaveUpdatesAvailable() {
        val base = Snapshot(edition = edition, profile = profile)
        val point = Checkpoint(100, 2, 1, 200, "article")
        val partial = base.checkpoint(story, point)
        assertEquals(point, partial.unfinished(story))
        assertTrue(story.update(partial.profile))
        assertTrue(partial.edits.isEmpty())
        assertNull(partial.unfinished(story.copy(version = 3)))
        assertNull(partial.copy(profile = profile.copy(paused = true)).unfinished(story))
        assertNull(partial.copy(profile = profile.copy(read = mapOf("old" to cursor.copy(at = 150)))).unfinished(story))
        val done = partial.edit(Edit("read", story.id, cursor = cursor.copy(at = 110)))
        assertNull(done.unfinished(story))
        assertFalse(story.update(done.profile))
        val article = done.checkpoint(story, point.copy(at = 120))
        assertEquals(listOf(story), refineEdition(listOf(story), article.profile, Refinements(unread = true)) {
            article.unfinished(it) != null
        })
        assertEquals(listOf(other), story.newReports(cursor.copy(ids = listOf("a"))))
        assertTrue(story.newReports(cursor.copy(ids = List(32) { it.toString() })).isEmpty())
    }
}
