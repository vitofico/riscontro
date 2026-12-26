package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class EditionFiltersTest {
    private val source = Source("a", "Desk", "it", "Coverage", "2026-03-20", published_at = "2026-03-20T19:00:00Z")
    private val story = Story("solar", 2, "Solar", source.date, "Energy", "IT", listOf(source), aliases = listOf("before"))
    private val other = story.copy(id = "other", aliases = emptyList(), topic = "Research")
    private val cursor = Cursor(5L, 1, source.date, emptyList())
    private val profile = Profile(saved = listOf("before"), following = listOf("before"), read = mapOf("before" to cursor))
    private val filters = Refinements(unread = true, saved = true, followed = true, topic = "Energy", language = "it")

    @Test fun marketSelectionKeepsLocalLabelsAndCombinesWithOtherFilters() {
        val market = story.copy(topic_key = "Markets", topic = "Mercati",
            tag_keys = listOf("Markets", "Personal finance", "Economy"),
            tags = listOf("Mercati", "Finanza personale", "Economia"))
        val base = listOf(other, market)
        assertEquals("Finanza personale", topicLabels(base)["Personal finance"])
        for (key in market.tag_keys) assertEquals(listOf(market), refineEdition(base, profile, filters.copy(topic = key)))
        assertTrue(refineEdition(base, profile, filters.copy(topic = "Commodities")).isEmpty())
    }

    @Test fun combinesFiltersAndIncludesUnreadRevisions() {
        assertEquals(5, filters.count)
        assertEquals(listOf(story), refineEdition(listOf(story, other), profile, filters))
        val seen = profile.copy(read = profile.read + ("solar" to cursor.copy(at = 6L, version = 2)))
        assertTrue(refineEdition(listOf(story), seen, filters).isEmpty())
        assertTrue(refineEdition(listOf(story), profile, filters.copy(topic = "Other")).isEmpty())
        assertTrue(refineEdition(listOf(story), profile, filters.copy(language = "es")).isEmpty())
        val social = story.copy(sources = listOf(source.copy(social = true)))
        assertTrue(refineEdition(listOf(social), profile, filters).isEmpty())
    }

    @Test fun preservesDefaultOrderAndSortsMissingDatesLast() {
        val undated = other.copy(id = "undated", date = "", sources = emptyList())
        val earlier = other.copy(id = "earlier", sources = listOf(source.copy(published_at = "2026-03-20T18:00:00Z")))
        val items = listOf(undated, earlier, story, other)
        assertEquals(listOf(story, other, earlier, undated),
            refineEdition(items, profile, Refinements(sort = EditionSort.NEWEST)))
        assertSame(items, refineEdition(items, profile, Refinements()))
        assertEquals(undated, items.first())
    }

    @Test fun sortsByAvailableReadingTime() {
        assertEquals(6, story.cardSeconds())
        assertEquals(65, story.copy(summary = "Extra ".repeat(188)).cardSeconds())
        val long = story.copy(summary = "Extra ".repeat(600))
        assertEquals(listOf(other, long), refineEdition(listOf(long, other), profile, Refinements(sort = EditionSort.SHORTEST)))
    }
}
