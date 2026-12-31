package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.ZoneId

internal data class EventNode(val lead: Story, val time: Long, val first: Story, val chains: List<List<Source>>)

internal fun graphNodes(story: Story, events: List<Story>): List<EventNode> {
    val related = story.timeline.filterNot { id -> story.links.any { it.id == id && it.kind == "related" } }
    val members = listOf(story) + events.filter { other ->
        other.id != story.id && (if (story.episode != null) story.episode.key == other.episode?.key else other.id in related)
    }
    return members.groupBy { it.episode?.let { e -> e.key to e.step } ?: (null to it.id) }.values.map { step ->
        val reports = step.flatMap { it.sources }.distinctBy { it.id }.filterNot { it.social || it.context_only }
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

@Composable
internal fun EventGraph(story: Story, events: List<Story>, language: String, updates: List<Story>, open: (String) -> Unit) {
    val nodes = remember(story, events) { graphNodes(story, events) }
    if (nodes.none { it.chains.isNotEmpty() }) return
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
            Text(tr(R.string.desk_graph) + " · " + count, Modifier.weight(1f, fill = false))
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
                    val precise = runCatching { Instant.parse(stamp).toEpochMilli() }.getOrNull() == node.time
                    val date = if (precise) localTime(stamp, locale, ZoneId.systemDefault()) else null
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
