package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier

/** A later reprint never promotes the whole story. Personal interests only
 * supply the separate reason below the headline. */
internal fun todayRows(rows: List<Story>, groups: Map<String,Coverage>): Pair<List<Story>,Int> {
    val times = mutableMapOf<Pair<String,String>,Long>()
    for (group in groups.values) for (story in group.members) {
        val ep = story.episode ?: continue
        val time = story.developmentTime()
        val key = ep.key to ep.step
        times[key] = minOf(times[key] ?: Long.MAX_VALUE, time)
    }
    fun time(s: Story) = s.episode?.let { times[it.key to it.step] } ?: s.developmentTime()
    val recent = rows.sortedWith(compareByDescending<Story> { time(it) }.thenBy { it.id })
    val day = recent.firstOrNull()?.date ?: return emptyList<Story>() to 0
    val pool = recent.filter { it.date == day }.sortedByDescending {
        when (it.insight?.impact) { "safety" -> 2; "policy" -> 1; else -> 0 }
    }
    val top = (pool.distinctBy { it.topic_key.ifBlank { it.topic } }.take(3) + pool)
        .distinctBy { it.id }.take(3)
    val ids = top.map { it.id }.toSet()
    return top + recent.filterNot { it.id in ids } to top.size
}

@Composable
internal fun InsightLine(story: Story, profile: Profile, members: List<Story>, detail: Boolean,
    showSummary: Boolean = true, events: List<Story> = members, shownText: String? = null,
    onExpanded: (Boolean) -> Unit = {}, facts: (@Composable () -> Unit)? = null) {
    val insight = story.insight ?: return
    val brief = insight.brief
    val watch = story.match(profile)
    val personal = when {
        story.followed(profile) && watch == null -> tr(R.string.desk_follows)
        watch != null -> tr(R.string.desk_matched) + " · " + watch
        story.country in profile.pins -> tr(R.string.desk_pinned) + " · " + story.country
        else -> null
    }
    val impact = when (insight.impact) {
        "safety" -> tr(R.string.desk_safety)
        "policy" -> tr(R.string.desk_policy)
        else -> null
    }
    val refs = remember(story, members) {
        val key = story.episode?.key
        val reports = if (key == null) story.sources else story.sources +
            members.filter { it.episode?.key == key }.flatMap { it.sources }
        reports.filter { it.aiEligible }.associateBy { it.id }
    }
    Column(Modifier.fillMaxWidth()) {
        if (brief != null) {
            if (!detail && showSummary) Text(tr(R.string.desk_summary) + " · " + brief.summary,
                style = MaterialTheme.typography.bodyMedium, maxLines = 3,
                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            if (detail) brief.sources.mapNotNull { refs[it] }.forEach { OriginalLink(it, byline = true) }
        }
        val note = if (facts == null) listOfNotNull(impact, personal).joinToString(" · ").ifBlank { null }
            else personal
        VerificationLine(insight.check, refs, note, headline = if (insight.check.fact == story.title) story.title else story.editionHeadline,
            scoped = !insight.edition?.detail.isNullOrEmpty(), events = events,
            shownText = shownText, onExpanded = onExpanded, facts = facts)
    }
}
