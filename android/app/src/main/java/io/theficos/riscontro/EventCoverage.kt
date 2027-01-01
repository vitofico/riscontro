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

private fun mainReport(reports: List<Story>): Story {
    fun support(row: Story) = row.sources.filterNot { it.social }.distinctBy { it.outlet.lowercase() }.size
    return reports.filter { it.date == reports.first().date }.reduce { best, row ->
        val count = support(row)
        val previous = support(best)
        if (count > previous || (count == previous && count > 1 && row.title.length < best.title.length)) row else best
    }
}

// The group is a view. No cursor, bookmark or reading checkpoint is copied to another article.
internal fun coverageIndex(stories: List<Story>, profile: Profile, editionDay: String? = null): Map<String,Coverage> {
    return stories.filter { it.episode != null }.groupBy { it.episode!!.key }.filterValues { it.size > 1 }.mapValues { (_, rows) ->
        val times = rows.associate { it.id to it.publicationMillis() }
        val ordered = rows.sortedByDescending { times[it.id] }
        // Keep overnight coverage accessible without replacing yesterday's
        // selected story or making its completed slot unread again.
        val active = if (editionDay == null) ordered else ordered.filter { it.date <= editionDay }.ifEmpty { ordered }
        val cursor = active.mapNotNull { it.lastCursor(profile) }.maxOfOrNull { it.at }
        val byStep = active.groupBy { it.episode!!.step }
        val updates = mutableListOf<Story>()
        // The lead supplies the step. Later additions to its card only
        // change the order in the full archive.
        val chronological = byStep.values.map { reports ->
            val at = reports.minOf { it.developmentTime() }
            reports to at
        }.sortedByDescending { it.second }
        val steps = chronological.mapNotNull { (reports, _) ->
            val revised = reports.firstOrNull { s -> s.lastCursor(profile)?.let { it.version != s.readingVersion } == true }
            val first = reports.first()
            val (_, step, rank) = first.episode!!
            val superseded = ((step == "forecast" || step == "projection") && "result" in byStep) ||
                ((step == "death-" || step == "toll-") && byStep.keys.any { it != step && it.startsWith(step) })
            if ((rank == 0 || superseded) && revised == null) return@mapNotNull null
            val representative = revised ?: if (rank == 2) mainReport(reports) else first
            if (revised != null || (cursor != null &&
                    reports.none { it.lastCursor(profile)?.version == it.readingVersion })) updates.add(representative)
            representative
        }
        val lead = steps.maxByOrNull { it.episode!!.rank } ?: active.first()
        val sources = rows.flatMap { it.sources }.filterNot { it.social || it.context_only }.distinctBy { it.id }
        val highlight = (if (cursor == null) steps else updates).firstOrNull {
            it.episode?.rank == 1 && it.id != lead.id && it.title.trim() != lead.title.trim()
        }
        Coverage(lead,ordered,steps,updates,highlight,cursor != null && updates.isEmpty(),
            sources.distinctBy { it.outlet.lowercase() }.size,sources.size)
    }
}

internal fun groupStories(
    rows: List<Story>, coverage: Map<String,Coverage>, preferLatest: Boolean = false,
    leads: Set<String> = emptySet(), resume: (Story) -> Boolean = { false }
): List<Story> {
    if (coverage.isEmpty()) return rows
    val seen = hashSetOf<String>()
    return rows.mapNotNull { story ->
        val group = coverage[story.episode?.key] ?: return@mapNotNull story
        if (!seen.add(story.episode!!.key)) return@mapNotNull null
        // A newer report of the same step may be in another language.
        // Keep the edition's choice unless a different development supersedes it.
        val selected = group.members.firstOrNull { it.id in leads }
        val latest = if (preferLatest) group.developments.firstOrNull() else null
        val current = selected?.takeIf {
            latest == null || it.date > latest.date ||
                (it.date == latest.date && it.episode?.step == latest.episode?.step)
        } ?: latest
        group.members.firstOrNull(resume) ?: group.updates.firstOrNull() ?: current ?: group.lead
    }
}

@Composable
internal fun CoverageLabel(group: Coverage, language: String) {
    val labels = EditionLabels(language)
    if (group.updates.isNotEmpty())
        Text(labels("episodeChanges") + " · " + group.updates.size, color = MaterialTheme.colorScheme.primary,
            style = MaterialTheme.typography.labelLarge)
    val summary = if (group.developments.size > 1) labels("developments") + " " + group.developments.size
        else labels("episodeOutlets") + " " + group.outlets
    Text(summary + " · " + labels("episodeReports") + " " + group.articles,
        style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun EventCoverage(story: Story, group: Coverage, language: String, open: (String) -> Unit) {
    val labels = EditionLabels(language)
    val key = story.id
    val updates = group.updates.filterNot { it.id == key }
    var view by rememberSaveable(key) { mutableStateOf(if (updates.isEmpty()) "" else "onlyUpdates") }
    var limit by rememberSaveable(key) { mutableIntStateOf(3) }
    val archive = group.members.size > group.developments.size
    if (!archive && updates.isEmpty()) return
    val tabs = mapOf("onlyUpdates" to updates, "allCoverage" to group.members.takeIf { archive }.orEmpty())
    Column(Modifier.fillMaxWidth()) {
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
