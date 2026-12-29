package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.pm.PackageInfoCompat
import java.util.Locale

@Composable
internal fun periods(@androidx.annotation.StringRes zero: Int) = linkedMapOf(
    "0" to tr(zero), "1" to tr(R.string.day_one), "7" to tr(R.string.day_seven), "30" to tr(R.string.day_month))

internal fun validSettingNumber(value: String, ceiling: Int): Boolean =
    value.length in 1..ceiling.toString().length && value.all { it in '0'..'9' } &&
        (value.toIntOrNull() ?: -1) in 0..ceiling

internal fun languageName(tag: String): String {
    val locale = Locale.forLanguageTag(tag)
    return locale.getDisplayLanguage(locale).replaceFirstChar { it.titlecase(locale) }.ifEmpty { tag }
}

@Composable
internal fun ReaderSettings(
    reader: Reader, screen: Screen, visible: Boolean, close: () -> Unit,
    retryChanges: () -> Unit = { reader.edit() },
    notifications: @Composable () -> Unit
) {
    val snapshot = screen.snapshot
    val session = snapshot.session ?: return
    val profile = snapshot.profile
    val followsDevice = snapshot.followSystem == true || profile.language !in languages
    val edition = snapshot.edition
    val budget = edition?.budget
    val sources = edition?.sources
    // Keep unsent changes through a notification detour, scoped to Newspaper's session key.
    var limitDraft by rememberSaveable { mutableStateOf<String?>(null) }
    var autoDraft by rememberSaveable { mutableStateOf<String?>(null) }
    var mutedDraft by rememberSaveable { mutableStateOf<List<String>?>(null) }
    if (!visible) return
    val limit = limitDraft ?: budget?.limit?.toString().orEmpty()
    val automatic = autoDraft ?: budget?.automatic?.toString().orEmpty()
    val budgetDirty = budget != null && (limit.toIntOrNull() != budget.limit || automatic.toIntOrNull() != budget.automatic)
    val muted = mutedDraft ?: sources?.muted.orEmpty()
    val sourcesDirty = sources != null && muted.toSet() != sources.muted.toSet()
    val dirty = budgetDirty || sourcesDirty
    var reset by rememberSaveable { mutableStateOf(false) }
    var logout by rememberSaveable { mutableStateOf(false) }
    var filter by rememberSaveable { mutableStateOf("") }
    var outletFilter by rememberSaveable { mutableStateOf("") }
    var expanded by rememberSaveable { mutableIntStateOf(0) }
    var wasPending by rememberSaveable { mutableStateOf(false) }
    var saved by remember { mutableStateOf(false) }
    var saving by rememberSaveable { mutableIntStateOf(0) }

    fun discardBudget() { limitDraft = null; autoDraft = null }
    fun discardAll() { discardBudget(); mutedDraft = null }
    fun dismiss() {
        if (dirty) reset = true else { discardAll(); close() }
    }

    LaunchedEffect(snapshot.edits) { if (snapshot.edits.isNotEmpty()) wasPending = true }
    LaunchedEffect(screen.busy, screen.problem, saving, budgetDirty, sourcesDirty) {
        if (!screen.busy && saving != 0) {
            if (screen.problem != null) saving = 0
            else if ((saving == R.string.ai_settings && !budgetDirty) || (saving == R.string.publishers && !sourcesDirty)) {
                if (saving == R.string.ai_settings) discardBudget() else mutedDraft = null
                saved = true
                saving = 0
            }
        }
    }

    val context = LocalContext.current
    val installed = remember(context) { context.packageManager.getPackageInfo(context.packageName, 0) }
    val version = tr(R.string.app_version, installed.versionName.orEmpty(), PackageInfoCompat.getLongVersionCode(installed).toString())
    val title = tr(R.string.settings)
    Dialog(onDismissRequest = ::dismiss, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        Surface(Modifier.fillMaxSize().semantics { paneTitle = title }) {
            Box(Modifier.safeDrawingPadding().imePadding(), contentAlignment = Alignment.TopCenter) {
                Column(Modifier.widthIn(max = 720.dp).fillMaxSize().padding(horizontal = 16.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(title, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
                        TextButton({ dismiss() }) { Text(tr(R.string.close)) }
                    }
                    if (screen.busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                    val pending = snapshot.edits.size
                    val status = when {
                        screen.retryEdits.isNotEmpty() -> tr(R.string.vault_unsaved)
                        screen.problem != null -> tr(screen.problem)
                        dirty -> tr(R.string.draft)
                        pending > 0 -> tr(R.string.pending_edits, pending)
                        saved -> tr(R.string.settings_saved)
                        wasPending -> tr(R.string.sync_done)
                        else -> null
                    }
                    if (status != null) Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(status, Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                            style = MaterialTheme.typography.bodyMedium,
                            color = if (screen.problem != null) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary)
                        if (screen.retryEdits.isNotEmpty()) TextButton(retryChanges, enabled = !screen.busy) {
                            Text(tr(R.string.retry_preferences))
                        } else if (pending > 0 || screen.problem != null) TextButton({ reader.refresh() }, enabled = !screen.busy) {
                            Text(tr(R.string.sync_now))
                        }
                    }
                    val scroll = rememberScrollState()
                    LaunchedEffect(filter) { if (filter.isNotEmpty()) scroll.scrollTo(0) }
                    Column(Modifier.weight(1f).verticalScroll(scroll).padding(vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        SearchField(filter, R.string.settings_search) { filter = it }
                        val sections = buildList<Pair<Int, String>> {
                            add(R.string.reading_language to (tr(R.string.system_language) + " " + languages.joinToString(" ") { languageName(it) }))
                            add(R.string.reading_order to listOf(tr(R.string.multi_priority), tr(R.string.multi_help), tr(R.string.pause_learning), tr(R.string.chronological),
                                localCountry("IT"), localCountry("ES"), localCountry("EU"), localCountry("WORLD"),
                                tr(R.string.pin_help), tr(R.string.pause_help), tr(R.string.keep_reading), tr(R.string.clear_reading)).joinToString(" "))
                            val labels = listOf(R.string.day_color, R.string.night_color, R.string.compact, R.string.narrow,
                                R.string.serif, R.string.sans, R.string.look_presets, R.string.defaults, R.string.display_mode) +
                                TextPreset.entries.map { it.label } + Mode.entries.map { it.label } +
                                Day.entries.map { it.label } + Night.entries.map { it.label }
                            val resources = LocalReaderResources.current
                            add(R.string.appearance to (tr(R.string.reading_size, LocalAppearance.current.size) + " " +
                                labels.joinToString(" ") { resources.getString(it) }))
                            add(R.string.notifications to listOf(tr(R.string.quiet), tr(R.string.only_corrections), tr(R.string.notification_cadence)).joinToString(" "))
                            if (budget != null) add(R.string.ai_settings to (tr(R.string.limit) + " " + tr(R.string.automatic)))
                            if (sources != null) add(R.string.publishers to sources.outlets.joinToString(" "))
                            add(R.string.account to listOf(session.name, session.origin, tr(R.string.logout), tr(R.string.sync_now),
                                version, tr(R.string.storage_size)).joinToString(" "))
                        }
                        val term = words(filter)
                        val strings = LocalReaderResources.current
                        val visibleSections = sections.filter { (label, extra) ->
                            term in words(strings.getString(label) + " " + extra)
                        }
                        if (visibleSections.isEmpty()) Text(tr(R.string.settings_empty),
                            Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                        visibleSections.forEach { (label, _) ->
                            key(label) {
                                val scope = when (label) {
                                    R.string.notifications, R.string.appearance -> R.string.device_only
                                    R.string.ai_settings, R.string.publishers -> R.string.server_setting
                                    else -> R.string.synced_setting
                                }
                                val changed = label == R.string.ai_settings && budgetDirty || label == R.string.publishers && sourcesDirty
                                val summary = when {
                                    changed -> tr(R.string.draft)
                                    label == R.string.reading_language -> if (followsDevice) tr(R.string.system_language) else languageName(profile.language)
                                    label == R.string.account -> session.name
                                    label == R.string.ai_settings && budget != null -> tr(R.string.budget, budget.spent, budget.limit)
                                    label == R.string.publishers && sources != null ->
                                        tr(R.string.active_sources, sources.outlets.count { it !in muted }, sources.outlets.size)
                                    else -> tr(scope)
                                }
                                val open = expanded == label
                                OutlinedCard(Modifier.fillMaxWidth()) {
                                    TextButton({ expanded = if (expanded == label) 0 else label },
                                        Modifier.fillMaxWidth().expandedState(open)) {
                                        Column(Modifier.weight(1f)) {
                                            Text(tr(label), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                                            Text(summary, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                        }
                                        Text(if (open) "−" else "+", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleLarge)
                                    }
                                    if (open) Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                        if (scope != R.string.server_setting && label != R.string.account && label != R.string.reading_language)
                                            Text(tr(scope) + " · " + tr(R.string.auto_save), style = MaterialTheme.typography.labelMedium)
                                        when (label) {
                                            R.string.reading_language -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                                Text(tr(R.string.system_help), Modifier.fillMaxWidth())
                                                FilterChip(followsDevice, { reader.useSystemLanguage() },
                                                    { Text(tr(R.string.system_language)) }, enabled = !screen.busy && !followsDevice)
                                                languages.forEach { lang ->
                                                    val active = !followsDevice && lang == profile.language
                                                    FilterChip(active, { reader.edit(Edit("language", lang)) },
                                                        { Text(languageName(lang)) }, enabled = !screen.busy && !active)
                                                }
                                            }
                                            R.string.appearance -> AppearanceControls()
                                            R.string.reading_order -> ReadingPreferences(reader, snapshot, !screen.busy)
                                            R.string.notifications -> notifications()
                                            R.string.account -> {
                                                SelectionContainer { Column { Text(session.origin); Text(version) } }
                                                if (edition != null) Text(tr(R.string.cache_hint))
                                                if (pending > 0) Text(tr(R.string.pending))
                                                OutlinedButton({ reader.refresh() }, enabled = !screen.busy) { Text(tr(R.string.sync_now)) }
                                                StorageEstimate(snapshot)
                                                TextButton({ logout = true }, enabled = !screen.busy) { Text(tr(R.string.logout)) }
                                            }
                                            R.string.ai_settings -> if (budget != null) {
                                                Text(tr(R.string.ai_help))
                                                edition?.usage?.let { Text(tr(R.string.cache_hits, it.cacheHits)) }
                                                NumberSetting(R.string.limit, limit, 1000, !screen.busy) { limitDraft = it; saved = false }
                                                NumberSetting(R.string.automatic, automatic, 100, !screen.busy) { autoDraft = it; saved = false }
                                                SaveSettings(budgetDirty, !screen.busy && validSettingNumber(limit, 1000) &&
                                                    validSettingNumber(automatic, 100), ::discardBudget) {
                                                    saving = label
                                                    reader.budget(limit.toInt(), automatic.toInt())
                                                }
                                            }
                                            R.string.publishers -> if (sources != null) {
                                                val valid = sources.outlets.any { !it.startsWith("@") && it !in muted }
                                                Text(tr(R.string.active_sources, sources.outlets.count { it !in muted }, sources.outlets.size))
                                                if (!valid) Text(tr(R.string.minimum_source),
                                                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.error)
                                                SaveSettings(sourcesDirty, valid && !screen.busy, { mutedDraft = null }) {
                                                    saving = label
                                                    reader.sources(muted)
                                                }
                                                SearchField(outletFilter, R.string.source_search) { outletFilter = it }
                                                val search = words(outletFilter)
                                                val matches = sources.outlets.filter { search in words(it) }
                                                TextButton({
                                                    mutedDraft = muted - matches.toSet()
                                                    saved = false
                                                }, enabled = !screen.busy && matches.any { it in muted }) {
                                                    Text(tr(if (search.isEmpty()) R.string.all_sources else R.string.select_matches))
                                                }
                                                if (matches.isEmpty()) Text(tr(R.string.settings_empty))
                                                matches.forEach { outlet ->
                                                    val checked = outlet !in muted
                                                    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                                        .toggleable(checked, enabled = !screen.busy, role = Role.Checkbox) {
                                                            mutedDraft = if (it) muted - outlet else muted + outlet
                                                            saved = false
                                                        }, verticalAlignment = Alignment.CenterVertically) {
                                                        Checkbox(checked, null, enabled = !screen.busy)
                                                        Text(outlet, style = MaterialTheme.typography.bodyMedium)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (logout || reset) AlertDialog(
            onDismissRequest = { logout = false; reset = false },
            title = { Text(tr(if (logout) R.string.logout else R.string.discard_changes)) },
            text = {
                Column {
                    if (logout) Text(tr(R.string.cache_hint))
                    if (logout && snapshot.edits.isNotEmpty()) Text(tr(R.string.pending_logout))
                    if (logout && dirty) Text(tr(R.string.discard_changes))
                }
            },
            confirmButton = { TextButton({
                discardAll()
                if (logout) reader.logout() else close()
                logout = false
                reset = false
            }, enabled = !screen.busy) { Text(tr(if (logout) R.string.logout else R.string.discard)) } },
            dismissButton = { TextButton({ logout = false; reset = false }) { Text(tr(R.string.keep_editing)) } }
        )
    }
}

@Composable
private fun ReadingPreferences(reader: Reader, snapshot: Snapshot, enabled: Boolean) {
    val profile = snapshot.profile
    Text(tr(R.string.pin_help))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("IT", "ES", "EU", "WORLD").forEach { country ->
            val pinned = country in profile.pins
            FilterChip(pinned, {
                reader.edit(Edit("pins", values = if (pinned) profile.pins - country else profile.pins + country))
            }, { Text(localCountry(country)) }, enabled = enabled)
        }
    }
    SettingSwitch(tr(R.string.chronological), profile.chronological, enabled) {
        reader.edit(Edit("chronological", enabled = it))
    }
    SettingSwitch(tr(R.string.pause_learning), profile.paused, enabled) {
        reader.edit(Edit("paused", enabled = it))
    }
    Text(tr(R.string.pause_help), style = MaterialTheme.typography.bodySmall)
    StudioMenu(tr(R.string.keep_reading), periods(R.string.retention_off), profile.retention.toString(), enabled) {
        reader.edit(Edit("retention", it))
    }
    var clearing by remember { mutableStateOf(false) }
    TextButton({ clearing = true }, enabled = enabled) { Text(tr(R.string.clear_reading)) }
    if (clearing) AlertDialog(onDismissRequest = { clearing = false },
        title = { Text(tr(R.string.clear_reading) + "?") },
        confirmButton = { TextButton({
            clearing = false
            reader.clearConversation()
            reader.clearAcross()
            reader.edit(Edit("clearReading", System.currentTimeMillis().toString()))
        }) { Text(tr(R.string.clear_reading)) } },
        dismissButton = { TextButton({ clearing = false }) { Text(tr(R.string.close)) } })
    HorizontalDivider()
    Text(tr(R.string.device_only), style = MaterialTheme.typography.labelMedium)
    SettingSwitch(tr(R.string.multi_priority), snapshot.multipleFirst, enabled) { reader.preferMultiple(it) }
    Text(tr(R.string.multi_help), style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun NumberSetting(label: Int, value: String, max: Int, enabled: Boolean, edit: (String) -> Unit) {
    val valid = validSettingNumber(value, max)
    OutlinedTextField(value, edit, Modifier.fillMaxWidth(), enabled = enabled, singleLine = true, isError = !valid,
        supportingText = {
            Text(if (valid) "0–$max" else tr(R.string.range_error, max), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }, label = { Text(tr(label)) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
}

@Composable
private fun SaveSettings(dirty: Boolean, valid: Boolean, discard: () -> Unit, save: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(save, enabled = dirty && valid) { Text(tr(R.string.save)) }
        if (dirty) TextButton(discard) { Text(tr(R.string.discard)) }
    }
}

@Composable
private fun StorageEstimate(snapshot: Snapshot) {
    var requested by remember { mutableStateOf(false) }
    TextButton({ requested = !requested }, Modifier.expandedState(requested)) { Text(tr(R.string.storage_size)) }
    if (requested) {
        val context = LocalContext.current
        if (context.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0)
            Text(tr(R.string.refresh_recoveries) + " · " + recoveryCount.get() + " / " + conditionalCount.get())
        val sizes by produceState<List<Long>?>(null, snapshot) {
            value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.Default) { snapshot.retainedBytes() }
        }
        sizes?.let { values ->
            val labels = listOf(R.string.size_current, R.string.size_archived, R.string.size_preferences)
            values.forEachIndexed { index, count ->
                Text(tr(labels[index]) + " ≈ " + android.text.format.Formatter.formatFileSize(context, count))
            }
        }
    }
}
