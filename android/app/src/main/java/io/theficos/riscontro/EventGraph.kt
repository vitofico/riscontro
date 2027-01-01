package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import java.time.Instant
import java.time.ZoneId

internal data class EventNode(val lead: Story, val time: Long, val first: Story, val chains: List<List<Source>>)

internal fun graphNodes(story: Story, events: List<Story>): List<EventNode> {
    val related = story.timeline.filterNot { id -> story.links.any { it.id == id && it.kind == "related" } }
    val members = listOf(story) + events.filter { other ->
        other.id != story.id && (if (story.episode != null) story.episode.key == other.episode?.key else other.id in related)
    }
    return reportBranches(story, members)
}

internal fun reportBranches(story: Story, members: List<Story>): List<EventNode> {
    return members.sortedWith(compareByDescending<Story> { it.id == story.id }
        .thenBy { it.developmentTime() }.thenBy { it.id }).groupBy { it.episode?.let { e -> e.key to e.step } ?: (null to it.id) }.values.map { step ->
        val reports = step.flatMap { it.sources }.filterNot { it.social || it.context_only || it.local_only }.distinctBy { it.id }
        val origins = reports.groupBy { s ->
            val origin = s.origin.trim().lowercase()
            when {
                s.joint_agencies.isNotEmpty() -> "joint:" + s.joint_agencies.map { it.trim().lowercase() }.sorted()
                origin.isEmpty() || origin == "unknown" -> "unattributed:" + s.id
                else -> "origin:" + origin
            }
        }
        val first = step.minWith(compareBy<Story> { it.developmentTime() }.thenBy { it.id })
        val lead = if (step.first().id == story.id) story else first
        EventNode(lead, first.developmentTime(), first, origins.values.toList())
    }.sortedWith(compareBy<EventNode> { it.time }.thenBy { it.lead.id })
}

// Only a published background link can replace a two-story timeline.
// Missing steps, episodes and disputed reporting keep the full comparison.
internal fun Story.singleBackground(visible: List<Story>): Story? {
    if (episode != null || history_gap) return null
    val target = timeline.singleOrNull() ?: return null
    if (links.none { it.id == target && it.kind == "background" }) return null
    val prior = visible.firstOrNull { it.id == target } ?: return null
    val source = prior.sources.firstOrNull() ?: return null
    if (prior.episode != null || prior.id == id || source.social || source.local_only ||
        source.context_only || source.clipped_title || source.outlet.isBlank() ||
        prior.title.isBlank() || prior.title.trim() == title.trim() ||
        sources.any { it.id == source.id || it.url.isNotBlank() && it.url == source.url }) return null
    if (listOf(this, prior).any { row ->
        row.insight?.check?.status in listOf("correction", "conflict") ||
            row.claims.any { it.kind == "correction" || it.kind == "disputed" }
    }) return null
    return prior
}

// Keep only the immediate predecessor, using the first publication of each
// retained step. Ambiguous chronology and disputed reports need the full graph.
internal fun Coverage.previousDevelopment(current: Story): Story? {
    if (current.history_gap || developments.size < 2) return null
    val steps = developments.mapTo(hashSetOf()) { it.episode?.step }
    val nodes = graphNodes(current, members).filter { it.lead.episode?.step in steps }
    val index = nodes.indexOfFirst { it.lead.id == current.id }
    if (index < 1) return null
    val before = nodes[index - 1]
    val now = nodes[index]
    if (before.time >= now.time || nodes.getOrNull(index - 2)?.time == before.time ||
        nodes.getOrNull(index + 1)?.time == now.time || !before.precise || !now.precise) return null
    val earlier = before.first
    val source = earlier.sources.firstOrNull() ?: return null
    if (earlier.history_gap || earlier.title.isBlank() || earlier.title.trim().equals(current.title.trim(), true) ||
        source.social || source.local_only || source.context_only || source.title.endsWith('…') || source.outlet.isBlank()) return null
    val url = source.url.toHttpUrlOrNull() ?: return null
    if (url.username.isNotEmpty() || url.password.isNotEmpty() ||
        current.sources.any { it.id == source.id || it.url.toHttpUrlOrNull() == url }) return null
    if (members.any { row ->
        (row.episode?.step == earlier.episode?.step || row.episode?.step == current.episode?.step) &&
            (row.insight?.check?.status in listOf("correction", "conflict") ||
                row.claims.any { it.kind == "correction" || it.kind == "disputed" })
    }) return null
    return earlier
}

internal val EventNode.precise: Boolean get() = runCatching {
    Instant.parse(first.sources.firstOrNull()?.published_at).toEpochMilli()
}.getOrNull() == time

@Composable
internal fun EventGraph(story: Story, events: List<Story>, language: String, updates: List<Story>, open: (String) -> Unit,
    stepsOnly: Boolean = false) {
    val background = remember(story, events, stepsOnly) {
        if (stepsOnly) story.singleBackground(events) else null
    }
    if (background != null) {
        val source = background.sources.first()
        TextButton({ open(background.id) }, Modifier.fillMaxWidth(), shape = MaterialTheme.shapes.small,
            contentPadding = PaddingValues(vertical = 8.dp)) {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(tr(R.string.background_story) + " · " + background.reportDate() + " · " + source.outlet,
                    style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(passage(background.title, background.readingLanguage(language, true)),
                    style = MaterialTheme.typography.titleMedium)
            }
        }
        return
    }
    val nodes = remember(story, events) { graphNodes(story, events) }
    if (nodes.none { it.chains.isNotEmpty() } || stepsOnly && nodes.size < 2) return
    val labels = EditionLabels(language)
    val locale = LocalReaderResources.current.configuration.locales[0]
    val newest = nodes.last().takeIf { nodes.size > 1 && it.time > nodes[nodes.lastIndex-1].time }
    var expanded by rememberSaveable(story.id) { mutableStateOf(false) }
    val line = MaterialTheme.colorScheme.outlineVariant
    val accent = MaterialTheme.colorScheme.primary
    Column(Modifier.fillMaxWidth()) {
        TextButton({ expanded = !expanded }, Modifier.expandedState(expanded)) {
            val count = listOfNotNull(
                if (nodes.size > 1) labels("developments") + " " + nodes.size else null,
                labels("episodeReports") + " " + nodes.sumOf { node -> node.chains.sumOf { it.size } }
            ).joinToString(" · ")
            val heading = if (stepsOnly) labels("developments") + " · " + nodes.size
                else tr(R.string.desk_graph) + " · " + count
            Text(heading, Modifier.weight(1f, fill = false))
            DisclosureMark(expanded)
        }
        if (!expanded) return@Column
        for (node in nodes) {
            key(node.lead.id) {
                val current = node.lead.id == story.id
                var details by rememberSaveable(node.lead.id) { mutableStateOf(false) }
                Column(Modifier.fillMaxWidth().drawBehind {
                    val x = 7.dp.toPx()
                    drawLine(line, Offset(x, 0f), Offset(x, if (node === nodes.last()) 11.dp.toPx() else size.height), 2.dp.toPx())
                    drawCircle(if (current) accent else line, 6.dp.toPx(), Offset(x, 11.dp.toPx()))
                }.padding(start = 24.dp, bottom = 10.dp)) {
                    val stamp = node.first.sources.firstOrNull()?.published_at.orEmpty()
                    val date = if (node.precise) localTime(stamp, locale, ZoneId.systemDefault()) else null
                    Text(date ?: displayDay(node.first.date), style = MaterialTheme.typography.labelMedium)
                    val badges = listOfNotNull(
                        if (current && nodes.size > 1) tr(R.string.desk_reading) else null,
                        if (node === newest) tr(R.string.desk_newest) else null,
                        if (updates.any { it.episode?.step == node.lead.episode?.step }) tr(R.string.desk_fresh) else null
                    )
                    if (badges.isNotEmpty()) Text(badges.joinToString(" · "), style = MaterialTheme.typography.labelLarge, color = accent)
                    if (current) Text(node.lead.title, style = MaterialTheme.typography.titleMedium)
                    else TextButton({ open(node.lead.id) }, contentPadding = PaddingValues(0.dp)) {
                        Text(node.lead.title)
                    }
                    TextButton({ details = !details }, Modifier.expandedState(details)) {
                        Text(tr(R.string.desk_origins) + " " + node.chains.size + " · " +
                            labels("episodeReports") + " " + node.chains.sumOf { it.size }, Modifier.weight(1f, fill = false))
                        DisclosureMark(details)
                    }
                    if (details) for (chain in node.chains) {
                        Column(Modifier.drawBehind {
                            drawLine(accent, Offset.Zero, Offset(0f, size.height), 2.dp.toPx())
                        }.padding(horizontal = 12.dp, vertical = 6.dp)) {
                            val credit = chain.first().credit.trim()
                            Text(if (credit.isBlank() || credit.equals("unknown", true)) tr(R.string.desk_unknown) else credit, style = MaterialTheme.typography.labelLarge)
                            for (s in chain) {
                                val basis = node.lead.insight?.check?.proofs?.find { it.source == s.id }?.basis
                                if (basis != null) Text(tr(proofLabel(basis)), style = MaterialTheme.typography.labelMedium)
                                Text(s.title, style = MaterialTheme.typography.bodyMedium)
                                if (s.url.isBlank()) Text(s.outlet) else OriginalLink(s, byline = true)
                            }
                        }
                    }
                }
            }
        }
    }
}
