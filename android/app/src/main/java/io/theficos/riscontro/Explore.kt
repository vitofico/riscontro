package io.theficos.riscontro

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

@Composable
private fun TopicPicker(label: String, current: String, options: List<String>, display: @Composable (String) -> String,
    primary: Boolean = false, change: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        val content: @Composable RowScope.() -> Unit = {
            Text(display(current), Modifier.weight(1f, fill = false),
                style = if (primary) MaterialTheme.typography.titleLarge else MaterialTheme.typography.labelLarge)
            Spacer(Modifier.width(6.dp))
            DisclosureMark(open)
        }
        val modifier = Modifier.expandedState(open).semantics { stateDescription = label }
        if (primary) Button({ open = true }, modifier, content = content)
        else OutlinedButton({ open = true }, modifier, content = content)
        DropdownMenu(open, { open = false }) {
            for (option in options) ChoiceItem(display(option), current == option) {
                open = false
                change(option)
            }
        }
    }
}

@Composable
private fun Branch(nodes: List<TopicNode>, map: TopicMap, lower: Boolean, choose: (String) -> Unit) {
    if (nodes.isEmpty()) return
    val colors = MaterialTheme.colorScheme
    val countLabel = tr(if (map.topic.isEmpty()) R.string.topic_map_stories else R.string.topic_map_both)
    @Composable fun lines() {
        Canvas(Modifier.fillMaxWidth().height(28.dp)) {
            val start = if (lower) size.height else 0f
            val end = size.height - start
            val center = size.width / 2
            nodes.forEachIndexed { i, node ->
                val linked = node.key == map.from
                val x = if (nodes.size == 1) center else size.width * (if (i == 0) .24f else .76f)
                val stroke = colors.primary.copy(alpha = if (linked) 1f else .65f)
                val width = if (linked) 3.dp else 1.5.dp
                val path = Path().apply {
                    moveTo(x, start)
                    cubicTo(x, end, center, start, center, end)
                }
                drawPath(path, stroke, style = androidx.compose.ui.graphics.drawscope.Stroke(width.toPx()))
            }
        }
    }
    if (lower) lines()
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally)) {
        for (node in nodes) {
            val linked = node.key == map.from
            val width = if (nodes.size == 1) Modifier.fillMaxWidth(.65f) else Modifier.weight(1f)
            TextButton({ choose(node.key) }, width.fillMaxHeight().heightIn(min = 52.dp),
                shape = MaterialTheme.shapes.large,
                colors = ButtonDefaults.textButtonColors(
                    containerColor = androidx.compose.ui.graphics.Color.Transparent,
                    contentColor = if (linked) colors.onPrimaryContainer else colors.onSurface),
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)) {
                if (linked) {
                    val back = tr(R.string.topic_map_back)
                    Text("←", Modifier.clearAndSetSemantics { contentDescription = back })
                    Spacer(Modifier.width(6.dp))
                }
                Text(node.label, Modifier.weight(1f, fill = false), textAlign = TextAlign.Center)
                if (!linked) {
                    Spacer(Modifier.width(6.dp))
                    Surface(color = colors.primaryContainer, shape = MaterialTheme.shapes.extraLarge) {
                        Text(node.count.toString(), Modifier.padding(horizontal = 7.dp, vertical = 2.dp)
                            .clearAndSetSemantics { contentDescription = "$countLabel ${node.count}" },
                            style = MaterialTheme.typography.labelMedium)
                    }
                }
            }
        }
    }
    if (!lower) lines()
}

@Composable
internal fun Explore(index: TopicIndex, map: TopicMap, reader: Reader, screen: Screen, change: (MapSelection) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val all = tr(R.string.topic_map_all)
    val daily = map.topic == EDITION_TOPIC
    val labels = EditionLabels(screen.snapshot.editionLanguage)
    if (map.topic == EVENT_TOPIC && index.roots.isNotEmpty()) {
        val root = index.roots[map.page]
        val titles = remember(index) { index.roots.associate { it.key to it.lead.editionHeadline } }
        fun select(key: String) = change(MapSelection(EVENT_TOPIC, edge = key))
        Column(Modifier.fillMaxWidth().padding(16.dp)) {
            Text(labels("eventMap"), Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
            FlowRow {
                if (index.hasEdition) TextButton({ change(MapSelection(EDITION_TOPIC)) }) { Text(labels("connections")) }
                TextButton({ change(MapSelection(index.start)) }) { Text(labels("browseTopics")) }
            }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) {
                    TopicPicker(labels("eventMap"), root.key, titles.keys.toList(), {
                        if (it == root.key) labels("eventOne").replaceFirstChar { it.uppercase() } + " · ${map.page+1} / ${map.pages}" else titles.getValue(it)
                    }, change = ::select)
                }
                if (map.pages > 1) for (delta in listOf(-1,1)) {
                    IconButton({ select(index.roots[Math.floorMod(map.page + delta, map.pages)].key) },
                        Modifier.semantics { contentDescription = labels(if (delta < 0) "prevEvent" else "nextEvent") }) {
                        Text(if (delta < 0) "←" else "→", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
                    }
                }
            }
        }
        return
    }
    val editionLabel = labels(if (index.connected) "connections" else "inEdition")
    val name = if (daily) editionLabel else index.labels[map.topic] ?: all
    val watches = screen.snapshot.profile.watch
    val existing = watches.firstOrNull { words(it) == words(name) }
    val full = existing == null && watches.size >= 30
    val choose: (String) -> Unit = { key ->
        change(MapSelection(key, if (key == map.from) "" else map.topic, index.day))
    }
    val options = remember(index) {
        (if (index.hasEdition) listOf(EDITION_TOPIC, "") else listOf("")) + index.labels.keys.sortedBy { index.labels[it] }
    }
    val picker: @Composable () -> Unit = {
        TopicPicker(tr(R.string.refine_topic), map.topic, options,
            { if (it == EDITION_TOPIC) editionLabel else index.labels[it] ?: all }, !daily) {
            change(MapSelection(it, day = index.day))
        }
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            if (index.roots.isNotEmpty()) TextButton({ change(MapSelection(EVENT_TOPIC)) }) { Text(labels("eventMap")) }
            if (daily && map.rows.isNotEmpty()) picker()
            else Text(if (daily) labels("connections") else tr(R.string.topic_map_title), Modifier.align(Alignment.CenterVertically).semantics { heading() },
                style = MaterialTheme.typography.headlineSmall)
        }
        if (daily) {
            if (map.rows.isEmpty()) index.editionDay?.let {
                Text(displayDay(it), color = colors.onSurfaceVariant, style = MaterialTheme.typography.labelLarge)
            }
            if (map.path == null) {
                if (map.rows.isNotEmpty()) Text(labels("compareHeadlines"),
                    Modifier.padding(top = 8.dp).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                Text(labels("mapNone"), Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium,
                    color = colors.onSurfaceVariant)
                if (map.rows.isEmpty()) TextButton({ change(MapSelection("", day = index.day)) }) {
                    Text(labels("browseTopics") + " →")
                }
            } else {
                Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(map.path.topic, Modifier.weight(1f).semantics { heading() },
                        style = MaterialTheme.typography.titleLarge, color = connectionColor())
                    if (map.pages > 1) {
                        IconButton({ change(index.pathSelection(map.page - 1)) },
                            Modifier.semantics { contentDescription = labels("mapPrevious") }) {
                            Text("←", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
                        }
                        Text("${map.page + 1} / ${map.pages}", Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                            style = MaterialTheme.typography.labelLarge)
                        IconButton({ change(index.pathSelection(map.page + 1)) },
                            Modifier.semantics { contentDescription = labels("mapNext") }) {
                            Text("→", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
                        }
                    }
                }
            }
            return@Column
        }
        if (map.from.isEmpty()) Text(tr(when {
            map.topic.isEmpty() -> R.string.topic_map_start
            map.nodes.isEmpty() -> R.string.topic_map_none
            else -> R.string.topic_map_hint
        }), Modifier.padding(vertical = 10.dp), style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
        else Spacer(Modifier.height(10.dp))
        Surface(color = colors.surface) {
            Column(Modifier.fillMaxWidth().padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Branch(map.nodes.take(2), map, false, choose)
                picker()
                Branch(map.nodes.drop(2), map, true, choose)
            }
        }
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            if (map.topic.isNotEmpty() && validWatch(name)) TextButton({
                reader.edit(Edit("watch", existing ?: name, existing == null))
            }, enabled = !screen.busy && !full) {
                Text(tr(if (existing == null) R.string.topic_map_watch else R.string.topic_map_unwatch))
            }
            if (map.pages > 1) TextButton({
                change(MapSelection(map.topic, map.from, index.day, (map.page + 1) % map.pages))
            }) { Text(tr(R.string.topic_map_more) + " · ${map.page+1}/${map.pages} →") }
        }
        if (map.topic.isNotEmpty() && (existing != null || full)) {
            Text(if (full) tr(R.string.watch_full) else tr(R.string.topic_map_watching) + " · $existing",
                Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
        }
        FlowRow(Modifier.fillMaxWidth().padding(top = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween) {
            Column(Modifier.semantics(mergeDescendants = true) {
                heading()
                liveRegion = LiveRegionMode.Polite
            }) {
                Text(tr(if (map.from.isEmpty()) R.string.topic_map_stories else R.string.topic_map_both) + " · " + map.rows.size,
                    style = MaterialTheme.typography.labelMedium, color = colors.primary)
                Text(if (map.from.isEmpty()) name else index.labels.getValue(map.from) + " + " + name,
                    style = MaterialTheme.typography.titleLarge, color = colors.onSurface)
            }
        }
        if (map.from.isNotEmpty() && map.total > map.rows.size) TextButton({ change(MapSelection(map.topic, day = index.day)) }) {
            Text(tr(R.string.topic_map_show) + " · " + map.total)
        }
    }
}

@Composable
internal fun MapDay(day: String) {
    Surface(Modifier.fillMaxWidth(),color = MaterialTheme.colorScheme.surface) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 19.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(displayDay(day), Modifier.semantics { heading() }, style = MaterialTheme.typography.labelLarge)
            HorizontalDivider(Modifier.weight(1f))
        }
    }
}

@Composable
internal fun MapExplanation(path: EditionPath) {
    if (path.explanation.isBlank()) return
    val rail = connectionColor()
    Text(path.explanation, Modifier.fillMaxWidth().drawBehind {
        val x = 25.dp.toPx()
        drawLine(rail, Offset(x, 0f), Offset(x, size.height), 2.dp.toPx())
    }.padding(start = 46.dp, end = 20.dp, top = 4.dp, bottom = 4.dp),
        style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
internal fun MapCoverage(pair: Pair<Source, Source>, open: () -> Unit) {
    HorizontalDivider(Modifier.padding(horizontal = 16.dp))
    Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = open).padding(16.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            for (source in pair.toList()) Column {
                Text(source.outlet, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge)
                Text(source.title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
            }
        }
        Text("→", Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.primary)
    }
}

@Composable
internal fun MapStory(story: Story, position: String?, connected: Boolean, first: Boolean, last: Boolean, open: () -> Unit) {
    val rail = connectionColor()
    val paper = MaterialTheme.colorScheme.surface
    if (!connected) HorizontalDivider(Modifier.padding(horizontal = 16.dp))
    val link = if (!connected) Modifier else Modifier.drawBehind {
        val x = 25.dp.toPx()
        val y = 27.dp.toPx()
        drawLine(rail, Offset(x, if (first) y else 0f), Offset(x, if (last) y else size.height), 2.dp.toPx())
        drawCircle(paper, 5.dp.toPx(), Offset(x, y))
        drawCircle(rail, 5.dp.toPx(), Offset(x, y), style = Stroke(2.5.dp.toPx()))
    }.padding(start = 30.dp)
    Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = open).then(link).padding(16.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Column(Modifier.weight(1f)) {
            if (position == null) Text(listOfNotNull(story.sources.firstOrNull()?.outlet, story.headlineTime(story.archiveDay())).joinToString(" · "),
                color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
            else FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Surface(color = MaterialTheme.colorScheme.primaryContainer, shape = MaterialTheme.shapes.small) {
                    Text(position, Modifier.padding(horizontal = 7.dp, vertical = 2.dp),
                        color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelMedium)
                }
                Text(listOfNotNull(story.sources.firstOrNull()?.outlet,story.headlineTime()).joinToString(" · "),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.labelMedium)
            }
            Text(story.editionHeadline, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold)
        }
        Text("→", Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.primary)
    }
}
