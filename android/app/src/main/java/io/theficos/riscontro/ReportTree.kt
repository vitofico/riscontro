package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import java.time.ZoneId

@Composable
internal fun EventHeading(root: EventRoot, nodes: List<EventNode>, language: String) {
    val labels = EditionLabels(language)
    val reports = nodes.flatMap { it.chains.flatten() }.distinctBy { it.id }
    Surface(Modifier.fillMaxWidth().padding(horizontal = 16.dp).semantics { liveRegion = LiveRegionMode.Polite },
        shape = MaterialTheme.shapes.medium, color = MaterialTheme.colorScheme.secondaryContainer) {
        Column(Modifier.padding(16.dp)) {
            Text(labels("developments") + " · " + nodes.size + "    " + labels("episodeReports") + " · " + reports.size,
                style = MaterialTheme.typography.labelLarge)
            Text(root.lead.editionHeadline, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        }
    }
}

@Composable
private fun Fork(last: Boolean, content: @Composable ColumnScope.() -> Unit) {
    val line = MaterialTheme.colorScheme.primary.copy(alpha = .55f)
    Column(Modifier.fillMaxWidth().drawBehind {
        val x = 8.dp.toPx()
        val y = 28.dp.toPx().coerceAtMost(size.height)
        drawLine(line, Offset(x, 0f), Offset(x, if (last) y else size.height), 1.5.dp.toPx())
        drawLine(line, Offset(x, y), Offset(22.dp.toPx(), y), 1.5.dp.toPx())
    }.padding(start = 22.dp, top = 6.dp), content = content)
}

@Composable
internal fun ReportBranch(node: EventNode, last: Boolean, title: String, open: () -> Unit) {
    val locale = LocalReaderResources.current.configuration.locales[0]
    val stamp = node.first.sources.firstOrNull()?.published_at.orEmpty()
    val date = if (node.precise) localTime(stamp, locale, ZoneId.systemDefault()) else null
    Box(Modifier.padding(horizontal = 16.dp)) {
        Fork(last) {
            OutlinedCard(onClick = open, modifier = Modifier.fillMaxWidth()) {
                Column(Modifier.padding(12.dp)) {
                    Text(date ?: displayDay(node.first.date), style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.primary)
                    Text(title + " →", style = MaterialTheme.typography.titleMedium)
                }
            }
            node.chains.forEachIndexed { index, chain ->
                Fork(index == node.chains.lastIndex) {
                    val credit = chain.first().credit.trim()
                    Text(if (credit.isBlank() || credit.equals("unknown", true)) tr(R.string.desk_unknown) else credit,
                        Modifier.padding(vertical = 12.dp), style = MaterialTheme.typography.labelLarge)
                    chain.forEachIndexed { i, source ->
                        Fork(i == chain.lastIndex) {
                            OriginalLink(source, byline = true)
                            if (source.title.trim() != node.lead.title.trim()) {
                                Text(source.title, style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                    }
                }
            }
        }
    }
}
