package io.theficos.riscontro

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.time.ZoneId

@Composable
private fun Fan(count: Int, active: Int, news: Boolean = false) {
    val ink = if (news) MaterialTheme.colorScheme.primary else connectionColor()
    Canvas(Modifier.fillMaxWidth().height(44.dp)) {
        repeat(count) { i ->
            val x = size.width * (i + .5f) / count
            val start = if (news) center.x else x
            val end = if (news) x else center.x
            val path = Path().apply {
                moveTo(start,0f)
                val bend = size.height * if (news) .32f else .68f
                cubicTo(start,bend,end,bend,end,size.height)
            }
            val dash = if (news) PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(),3.dp.toPx())) else null
            drawPath(path,ink,style = Stroke(if (active == i) 2.5.dp.toPx() else 1.25.dp.toPx(),pathEffect = dash))
        }
    }
}

@Composable
private fun EventEdge.label(labels: EditionLabels): String = topic.ifBlank {
    when (kind) {
        "background" -> tr(R.string.background_story)
        "follow-up" -> tr(R.string.follow_story)
        "reaction" -> tr(R.string.reaction_story)
        else -> labels("mapRelated")
    }
}

private fun EventEdge.describe(labels: EditionLabels): String {
    if (explanation.isNotBlank()) return explanation
    val sentence = labels(when (kind) {
        "background" -> "mapBackground"
        "follow-up" -> "mapFollowUp"
        "reaction" -> "mapReaction"
        else -> "mapRelatedReport"
    }).replace("{outlet}", there.source.outlet)
    return if (reason.isBlank() || reason == "coverage") sentence else labels("reason_" + reason) + " · " + sentence
}

@Composable
private fun CitationView(citation: ReportCitation, labels: EditionLabels) {
    val (story, source) = citation
    val locale = LocalReaderResources.current.configuration.locales[0]
    val date = localTime(source.published_at, locale, ZoneId.systemDefault()) ?: displayDay(source.date)
    val color = MaterialTheme.colorScheme.primary
    Column(Modifier.fillMaxWidth().padding(top = 8.dp).drawBehind {
        drawLine(color, Offset.Zero, Offset(0f,size.height), 4.dp.toPx())
    }.padding(start = 12.dp)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            OriginalLink(source, byline = true)
            Text(date, Modifier.align(Alignment.CenterVertically), style = MaterialTheme.typography.labelMedium)
        }
        Text(source.title, style = MaterialTheme.typography.titleMedium)
        if (source.title != story.title) Text(labels("eventDevelopment") + " · " + story.title, style = MaterialTheme.typography.bodySmall)
        val credit = source.credit.trim()
        Text(if (credit.isBlank() || credit.equals("unknown",true)) tr(R.string.desk_unknown)
            else labels("mapSource") + " · " + credit, style = MaterialTheme.typography.bodySmall)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun NetworkView(root: EventRoot, index: TopicIndex, state: MapSelection, language: String,
    update: (MapSelection) -> Unit, move: (MapSelection) -> Unit, open: (String) -> Unit, reading: String? = null) {
    val colors = MaterialTheme.colorScheme
    val labels = EditionLabels(language)
    val ink = connectionColor()
    val links = index.network.getValue(root.key)
    val reports = remember(root) { root.reports() }
    val start = links.indexOfFirst { it.key == state.inspect }.coerceAtLeast(0) / 2 * 2
    val offset = reports.indexOfFirst { "report:" + it.source.id == state.inspect }.coerceAtLeast(0) / 3 * 3
    val neighbors = links.drop(start).take(2)
    val news = reports.drop(offset).take(3)
    val report = news.find { "report:" + it.source.id == state.inspect }
    val edge = if (report != null) null else neighbors.find { it.key == state.inspect }
    fun dismiss() = update(state.copy(evidenceOpen = false))
    var pan by remember(root.key) { mutableFloatStateOf(0f) }
    var entered by remember(root.key) { mutableStateOf(false) }
    LaunchedEffect(root.key) { entered = true }
    val opacity by animateFloatAsState(if (entered) 1f else 0f, label = "Map")
    val previous = index.roots.find { it.key == state.trail.lastOrNull() }
    fun pick(key: String) {
        pan = 0f
        update(state.copy(edge = root.key, inspect = key, evidenceOpen = true))
    }
    fun visit(other: EventRoot, via: String? = null) {
        val history = if (previous === other) state.trail.dropLast(1) else (state.trail + root.key).takeLast(30)
        val inspect = via ?: links.find { it.target === other }?.key.orEmpty()
        move(MapSelection(EVENT_TOPIC, edge = other.key, trail = history, inspect = inspect))
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
        if (previous != null) TextButton({ visit(previous) }) {
            Text("← " + labels("mapReturn") + " · " + previous.lead.editionHeadline)
        }
        Box(Modifier.fillMaxWidth().clipToBounds().pointerInput(root.key) {
            detectHorizontalDragGestures { _, delta ->
                val bound = size.width * .35f
                pan = (pan + delta).coerceIn(-bound, bound)
            }
        }) {
            Column(Modifier.fillMaxWidth().graphicsLayer { translationX = pan; alpha = opacity }
                .padding(vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                if (links.size > 2) TextButton({ pick(links.getOrNull(start+2)?.key ?: links.first().key) }) {
                    Text(labels("mapMoreLinks") + " · ${start/2+1}/${(links.size+1)/2}")
                }
                if (neighbors.isEmpty()) Text(labels("mapNoLinks"), Modifier.padding(bottom = 24.dp),
                    color = colors.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
                else {
                    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min)) {
                        for (link in neighbors) {
                            val label = link.label(labels)
                            val active = link == edge
                            Column(Modifier.weight(1f).fillMaxHeight().padding(horizontal = 4.dp),
                                horizontalAlignment = Alignment.CenterHorizontally) {
                                Box(Modifier.weight(1f).fillMaxWidth().heightIn(min = 48.dp)
                                    .clickable(role = Role.Button) { visit(link.target,link.key) },
                                    contentAlignment = Alignment.Center) {
                                    Text(link.target.lead.editionHeadline, textAlign = TextAlign.Center,
                                        style = MaterialTheme.typography.titleMedium, fontFamily = FontFamily.Serif,
                                        fontWeight = FontWeight.Bold)
                                }
                                Canvas(Modifier.size(20.dp)) {
                                    drawLine(ink,center,Offset(center.x,size.height),1.25.dp.toPx())
                                    drawCircle(ink,4.dp.toPx())
                                }
                                TextButton({ pick(link.key) }, Modifier.semantics {
                                    selected = active
                                    contentDescription = label + " · " + link.target.lead.editionHeadline
                                }, contentPadding = PaddingValues(4.dp)) {
                                    Text(label, color = ink, textAlign = TextAlign.Center,
                                        textDecoration = if (active) TextDecoration.Underline else null,
                                        style = MaterialTheme.typography.labelLarge)
                                }
                            }
                        }
                    }
                    Fan(neighbors.size,neighbors.indexOfFirst { it == edge })
                }
                Column(Modifier.clickable(role = Role.Button) { open(root.lead.id) },
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    Canvas(Modifier.size(22.dp)) {
                        val pin = Offset(center.x,0f)
                        drawCircle(colors.primaryContainer,17.dp.toPx(),pin)
                        drawCircle(colors.primary,11.dp.toPx(),pin)
                        drawCircle(colors.surface,10.dp.toPx(),pin)
                        drawCircle(colors.primary,7.dp.toPx(),pin)
                    }
                    Text(root.lead.editionHeadline, Modifier.semantics { heading() }, textAlign = TextAlign.Center,
                        style = MaterialTheme.typography.headlineSmall, fontFamily = FontFamily.Serif, fontWeight = FontWeight.Bold)
                    Text(if (root.lead.id == reading) "↑ " + tr(R.string.read_return) else labels("openStory") + " →",
                        Modifier.padding(vertical = 8.dp), color = colors.primary,
                        style = MaterialTheme.typography.labelLarge)
                }
                Fan(news.size,news.indexOfFirst { it == report },true)
                Row(Modifier.fillMaxWidth()) {
                    for ((i,item) in news.withIndex()) {
                        val active = item == report
                        val duplicate = reports.any { it.source.id != item.source.id && it.source.outlet == item.source.outlet }
                        Column(Modifier.weight(1f).semantics {
                            selected = active
                            contentDescription = item.source.outlet + " · " + item.source.title
                        }.clickable(role = Role.Button) { pick("report:" + item.source.id) }
                            .padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                            Canvas(Modifier.size(16.dp)) {
                                val stroke = 1.3.dp.toPx()
                                drawRect(colors.primary,style = Stroke(stroke))
                                for (y in listOf(.28f,.5f,.72f)) drawLine(colors.primary,
                                    Offset(size.width*.2f,size.height*y),Offset(size.width*.8f,size.height*y),stroke)
                            }
                            Text(if (duplicate) item.source.outlet + " · " + (offset+i+1) else item.source.outlet,
                                Modifier.padding(top = 6.dp), textAlign = TextAlign.Center, color = colors.primary,
                                textDecoration = if (active) TextDecoration.Underline else null,
                                style = MaterialTheme.typography.labelLarge)
                        }
                    }
                }
                if (reports.size>3) TextButton({ pick("report:" + (reports.getOrNull(offset+3) ?: reports.first()).source.id) }) {
                    Text(labels("moreReports") + " · ${offset/3+1}/${(reports.size+2)/3}")
                }
            }
            if (pan != 0f) FilledTonalButton({ pan = 0f }, Modifier.align(Alignment.TopEnd)) { Text(labels("recenter")) }
        }
        if (state.evidenceOpen && (edge != null || report != null)) ModalBottomSheet(onDismissRequest = ::dismiss,
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 20.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(labels(if (edge != null) "mapWhy" else "articles"), Modifier.weight(1f).semantics { heading() },
                        color = ink, style = MaterialTheme.typography.labelLarge)
                    TextButton(::dismiss) { Text(tr(R.string.close)) }
                }
                if (edge != null) {
                    Text(edge.describe(labels), style = MaterialTheme.typography.titleLarge, fontFamily = FontFamily.Serif)
                    CitationView(edge.here,labels)
                    CitationView(edge.there,labels)
                } else if (report != null) {
                    CitationView(report,labels)
                    if (report.story.id != root.lead.id) TextButton({ open(report.story.id) }) {
                        Text(labels("openStory") + " →")
                    }
                }
            }
        }
        TextButton({ update(state.copy(edge = root.key, archive = !state.archive)) }, Modifier.expandedState(state.archive)) {
            Text(labels("allCoverage") + " · " + reports.size)
            DisclosureMark(state.archive)
        }
    }
}

@Composable
internal fun ReaderNetwork(story: Story, edition: Edition, language: String, open: (String) -> Unit) {
    val index = remember(edition) { TopicIndex(edition.events, "", edition.editorial) }
    val links = index.byStory[story.id]?.takeIf { it.isNotEmpty() } ?: return
    var expanded by rememberSaveable(story.id) { mutableStateOf(false) }
    var state by rememberSaveable(story.id, stateSaver = MapSelection.saver) {
        mutableStateOf(index.timeline(story, links.first()))
    }
    val color = connectionColor()
    TextButton({ expanded = !expanded }, Modifier.expandedState(expanded).drawBehind {
        val x = 1.dp.toPx()
        drawLine(color, Offset(x,0f), Offset(x,size.height),2.dp.toPx())
        drawCircle(color,4.dp.toPx(),Offset(x,center.y))
    }, contentPadding = PaddingValues(horizontal = 16.dp)) {
        Text(EditionLabels(language)("reason_coverage") + " · " + links.size, color = color)
        DisclosureMark(expanded)
    }
    if (!expanded) return
    val root = index.roots.find { it.key == state.edge } ?: return
    val read: (String) -> Unit = { if (it == story.id) expanded = false else open(it) }
    NetworkView(root, index, state, language, update = { state = it }, move = { state = it }, open = read, reading = story.id)
    if (state.archive) {
        val nodes = remember(root) { reportBranches(root.lead, root.members) }
        EventHeading(root, nodes, language)
        nodes.forEachIndexed { i, node ->
            ReportBranch(node, i == nodes.lastIndex, node.lead.title) { read(node.lead.id) }
        }
    }
}
