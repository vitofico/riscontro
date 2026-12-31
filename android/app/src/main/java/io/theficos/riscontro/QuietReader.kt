package io.theficos.riscontro

import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlin.math.abs

@Composable
internal fun QuietEntry(plan:QuietPlan, language:String, start:()->Unit) {
    val labels = EditionLabels(language)
    if (plan.parts.isEmpty()) return
    val count = plan.parts.size
    val minutes = remember(plan) { plan.minutes }
    Surface(shape = MaterialTheme.shapes.medium, color = MaterialTheme.colorScheme.primaryContainer,
        modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp), onClick = start) {
        Row(Modifier.padding(16.dp),verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(labels(if (plan.changes) "sinceRead" else "quiet"),style = MaterialTheme.typography.titleLarge)
                Text("$count " + labels(if (count == 1) "eventOne" else "eventMany") + " · $minutes min",
                    style = MaterialTheme.typography.labelLarge)
            }
            Text("→",style = MaterialTheme.typography.headlineSmall)
        }
    }
}

@Composable
internal fun QuietReader(plan:QuietPlan, snapshot:Snapshot, reader:Reader, close:()->Unit) {
    val labels = EditionLabels(snapshot.editionLanguage)
    var event by remember { mutableIntStateOf(0) }
    var step by remember { mutableIntStateOf(0) }
    val part = plan.parts.getOrNull(event)
    val completed = remember { mutableSetOf<Int>() }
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
                    val scroll = rememberScrollState()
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
                    }
                    val count = labels("quietEvent") + " " + (event+1) + "/" + plan.parts.size +
                        if (part.steps.size > 1) "  ·  " + labels("quietStep") + " " + (step+1) + "/" + part.steps.size else ""
                    Text(count, style = MaterialTheme.typography.labelMedium)
                    LinearProgressIndicator(progress = { (event + (step+1f)/part.steps.size) / plan.parts.size },
                        modifier = Modifier.padding(vertical = 12.dp).fillMaxWidth())
                    Column(Modifier.weight(1f).fillMaxWidth().semantics { paneTitle = story.title }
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
                            .filter(String::isNotBlank).joinToString(" · "),style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary)
                        Text(story.title,Modifier.semantics { heading() },style = MaterialTheme.typography.headlineLarge)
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
                        story.insight?.let { VerificationLine(it.check, reports.associateBy { s -> s.id }) }
                        if (reports.isNotEmpty()) {
                            TextButton({ sources = !sources }, Modifier.expandedState(sources)) {
                                Text(labels("quietInfo") + " · " + reports.size)
                                DisclosureMark(sources)
                            }
                            if (sources) reports.forEach { Report(it) }
                        }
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

@Composable
internal fun Questions(reader: Reader, snapshot: Snapshot, story: Story? = null) {
    val events = snapshot.edition?.events ?: return
    val labels = EditionLabels(snapshot.editionLanguage)
    val saved = snapshot.questions
    if (story == null && saved.isEmpty()) return
    var show by remember(story?.id) { mutableStateOf(false) }
    val rows = remember(events,story,saved) {
        val watches = if (story == null) saved else questionLabels.keys.map { kind ->
            saved.find { it.kind == kind && it.matches(story) } ?: FollowedQuestion(story.id, story.episode?.key, kind)
        }
        watches.filter { it.kind in questionLabels }.map { it to it.resolve(events) }
            .sortedByDescending { it.second.report != null }
    }
    val answered = rows.count { it.second.report != null }
    Column(Modifier.fillMaxWidth()) {
        TextButton({ show = !show }, Modifier.expandedState(show)) {
            Text(if (story == null) labels("qMine") + " · " + saved.size +
                if (answered > 0) " · " + labels("qAnswer") + " " + answered else ""
                else labels("qFollow"), Modifier.weight(1f,fill=false))
            DisclosureMark(show)
        }
        if (show) {
            Text(labels("qNote"), style = MaterialTheme.typography.bodySmall)
            if (saved.size >= 40) Text(labels("qLimit"))
            rows.forEach { (question,resolution) ->
                val followed = question in saved
                HorizontalDivider(Modifier.padding(vertical=10.dp))
                if (story == null) Text(resolution.story?.title ?: labels("qMissing"), style = MaterialTheme.typography.labelLarge)
                Text(labels(questionLabels.getValue(question.kind)),style = MaterialTheme.typography.titleMedium)
                val report = resolution.report
                if (report != null) {
                    Text(labels("qAnswer") + " · " + displayDay(report.date), color = MaterialTheme.colorScheme.primary)
                    Text(resolution.quote.orEmpty())
                    if (report.url.isEmpty()) Text(report.outlet) else OriginalLink(report,byline=true)
                } else if (followed) Text(labels("qWait"),style = MaterialTheme.typography.bodyMedium)
                if (followed || report == null) {
                    TextButton({ reader.question(snapshot.session?.id,question,!followed) }, enabled = followed || saved.size < 40) {
                        Text(labels(if (followed) "qOff" else "qOn"))
                    }
                }
            }
        }
    }
}
