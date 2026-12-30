package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp

internal data class EventNode(val lead: Story, val time: Long, val chains: List<List<Source>>)

internal fun graphNodes(story: Story, events: List<Story>): List<EventNode> {
    val related = story.timeline.filterNot { id -> story.links.any { it.id == id && it.kind == "related" } }
    val members = listOf(story) + events.filter { other ->
        other.id != story.id && (if (story.episode != null) story.episode.key == other.episode?.key else other.id in related)
    }
    return members.groupBy { it.episode?.let { e -> e.key to e.step } ?: (null to it.id) }.values.map { step ->
        val reports = step.flatMap { it.sources }.distinctBy { it.id }.filterNot { it.social || it.context_only }
        val origins = reports.groupBy { s ->
            s.origin.trim().lowercase().takeUnless { it.isEmpty() || it == "unknown" } ?: s.id
        }
        EventNode(step.first(), step.minOf { it.publicationMillis() }, origins.values.toList())
    }.sortedBy { it.time }
}

@Composable
internal fun EventGraph(story: Story, events: List<Story>, open: (String) -> Unit) {
    var expanded by rememberSaveable(story.id) { mutableStateOf(false) }
    val line = MaterialTheme.colorScheme.outlineVariant
    val accent = MaterialTheme.colorScheme.primary
    Column(Modifier.fillMaxWidth()) {
        TextButton({ expanded = !expanded }, Modifier.expandedState(expanded)) {
            Text(tr(R.string.desk_graph))
            DisclosureMark(expanded)
        }
        if (!expanded) return@Column
        val nodes = remember(story, events) { graphNodes(story, events) }
        for (node in nodes) {
            val current = node.lead.id == story.id
            var details by rememberSaveable(node.lead.id) { mutableStateOf(false) }
            Column(Modifier.fillMaxWidth().drawBehind {
                val x = 7.dp.toPx()
                drawLine(line, Offset(x, 0f), Offset(x, size.height), 2.dp.toPx())
                drawCircle(if (current) accent else line, 6.dp.toPx(), Offset(x, 11.dp.toPx()))
            }.padding(start = 24.dp, bottom = 10.dp)) {
                Text(node.lead.reportDate(), style = MaterialTheme.typography.labelMedium)
                if (current) Text(node.lead.title, style = MaterialTheme.typography.titleMedium)
                else TextButton({ open(node.lead.id) }, contentPadding = PaddingValues(0.dp)) {
                    Text(node.lead.title)
                }
                TextButton({ details = !details }, Modifier.expandedState(details)) {
                    Text(tr(R.string.desk_origins) + " · " + node.chains.size)
                    DisclosureMark(details)
                }
                if (details) for (chain in node.chains) {
                    Column(Modifier.drawBehind {
                        drawLine(accent, Offset.Zero, Offset(0f, size.height), 2.dp.toPx())
                    }.padding(horizontal = 12.dp, vertical = 6.dp)) {
                        Text(chain.first().credit.ifBlank { chain.first().outlet }, style = MaterialTheme.typography.labelLarge)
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
