package io.theficos.riscontro

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

internal fun writeExport(output: java.io.OutputStream, html: String) {
    output.bufferedWriter(Charsets.UTF_8).use { it.write(html) }
}

internal fun exportName(day: java.time.LocalDate) = "riscontro-$day.html"

internal fun Snapshot.staleExports(request: ExportRequest): Set<String> {
    if (session != request.session) return request.versions.keys
    val available = (edition?.events.orEmpty() + archived).distinctBy { it.id }.associateBy { it.id }
    return request.versions.filter { (id, version) ->
        val story = available[id]
        story == null || !story.saved(profile) || story.version != version
    }.keys
}

internal class ExportRequest(val session: Session, val versions: Map<String, Int>, val language: String)

// Resolve again under the reader lock after the user returns from the document picker.
internal fun Snapshot.resolveExport(request: ExportRequest): List<Story>? {
    if (session != request.session || request.versions.isEmpty() ||
        (editionLanguage.isNotEmpty() && editionLanguage != request.language) ||
        (profile.language.isNotEmpty() && profile.language != request.language)) return null
    val available = (edition?.events.orEmpty() + archived).distinctBy { it.id }.associateBy { it.id }
    return request.versions.map { (id, version) ->
        available[id]?.takeIf { it.saved(profile) && it.version == version } ?: return null
    }
}

internal fun Snapshot.recordExport(stories: List<Story>): Map<String, Int> {
    val saved = profile.saved.toSet()
    val result = exportedVersions.filterKeys { it in saved }.toMutableMap()
    for (story in stories) for (id in story.aliases + story.id) if (id in saved) {
        result.remove(id)
        result[id] = story.version
    }
    return result.entries.toList().takeLast(500).associate { it.key to it.value }
}

internal fun Story.needsExport(history: Map<String, Int>) =
    (aliases + id).none { history[it] == version }

internal fun exportMatches(stories: List<Story>, query: String): List<Story> {
    val terms = words(query).split(" ")
    if (terms == listOf("")) return stories
    return stories.filter { story ->
        val text = words(story.title + " " + story.sources.filterNot { it.social }.joinToString(" ") { it.outlet })
        terms.all { it in text }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SavedExport(stories: List<Story>, snapshot: Snapshot, reader: Reader, busy: Boolean, openStory: (String) -> Unit = {}) {
    val session = snapshot.session ?: return
    val language = LocalReaderResources.current.configuration.locales[0].language
    var visible by remember(session) { mutableStateOf(reader.pendingExport.value?.session == session) }
    var noPicker by remember(session) { mutableStateOf(false) }
    var stale by remember(session) { mutableStateOf(emptySet<String>()) }
    var pending by reader.pendingExport
    var status by remember(session) { mutableIntStateOf(0) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/html")) { uri ->
        val request = pending
        pending = null
        if (uri != null && request != null) {
            stale = snapshot.staleExports(request)
            if (request.language != language || snapshot.resolveExport(request) == null) {
                status = if (stale.isEmpty()) R.string.export_locale_changed else R.string.export_selection_changed
                visible = true
                reader.discardExport(uri)
                return@rememberLauncherForActivityResult
            }
            reader.exportSaved(request, uri) { success ->
                status = if (success) R.string.export_success else R.string.export_failure
                if (success) visible = false
            }
        } else if (uri != null) {
            status = R.string.export_failure
            reader.discardExport(uri)
        }
    }
    OutlinedButton({ visible = true; status = 0 }, Modifier.padding(horizontal = 16.dp)) {
        Text(tr(R.string.export_choose) + " · " + stories.size)
    }
    if (!visible && status != 0) Text(tr(status), Modifier.padding(horizontal = 16.dp)
        .semantics { liveRegion = LiveRegionMode.Polite })
    if (!visible) return
    var query by remember { mutableStateOf("") }
    var ids by remember(session) { mutableStateOf(pending?.takeIf { it.session == session }?.versions?.keys ?: stories.map { it.id }.toSet()) }
    val matches = remember(stories, query) { exportMatches(stories, query) }
    val selected = stories.filter { it.id in ids }
    val included = matches.count { it.id in ids }
    val reports = selected.flatMap { it.sources }.filterNot { it.social }.distinctBy { it.id }.size
    ModalBottomSheet(onDismissRequest = { visible = false }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp).imePadding()) {
            LazyColumn(Modifier.weight(1f, fill = false)) {
                item {
                    Text(tr(R.string.export_choose), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                    SearchField(query, R.string.export_search) { query = it }
                    if (query.isNotBlank()) Text(tr(R.string.export_hidden, matches.size, selected.size - included),
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
                    Row {
                        TextButton({ ids += matches.map { it.id } }, Modifier.weight(1f), enabled = included < matches.size) {
                            Text(tr(R.string.export_include))
                        }
                        TextButton({ ids -= matches.map { it.id }.toSet() }, Modifier.weight(1f), enabled = included > 0) {
                            Text(tr(R.string.export_exclude))
                        }
                    }
                    TextButton({
                        query = ""
                        ids = stories.filter { it.needsExport(snapshot.exportedVersions) }.map { it.id }.toSet()
                    }) { Text(tr(R.string.export_fresh)) }
                    if (matches.isEmpty()) Text(tr(R.string.search_none))
                }
                if (noPicker) item { Text(tr(R.string.no_picker)) }
                    if (noPicker) items(selected, key = { "fallback-" + it.id }) { story ->
                        TextButton({ visible = false; openStory(story.id) }) { Text(story.title) }
                    }
                items(matches, key = { it.id }) { story ->
                    val checked = story.id in ids
                    Row(Modifier.fillMaxWidth().toggleable(checked, role = Role.Checkbox) {
                        ids = if (it) ids + story.id else ids - story.id
                    }.heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked, null)
                        Column(Modifier.padding(8.dp)) {
                            Text(story.title)
                            if (story.id in stale) Text(tr(R.string.story_changed), color = MaterialTheme.colorScheme.error)
                            Text(listOfNotNull(displayDay(story.localDay()), story.sources.firstOrNull { !it.social }?.outlet)
                                .filter(String::isNotBlank).joinToString(" · "), style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
            Text(tr(R.string.export_notice), style = MaterialTheme.typography.bodySmall)
            if (status != 0) Text(tr(status), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Text(tr(R.string.export_count, selected.size, stories.size, reports),
                Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton({ visible = false }) { Text(tr(R.string.close)) }
                Button({
                    status = 0
                    stale = emptySet()
                    pending = ExportRequest(session, selected.associate { it.id to it.version }, language)
                    try {
                        launcher.launch(exportName(java.time.LocalDate.now()))
                    } catch (_: android.content.ActivityNotFoundException) {
                        pending = null
                        noPicker = true
                        status = R.string.export_failure
                    }
                }, enabled = selected.isNotEmpty() && !busy && pending == null) { Text(tr(R.string.export_file)) }
            }
        }
    }
}
