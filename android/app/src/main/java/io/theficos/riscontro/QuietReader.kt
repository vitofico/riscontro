package io.theficos.riscontro

import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlin.math.abs

@Composable
internal fun QuietEntry(plan:QuietPlan, language:String, edition:Boolean = false, start:()->Unit) {
    val labels = EditionLabels(language)
    if (plan.parts.isEmpty()) return
    val count = plan.parts.size
    val minutes = remember(plan) { plan.minutes }
    val colors = MaterialTheme.colorScheme
    Surface(shape = MaterialTheme.shapes.medium,
        color = if (plan.changes || edition) colors.primaryContainer else colors.surfaceVariant,
        modifier = Modifier.fillMaxWidth().padding(top = 8.dp), onClick = start) {
        Row(Modifier.padding(end = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Image(painterResource(R.drawable.quiet_hills), null, Modifier.size(88.dp, 56.dp),
                contentScale = ContentScale.Crop, alignment = Alignment.CenterStart)
            Column(Modifier.weight(1f).padding(vertical = 5.dp)) {
                Text(labels(if (plan.changes) "sinceRead" else if (edition) "readEdition" else "quiet"), style = MaterialTheme.typography.titleMedium)
                Text("$count " + labels(if (count == 1) "eventOne" else "eventMany") + " · $minutes min",
                    style = MaterialTheme.typography.labelMedium)
            }
            Text("→", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
        }
    }
}

// Keep the frozen selection and its position in memory only. Restoring from the
// current unread list would skip ahead when a completed event leaves the list.
internal class QuietSession(val plan: QuietPlan, snapshot: Snapshot) {
    private val readerId = snapshot.session?.id
    private val origin = snapshot.session?.origin
    private val language = snapshot.editionLanguage
    private val retention = snapshot.profile.retention
    private val paused = snapshot.profile.paused
    private val cleared = snapshot.profile.clearAt
    private val muted = snapshot.edition?.sources?.muted
    fun matches(current: Snapshot) = readerId != null && readerId == current.session?.id &&
        origin == current.session?.origin && language == current.editionLanguage &&
        paused == current.profile.paused && cleared == current.profile.clearAt &&
        retention == current.profile.retention && muted == current.edition?.sources?.muted

    var event by mutableIntStateOf(0)
    var step by mutableIntStateOf(0)
    val completed = mutableSetOf<Int>()
    // A detail detour must preserve both this step and the original article trail.
    var returnTo by mutableStateOf<Pair<String?, List<String>>?>(null)
    var offset = 0
}

@Composable
internal fun QuietReader(session: QuietSession, snapshot: Snapshot, reader: Reader,
    open: (String) -> Unit, close: () -> Unit) {
    val labels = EditionLabels(snapshot.editionLanguage)
    val plan = session.plan
    var event by session::event
    var step by session::step
    val part = plan.parts.getOrNull(event)
    val completed = session.completed
    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize()) {
            Column(Modifier.safeDrawingPadding().widthIn(max = 660.dp).fillMaxHeight().padding(horizontal = 20.dp)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(labels(if (plan.changes) "sinceRead" else "quiet"), Modifier.weight(1f),
                        style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
                    TextButton(close) { Text(labels("quietExit")) }
                }
                if (part == null) {
                    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
                        verticalArrangement = Arrangement.Center) {
                        Image(painterResource(R.drawable.quiet_hills),null,Modifier.fillMaxWidth().aspectRatio(3.6f))
                        Text(labels(if (plan.changes) "caught" else "quietDone"),Modifier.padding(vertical=20.dp).semantics { heading() },
                            style = MaterialTheme.typography.headlineLarge)
                        if (plan.changes) Text(labels("allChanges"))
                        Button(close,Modifier.padding(vertical=20.dp)) { Text(labels("quietBack")) }
                    }
                } else key(event, step) {
                    val story = part.steps[step]
                    val last = step == part.steps.lastIndex
                    val final = last && event == plan.parts.lastIndex
                    var reached by remember { mutableStateOf(false) }
                    var endVisible by remember { mutableStateOf(false) }
                    val scroll = rememberScrollState(session.offset)
                    var sources by remember { mutableStateOf(false) }
                    val focused = LocalWindowInfo.current.isWindowFocused
                    var resumed by remember { mutableStateOf(false) }
                    LifecycleResumeEffect(Unit) {
                        resumed = true
                        onPauseOrDispose { resumed = false }
                    }
                    val atEnd = endVisible || (scroll.viewportSize > 0 && !scroll.canScrollForward)
                    LaunchedEffect(atEnd, focused, resumed) {
                        if (atEnd && focused && resumed) {
                            reached = true
                            if (last && completed.add(event)) {
                                val edits = part.completion(snapshot)
                                if (edits.isNotEmpty()) reader.edit(*edits.toTypedArray())
                            }
                        }
                    }
                    fun move(forward:Boolean) {
                        if (forward) {
                            if (!reached) return
                            if (last) { event++; step = 0 } else step++
                        } else if (step > 0) step--
                        else if (event > 0) { event--; step = plan.parts[event].steps.lastIndex }
                        session.offset = 0
                    }
                    val count = labels("quietEvent") + " " + (event+1) + "/" + plan.parts.size +
                        if (part.steps.size > 1) "  ·  " + labels("quietStep") + " " + (step+1) + "/" + part.steps.size else ""
                    Text(count, style = MaterialTheme.typography.labelMedium)
                    LinearProgressIndicator(progress = { (event + (step+1f)/part.steps.size) / plan.parts.size },
                        modifier = Modifier.padding(vertical = 12.dp).fillMaxWidth())
                    Column(Modifier.weight(1f).fillMaxWidth().semantics { paneTitle = story.editionHeadline }
                        .pointerInput(event, step) {
                            var distance = 0f
                            detectHorizontalDragGestures(onDragStart = { distance = 0f }, onDragEnd = {
                                if (abs(distance) > 60.dp.toPx()) move(distance < 0)
                            }) { _, delta -> distance += delta }
                        }.verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                        val art = when (story.country) {
                            "IT" -> R.drawable.quiet_it
                            "ES" -> R.drawable.quiet_es
                            else -> R.drawable.quiet_hills
                        }
                        Image(painterResource(art), null, Modifier.fillMaxWidth().aspectRatio(3.6f))
                        Text(listOf(localCountry(story.country),story.topic,displayDay(story.date))
                            .filter(String::isNotBlank).distinct().joinToString(" · "),style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary)
                        Text(story.editionHeadline,Modifier.semantics { heading() },style = MaterialTheme.typography.headlineLarge)
                        val text = story.quietText()
                        if (story.insight?.brief != null) Text(tr(R.string.desk_summary), style = MaterialTheme.typography.labelLarge)
                        if (text.isNotBlank()) {
                            val body = MaterialTheme.typography.bodyLarge
                            Text(text, style = body.copy(fontSize = body.fontSize * 1.12f, lineHeight = body.lineHeight * 1.17f))
                        }
                        HorizontalDivider(Modifier.onGloballyPositioned { endVisible = it.boundsInWindow().height > 0f })
                        val reports = remember(story) {
                            part.members.filter { it.id == story.id || it.episode?.step == story.episode?.step }
                                .flatMap { it.sources }.filterNot { it.context_only || it.social }.distinctBy { it.id }
                        }
                        story.insight?.let { VerificationLine(it.check, reports.associateBy { s -> s.id }, headline = if (it.check.fact == story.title) story.title else story.editionHeadline,
                            events = snapshot.edition?.events, shownText = text, scoped = !it.edition?.detail.isNullOrEmpty()) }
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton({ session.offset = scroll.value; open(story.id) }) {
                                Text(labels("openStory"))
                            }
                            if (reports.isNotEmpty()) TextButton({ sources = !sources }, Modifier.expandedState(sources)) {
                                Text(labels("quietInfo") + " · " + reports.size)
                                DisclosureMark(sources)
                            }
                        }
                        if (sources) reports.forEach { Report(it) }
                    }
                    HorizontalDivider()
                    Row(Modifier.fillMaxWidth().padding(vertical=8.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                        TextButton({ move(false) },enabled = event > 0 || step > 0) { Text(labels("quietPrev")) }
                        Button({ move(true) },enabled = reached) { Text(labels(if (final) "quietEnd" else "quietNext")) }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Questions(reader: Reader, snapshot: Snapshot, story: Story? = null, open: ((String) -> Unit)? = null) {
    val events = snapshot.edition?.events ?: return
    val labels = EditionLabels(snapshot.editionLanguage)
    val saved = snapshot.questions
    if (story == null && saved.isEmpty()) return
    var show by rememberSaveable(story?.id) { mutableStateOf(false) }
    val rows = remember(events, story, saved, show) {
        if (story != null && !show) emptyList() else {
            val watches = if (story == null) saved else questionLabels.keys.map { kind ->
                saved.find { it.kind == kind && it.matches(story) } ?: FollowedQuestion(story.id, story.episode?.key, kind)
            }
            watches.filter { it.kind in questionLabels }.map { it to it.resolve(events) }
                .sortedByDescending { it.second.report != null }
        }
    }
    val answered = rows.count { it.second.report != null }
    val title = if (story == null) labels("qMine") + " · " + saved.size +
        if (answered > 0) " · " + labels("qAnswer") + " " + answered else ""
        else labels("qFollow")
    TextButton({ show = true }) { Text(title) }
    if (!show) return
    ModalBottomSheet(onDismissRequest = { show = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        LazyColumn(Modifier.fillMaxWidth().padding(horizontal = 20.dp),
            contentPadding = PaddingValues(bottom = 20.dp)) {
            item {
                Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                Text(labels("qNote"), Modifier.padding(vertical = 8.dp), style = MaterialTheme.typography.bodyMedium)
                if (saved.size >= 40) Text(labels("qLimit"))
            }
            items(rows) { (question, resolution) ->
                val followed = question in saved
                val target = resolution.story
                val prompt = labels(questionLabels.getValue(question.kind))
                HorizontalDivider(Modifier.padding(vertical = 10.dp))
                if (story == null) {
                    if (target != null && open != null) {
                        TextButton({ show = false; open(target.id) }, contentPadding = PaddingValues(0.dp)) {
                            Text(target.title, style = MaterialTheme.typography.titleMedium)
                        }
                    } else Text(labels("qMissing"), style = MaterialTheme.typography.labelLarge)
                }
                Text(prompt, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                val report = resolution.report
                if (report != null) {
                    Text(labels("qAnswer") + " · " + displayDay(report.date), color = MaterialTheme.colorScheme.primary)
                    Text(resolution.quote.orEmpty())
                    if (report.url.isEmpty()) Text(report.outlet) else OriginalLink(report, byline = true)
                } else if (followed) Text(labels("qWait"), style = MaterialTheme.typography.bodyMedium)
                if (followed || report == null) {
                    val action = labels(if (followed) "qOff" else "qOn")
                    val name = listOfNotNull(action, prompt, if (story == null) target?.title else null).joinToString(" · ")
                    TextButton({ reader.question(snapshot.session?.id, question, !followed) },
                        Modifier.semantics { contentDescription = name }, enabled = followed || saved.size < 40) {
                        Text(action)
                    }
                }
            }
        }
    }
}
