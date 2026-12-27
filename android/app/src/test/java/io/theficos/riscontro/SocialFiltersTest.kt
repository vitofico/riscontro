package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class SocialFiltersTest {
    private val linked = Source("a", "@météo", "fr", "Pluie à Málaga", "2026-02-02",
        published_at = "2026-02-02T08:30:00+02:00", related = listOf("gone", "s", "s"))
    private val unlinked = linked.copy(id = "b", lang = "es", published_at = "2026-02-02T07:00:00Z",
        related = listOf("gone"))
    private val third = linked.copy(id = "c", outlet = "@journal", date = "2026-01-31", published_at = "invalid")
    private val missing = third.copy(id = "d", date = "")
    private val posts = listOf(linked, missing, unlinked, third)
    private val stories = mapOf("s" to Story("s", 1, "Pluie", linked.date, "Weather", "ES", emptyList()))

    @Test fun groupedAccountsResolveToOneCurrentLink() {
        val available=mapOf("s" to stories.getValue("s").copy(aliases=listOf("old")))
        val rows=LeadFilters(grouped=true).results(listOf(linked.copy(related=listOf("old")),
            third.copy(related=listOf("s")), missing),available)
        assertEquals(2,rows.size)
        assertEquals("s",rows.first().stories.single().id)
        assertEquals("@journal",rows.first().others.single().outlet)
    }

    @Test fun combinesTextAccountAndFeedLanguage() {
        val filter = LeadFilters(query = "MALAGA meteo", language = "fr", account = "@météo")
        assertEquals(listOf(linked), filter.results(posts, stories).map { it.post })
        assertTrue(filter.copy(language = "it").results(posts, stories).isEmpty())
        assertEquals(posts, LeadFilters().results(posts, stories).map { it.post })
    }

    @Test fun linksDependOnAvailableStoriesAndDoNotRepeat() {
        val linkedOnly = LeadFilters(links = LeadLinks.Linked)
        assertTrue(linkedOnly.results(posts, emptyMap()).isEmpty())
        assertEquals(listOf(stories.getValue("s")), linkedOnly.results(posts, stories).first().stories)
        assertEquals(unlinked, LeadFilters(links = LeadLinks.Unlinked).results(posts, stories).single().post)
    }

    @Test fun handlesOffsetsFallsBackToDayAndPlacesUnknownDatesLast() {
        fun ids(order: LeadOrder) = LeadFilters(order = order).results(posts, stories).map { it.post.id }
        assertEquals(listOf("c", "a", "b", "d"), ids(LeadOrder.Oldest))
        assertEquals(listOf("b", "a", "c", "d"), ids(LeadOrder.Newest))
        assertEquals(listOf("a", "d", "b", "c"), ids(LeadOrder.Feed))
    }
}
