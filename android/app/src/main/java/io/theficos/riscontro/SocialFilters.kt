package io.theficos.riscontro

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

internal enum class LeadLinks { Any, Linked, Unlinked }
internal enum class LeadOrder { Feed, Newest, Oldest }

internal data class LeadFilters(
    val query: String = "",
    val account: String = "",
    val language: String = "",
    val links: LeadLinks = LeadLinks.Any,
    val order: LeadOrder = LeadOrder.Feed
)

internal data class LeadResult(val post: Source, val stories: List<Story>)

private fun Source.postedAt(): Instant? =
    published_at.takeIf { it.isNotBlank() }?.let { runCatching { Instant.parse(it) }.getOrNull() }
        ?: runCatching { LocalDate.parse(date).atStartOfDay().toInstant(ZoneOffset.UTC) }.getOrNull()

internal fun LeadFilters.results(posts: List<Source>, stories: Map<String, Story>): List<LeadResult> {
    val terms = words(query).split(" ")
    val found = posts.mapNotNull { post ->
        if (account.isNotEmpty() && post.outlet != account) return@mapNotNull null
        if (language.isNotEmpty() && post.lang != language) return@mapNotNull null
        val text = words(post.outlet + " " + post.title)
        if (!terms.all { it in text }) return@mapNotNull null
        val related = post.related.distinct().mapNotNull(stories::get)
        if (links == LeadLinks.Linked && related.isEmpty()) return@mapNotNull null
        if (links == LeadLinks.Unlinked && related.isNotEmpty()) return@mapNotNull null
        LeadResult(post, related)
    }
    if (order == LeadOrder.Feed) return found
    val times = if (order == LeadOrder.Newest) reverseOrder<Instant>() else naturalOrder<Instant>()
    return found.map { it to it.post.postedAt() }
        .sortedWith(compareBy(nullsLast(times)) { it.second })
        .map { it.first }
}
