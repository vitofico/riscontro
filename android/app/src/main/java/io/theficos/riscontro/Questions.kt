package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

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
