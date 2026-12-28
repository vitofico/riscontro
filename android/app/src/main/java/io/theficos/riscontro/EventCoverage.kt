package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.serialization.Serializable

@Serializable data class Episode(val key: String, val step: String, val rank: Int)

internal data class Coverage(
    val lead: Story, val members: List<Story>, val developments: List<Story>,
    val updates: List<Story>, val highlight: Story?, val caughtUp: Boolean, val outlets: Int, val articles: Int
)

// The group is a view. No cursor, bookmark or reading checkpoint is copied to another article.
internal fun coverageIndex(stories: List<Story>, profile: Profile): Map<String,Coverage> {
    return stories.filter { it.episode != null }.groupBy { it.episode!!.key }.filterValues { it.size > 1 }.mapValues { (_, rows) ->
        val times = rows.associate { it.id to it.publicationMillis() }
        val ordered = rows.sortedByDescending { times[it.id] }
        val cursor = rows.mapNotNull { it.lastCursor(profile) }.maxOfOrNull { it.at }
        val known = ordered.filter { cursor != null && times.getValue(it.id) <= cursor }
            .map { it.episode!!.step }.toSet()
        val updates = mutableListOf<Story>()
        val steps = ordered.groupBy { it.episode!!.step }.values.mapNotNull { reports ->
            val revised = reports.firstOrNull { s -> s.lastCursor(profile)?.let { it.version != s.readingVersion } == true }
            val first = reports.first()
            val read = reports.any { it.lastCursor(profile)?.version == it.readingVersion }
            if (first.episode!!.rank == 0 && revised == null) return@mapNotNull null
            val representative = revised ?: if (first.episode.rank == 2) {
                reports.filter { it.date == first.date }.maxByOrNull { row ->
                    row.sources.filterNot { it.social }.distinctBy { it.outlet.lowercase() }.size
                } ?: first
            } else first
            val step = first.episode.step
            val superseded = (step == "forecast" && "result" in known) ||
                ((step == "death-" || step == "toll-") && known.any { it != step && it.startsWith(step) })
            if (revised != null || (cursor != null && !read && !superseded && times.getValue(reports.last().id) > cursor)) updates.add(representative)
            representative
        }
        val lead = steps.maxByOrNull { it.episode!!.rank } ?: ordered.first()
        val sources = rows.flatMap { it.sources }.filterNot { it.social }.distinctBy { it.id }
        val highlight = (if (cursor == null) steps else updates).firstOrNull {
            it.episode?.rank == 1 && it.id != lead.id && it.title.trim() != lead.title.trim()
        }
        Coverage(lead,ordered,steps,updates,highlight,cursor != null && updates.isEmpty(),
            sources.distinctBy { it.outlet.lowercase() }.size,sources.size)
    }
}

internal fun groupStories(rows: List<Story>, coverage: Map<String,Coverage>, resume: (Story) -> Boolean = { false }): List<Story> {
    if (coverage.isEmpty()) return rows
    val seen = hashSetOf<String>()
    return rows.mapNotNull { story ->
        val group = coverage[story.episode?.key] ?: return@mapNotNull story
        if (seen.add(story.episode!!.key)) group.members.firstOrNull(resume) ?: group.updates.firstOrNull() ?: group.lead else null
    }
}

@Composable
internal fun CoverageLabel(group: Coverage, language: String) {
    val labels = EditionLabels(language)
    if (group.updates.isNotEmpty())
        Text(labels("episodeChanges") + " · " + group.updates.size, color = MaterialTheme.colorScheme.primary,
            style = MaterialTheme.typography.labelLarge)
    Text(labels("episodeOutlets") + " " + group.outlets + " · " + labels("episodeReports") + " " + group.articles,
        style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EventCoverage(story: Story, group: Coverage, language: String, open: (String) -> Unit) {
    val labels = EditionLabels(language)
    val key = story.id
    val updates = group.updates.filterNot { it.id == key }
    var view by rememberSaveable(key) { mutableStateOf(if (updates.isEmpty()) "" else "onlyUpdates") }
    var limit by rememberSaveable(key) { mutableIntStateOf(3) }
    val tabs = mapOf("onlyUpdates" to updates, "developments" to group.developments.takeIf { it.size > 1 }.orEmpty(), "allCoverage" to group.members)
    Column(Modifier.fillMaxWidth()) {
        HorizontalDivider()
        CoverageLabel(group, language)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((tab, rows) in tabs) {
                if (rows.isNotEmpty()) FilterChip(view == tab, {
                    view = if (view == tab) "" else tab
                    limit = 8
                }, { Text(labels(tab) + " · " + rows.size) })
            }
        }
        val rows = tabs[view].orEmpty()
        rows.take(limit).forEach { other ->
            TextButton({ open(other.id) }, Modifier.fillMaxWidth(), enabled = other.id != key) {
                Column(Modifier.fillMaxWidth()) {
                    Text(other.reportDate() + " · " + other.sources.firstOrNull()?.outlet.orEmpty(), style = MaterialTheme.typography.labelMedium)
                    Text(other.title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                }
            }
        }
        if (rows.size > limit) TextButton({ limit += 12 }) { Text(labels("moreReports")) }
    }
}
