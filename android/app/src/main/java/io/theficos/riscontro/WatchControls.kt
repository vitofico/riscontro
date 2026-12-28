package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.semantics.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import java.util.Calendar
import androidx.lifecycle.compose.LifecycleResumeEffect

@Composable
internal fun WatchControls(reader: Reader, screen: Screen) {
    val profile = screen.snapshot.profile
    var phrase by remember { mutableStateOf("") }
    val name = phrase.trim()
    val reason = when {
        name.isNotEmpty() && !validWatch(name) -> R.string.watch_invalid
        name.isNotEmpty() && profile.watch.any { words(it) == words(name) } -> R.string.watch_duplicate
        profile.watch.size >= 30 -> R.string.watch_full
        else -> null
    }
    var expanded by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().padding(16.dp)) {
        Text(tr(R.string.watch_help), style = MaterialTheme.typography.bodyMedium)
        OutlinedTextField(phrase, { phrase = it }, Modifier.fillMaxWidth(), singleLine = true,
            label = { Text(tr(R.string.phrase)) },
            supportingText = {
                if (reason != null) Text(tr(reason), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                else Text("${name.codePointCount(0, name.length)}/64")
            }, isError = reason != null)
        TextButton({
            reader.edit(Edit("watch", name, true))
            phrase = ""
        }, enabled = !screen.busy && name.isNotEmpty() && reason == null) { Text(tr(R.string.follow)) }
        if (profile.watch.isNotEmpty()) TextButton({ expanded = !expanded }, Modifier.expandedState(expanded)) {
            Text(tr(R.string.watch) + " · " + profile.watch.size + "/30")
        }
        if (expanded) profile.watch.forEach { item ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(item, Modifier.weight(1f))
                var show by remember(item) { mutableStateOf(false) }
                TextButton({ show = !show }, Modifier.expandedState(show)) { Text(tr(R.string.watch_options)) }
                if (show) WatchDialog(item, profile.watchRules[item] ?: WatchRule(), { show = false }) {
                    reader.edit(Edit("watchRule", item, watchRule = it))
                    show = false
                }
                val action = tr(R.string.unfollow) + " · " + item
                TextButton({ reader.edit(Edit("watch", item, false)) },
                    Modifier.semantics { contentDescription = action }, enabled = !screen.busy) {
                    Text(tr(R.string.unfollow))
                }
            }
        }
        HorizontalDivider()
    }
}

@Composable
internal fun QuietControls(reader: Reader, hours: QuietHours) {
    SettingSwitch(tr(R.string.quiet), hours.enabled) { reader.quiet(hours.copy(enabled = it)) }
    if (!hours.enabled) return
    Row(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }) {
        Box(Modifier.weight(1f)) {
            PickHour(R.string.quiet_start, hours.start, hours.end) { reader.quiet(hours.copy(start = it)) }
        }
        Box(Modifier.weight(1f)) {
            PickHour(R.string.quiet_end, hours.end, hours.start) { reader.quiet(hours.copy(end = it)) }
        }
    }
    Text(tr(R.string.quiet_distinct), style = MaterialTheme.typography.bodySmall)
    Text(tr(R.string.quiet_help), style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun PickHour(label: Int, hour: Int, unavailable: Int, change: (Int) -> Unit) {
    var show by remember { mutableStateOf(false) }
    val format = android.text.format.DateFormat.getTimeFormat(LocalContext.current)
    fun display(value: Int) = format.format(Calendar.getInstance().apply {
        set(2026, Calendar.JANUARY, 15)
        set(Calendar.HOUR_OF_DAY, value)
        set(Calendar.MINUTE, 0)
    }.time)
    TextButton({ show = true }, Modifier.expandedState(show)) { Text(tr(label, display(hour))) }
    DropdownMenu(show, { show = false }) {
        for (h in 0..23) DropdownMenuItem({ Text(display(h)) },
            modifier = Modifier.semantics { selected = h == hour },
            trailingIcon = { if (h == hour) Text("✓", Modifier.clearAndSetSemantics {}) },
            onClick = { show = false; change(h) }, enabled = h != unavailable)
    }
}

@Composable
internal fun AcrossSearch(reader: Reader, screen: Screen, question: String, edit: (String) -> Unit) {
    val edition = screen.snapshot.edition
    val needsToken = edition?.managed != true
    val focus = LocalFocusManager.current
    var token by remember { mutableStateOf("") }
    LifecycleResumeEffect(Unit) { onPauseOrDispose { token = "" } }
    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (edition?.route == null) Text(tr(R.string.no_route)) else {
            val profile = screen.snapshot.profile
            var days by remember(profile.retention, profile.paused) { mutableIntStateOf(0) }
            if (!profile.paused && profile.retention > 0)
                StudioMenu(tr(R.string.my_readings), periods(R.string.current_news).filterKeys { it.toInt() <= profile.retention },
                    days.toString(), !screen.busy) { days = it.toInt(); reader.clearAcross() }
            if (days == 0) Text(tr(R.string.ask_all_help))
            val current = screen.snapshot.canDispatch(screen.snapshot)
            if (!current) Text(tr(R.string.refresh_language))
            AiNotice(screen.snapshot, needsToken)
            if (needsToken) Secret(token, { token = it }, R.string.token)
            OutlinedTextField(question, edit, Modifier.fillMaxWidth(), maxLines = 5, enabled = !screen.busy,
                isError = question.length > 1000, supportingText = { QuestionCounter(question) },
                label = { Text(tr(R.string.ask_all)) })
            Button({
                focus.clearFocus()
                reader.askAcross(question, token, days)
                token = ""
            }, enabled = current && !screen.busy && validQuestion(question) && (!needsToken || token.isNotBlank())) {
                Text(tr(R.string.send))
            }
        }
    }
}

@Composable
internal fun QuestionCounter(question: String) {
    if (question.length > 1000) Text(tr(R.string.question_limit), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    else Text("${question.length}/1000")
}

@Composable
private fun WatchDialog(name: String, initial: WatchRule, dismiss: () -> Unit, save: (WatchRule) -> Unit) {
    var rule by remember(name, initial) { mutableStateOf(initial) }
    var aliases by remember(name, initial) { mutableStateOf(initial.aliases.joinToString("; ")) }
    val list = aliases.split(";").map { it.trim() }.filter { it.isNotBlank() }
    val invalid = list.size > 5 || list.any { !validWatch(it) } || list.distinctBy(::words).size != list.size
    val dateError = rule.resume.isNotEmpty() && (rule.resume.length != 10 || runCatching { java.time.LocalDate.parse(rule.resume) }.isFailure)
    AlertDialog(onDismissRequest = dismiss, title = { Text(name) }, text = {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            SettingSwitch(tr(R.string.watch_accents), rule.accents) { rule = rule.copy(accents = it) }
            SettingSwitch(tr(R.string.watch_titles), rule.titles) { rule = rule.copy(titles = it) }
            Text(tr(R.string.watch_region))
            listOf("", "ES", "IT", "EU", "WORLD").forEach { code ->
                FilterChip(rule.country == code, { rule = rule.copy(country = code) }, { Text(code.ifEmpty { "—" }) })
            }
            OutlinedTextField(rule.resume, { rule = rule.copy(resume = it) }, singleLine = true,
                label = { Text(tr(R.string.watch_resume)) }, placeholder = { Text("YYYY-MM-DD") }, isError = dateError)
            OutlinedTextField(aliases, { aliases = it }, label = { Text(tr(R.string.watch_aliases)) }, isError = invalid)
        }
    }, confirmButton = {
        TextButton({ save(rule.copy(aliases = list)) }, enabled = !invalid && !dateError) { Text(tr(R.string.watch_save)) }
    }, dismissButton = { TextButton(dismiss) { Text(androidx.compose.ui.res.stringResource(android.R.string.cancel)) } })
}
