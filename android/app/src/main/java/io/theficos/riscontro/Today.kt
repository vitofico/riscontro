package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.time.Instant

/** A later reprint never promotes the whole story. Personal interests only
 * supply the separate reason below the headline. */
internal fun todayRows(rows: List<Story>, groups: Map<String,Coverage>): Pair<List<Story>,Int> {
    val times = mutableMapOf<Pair<String,String>,Long>()
    for (group in groups.values) for (story in group.members) {
        val ep = story.episode ?: continue
        val time = story.sources.firstOrNull()?.published_at?.let {
            runCatching { Instant.parse(it).toEpochMilli() }.getOrNull()
        } ?: story.publicationMillis()
        val key = ep.key to ep.step
        times[key] = minOf(times[key] ?: Long.MAX_VALUE, time)
    }
    fun time(s: Story) = s.episode?.let { times[it.key to it.step] } ?: s.publicationMillis()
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
internal fun InsightLine(story: Story, profile: Profile, members: List<Story>, detail: Boolean) {
    val insight = story.insight ?: return
    val brief = insight.brief
    val watch = story.match(profile)
    val personal = when {
        story.followed(profile) && watch == null -> tr(R.string.desk_follows)
        watch != null -> tr(R.string.desk_matched) + " · " + watch
        story.country in profile.pins -> tr(R.string.desk_pinned) + " · " + story.country
        else -> null
    }
    val impact = tr(when (insight.impact) {
        "safety" -> R.string.desk_safety
        "policy" -> R.string.desk_policy
        else -> R.string.desk_other
    })
    val refs = remember(story, members) {
        val key = story.episode?.key
        val reports = if (key == null) story.sources else story.sources +
            members.filter { it.episode?.key == key }.flatMap { it.sources }
        reports.filter { it.aiEligible }.associateBy { it.id }
    }
    Column(Modifier.fillMaxWidth()) {
        Text(listOfNotNull(impact, personal).joinToString("  ·  "),
            color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge)
        if (brief != null) {
            Text(tr(R.string.desk_summary) + " · " + brief.summary,
                modifier = Modifier.padding(top = 6.dp), style = MaterialTheme.typography.bodyLarge)
            if (detail) brief.sources.mapNotNull { refs[it] }.forEach { OriginalLink(it, byline = true) }
        }
        VerificationLine(insight.check, refs)
    }
}
