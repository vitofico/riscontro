package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.util.Locale

@Composable
internal fun WatchControls(reader: Reader, screen: Screen) {
    val profile = screen.snapshot.profile
    var phrase by remember { mutableStateOf("") }
    val name = phrase.trim()
    Column(Modifier.fillMaxWidth().padding(16.dp)) {
        Text(tr(R.string.watch_help), style = MaterialTheme.typography.bodyMedium)
        OutlinedTextField(phrase, { phrase = it }, Modifier.fillMaxWidth(), singleLine = true,
            label = { Text(tr(R.string.phrase)) },
            isError = name.isNotEmpty() && !validWatch(name))
        TextButton({
            reader.edit(Edit("watch", name, true))
            phrase = ""
        }, enabled = !screen.busy && validWatch(name) && profile.watch.size < 30 &&
            profile.watch.none { words(it) == words(name) }) { Text(tr(R.string.follow)) }
        profile.watch.forEach { item ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(item, Modifier.weight(1f))
                TextButton({ reader.edit(Edit("watch", item, false)) }, enabled = !screen.busy) {
                    Text(tr(R.string.unfollow))
                }
            }
        }
        HorizontalDivider()
    }
}

@Composable
internal fun QuietControls(reader: Reader, hours: QuietHours) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(tr(R.string.quiet), Modifier.weight(1f))
        Switch(hours.enabled, { reader.quiet(hours.copy(enabled = it)) })
    }
    if (!hours.enabled) return
    Row(Modifier.fillMaxWidth()) {
        Box(Modifier.weight(1f)) {
            PickHour(R.string.quiet_start, hours.start, hours.end) { reader.quiet(hours.copy(start = it)) }
        }
        Box(Modifier.weight(1f)) {
            PickHour(R.string.quiet_end, hours.end, hours.start) { reader.quiet(hours.copy(end = it)) }
        }
    }
    Text(tr(R.string.quiet_help), style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun PickHour(label: Int, hour: Int, unavailable: Int, change: (Int) -> Unit) {
    var show by remember { mutableStateOf(false) }
    fun display(value: Int) = String.format(Locale.ROOT, "%02d:00", value)
    TextButton({ show = true }) { Text(tr(label, display(hour))) }
    DropdownMenu(show, { show = false }) {
        for (h in 0..23) DropdownMenuItem({ Text(display(h)) },
            onClick = { show = false; change(h) }, enabled = h != unavailable)
    }
}

@Composable
internal fun AcrossSearch(reader: Reader, screen: Screen) {
    val edition = screen.snapshot.edition
    val needsToken = edition?.managed != true
    var token by remember { mutableStateOf("") }
    var question by remember { mutableStateOf("") }
    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (edition?.route == null) Text(tr(R.string.no_route)) else {
            Text(tr(R.string.ask_all_help))
            if (needsToken) Secret(token, { token = it }, R.string.token)
            OutlinedTextField(question, { question = it.take(1000) }, Modifier.fillMaxWidth(),
                label = { Text(tr(R.string.ask_all)) })
            Button({
                reader.askAcross(question, token)
                token = ""
            }, enabled = !screen.busy && question.isNotBlank() && (!needsToken || token.isNotBlank())) {
                Text(tr(R.string.send))
            }
        }
    }
}
