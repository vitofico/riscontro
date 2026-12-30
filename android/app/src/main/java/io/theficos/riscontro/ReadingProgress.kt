package io.theficos.riscontro

import android.os.SystemClock
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.delay
import kotlinx.serialization.Serializable
import java.text.DateFormat
import java.util.Date

@Serializable
data class Checkpoint(val at: Long, val version: Int, val item: Int, val offset: Int, val article: String? = null,
    val paragraph: Int = 0, val receipt: String? = null)

internal fun Snapshot.unfinished(story: Story): Checkpoint? {
    if (profile.paused) return null
    val local = checkpoints[story.id]?.takeIf { it.version == story.version }
    val remote = profile.places[story.id]?.takeIf { it.version == story.version && profile.retention > 0 &&
        it.at > System.currentTimeMillis() - profile.retention * 86400000L }
    val point = if (remote != null && (local == null || local.at < remote.at))
        Checkpoint(remote.at, remote.version, if (remote.receipt != null) 1 else 0, 0,
            remote.receipt, remote.paragraph, remote.receipt) else local
    return point?.takeIf { maxOf(story.lastCursor(profile)?.at ?: -1L, profile.clearAt ?: -1L) < it.at }
}

internal fun Snapshot.checkpoint(story: Story, point: Checkpoint): Snapshot {
    if (profile.paused || point.version != story.version) return this
    if (point.article == null && (story.lastCursor(profile)?.version == story.readingVersion ||
        unfinished(story)?.article != null)) return this
    return copy(checkpoints = (checkpoints + (story.id to point)).entries.sortedByDescending { it.value.at }
        .take(100).associate { it.key to it.value })
}

// Source and topic labels add no reading text. An alternate headline or an
// excerpt, even a short one, still uses the normal preview rules.
internal val Story.titleOnlyPreview: Boolean
    get() = title.isNotBlank() && headlineOnly && claims.isEmpty() &&
        (summary.isBlank() || summary_kind == "metadata")

internal class ActiveReading {
    private var elapsed = 0L
    var finished = false
        private set
    fun sample(delta: Long, atEnd: Boolean): Boolean {
        if (delta in 1..1500) elapsed += delta
        if (atEnd) finished = true
        return finished || elapsed >= 3000
    }
}

internal class ReadingArea {
    val paragraphs = sortedMapOf<Int, LayoutCoordinates>()
    fun mark(index: Int) = Modifier.onGloballyPositioned { paragraphs[index] = it }
    fun first() = paragraphs.entries.firstOrNull { it.value.isAttached && it.value.boundsInWindow().height >= 12f }?.key ?: 0
    var layout: LayoutCoordinates? = null
    val modifier = Modifier.onGloballyPositioned { layout = it }
}

@Composable
internal fun ObserveReading(reader: Reader, snapshot: Snapshot, story: Story, answer: Answer?,
    list: LazyListState, area: ReadingArea, blocked: Boolean) {
    val session = snapshot.session?.id
    val window = LocalWindowInfo.current
    var resumed by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) {
        resumed = true
        onPauseOrDispose { resumed = false }
    }
    val paused = snapshot.profile.paused
    val state = remember(area, paused, session) { ActiveReading() }
    // A refresh while reading must leave newly arrived developments pending.
    val atOpen = remember(story.id, story.version, session, paused) {
        story.eventSnapshot(snapshot.edition)
    }
    val current by rememberUpdatedState(snapshot)
    LaunchedEffect(state, blocked, resumed, session, window.isWindowFocused) {
        if (blocked || !resumed || !window.isWindowFocused || paused || session == null || state.finished) return@LaunchedEffect
        var last = SystemClock.elapsedRealtime()
        var active = last
        var previous = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
        var saved: Pair<Int, Int>? = null
        var lastSaved = 0L
        var unsaved: Checkpoint? = null
        try {
            while (!state.finished) {
                delay(100)
                val now = SystemClock.elapsedRealtime()
                val delta = now - last
                last = now
                val position = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
                if (previous != position) active = now
                previous = position
                val layout = area.layout?.takeIf { it.isAttached } ?: continue
                val visible = layout.boundsInWindow()
                if (now - active > 30000L || visible.height < 12f) continue
                val bottom = layout.localToWindow(Offset(0f, layout.size.height.toFloat())).y
                if (!state.sample(delta, bottom <= visible.bottom + 1f && bottom > visible.top)) continue
                if (state.finished) {
                    val edits = atOpen.filter {
                        current.unfinished(it) != null || it.lastCursor(current.profile)?.version != it.readingVersion
                    }.map { Edit("read", it.id, cursor = it.cursor()) }
                    if (edits.isNotEmpty()) reader.edit(*edits.toTypedArray())
                } else {
                    unsaved = if (position == saved) null else Checkpoint(System.currentTimeMillis(), story.version,
                        position.first, position.second, answer?.readingId, area.first(), answer?.receipt)
                    if (now - lastSaved >= 3000L) unsaved?.let {
                        reader.saveCheckpoint(session, story, it)
                        saved = position
                        lastSaved = now
                        unsaved = null
                    }
                }
            }
        } finally {
            // Closing the article or the app keeps the last place, without waiting for the next save.
            if (!state.finished) unsaved?.let { reader.saveCheckpoint(session, story, it) }
        }
    }
}

internal fun Story.newReports(cursor: Cursor): List<Source> =
    if (cursor.ids.size >= 32) emptyList() else sources.filter { !it.social && it.id !in cursor.ids }

@Composable
internal fun ReturnNews(story: Story, previous: Cursor, enabled: Boolean, changes: List<Claim>?, ask: () -> Unit) {
    val fresh = story.newReports(previous)
    val correction = story.claims.firstOrNull { claim ->
        claim.kind == "correction" && claim.sources.any { id -> fresh.any { it.id == id } } &&
            claim.sources.all { id -> story.sources.any { it.id == id } }
    }
    val colors = MaterialTheme.colorScheme
    Surface(color = if (correction == null) colors.secondaryContainer else colors.errorContainer,
        modifier = Modifier.fillMaxWidth().padding(top = 8.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val date = DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT,
                LocalReaderResources.current.configuration.locales[0]).format(Date(previous.at))
            Text(tr(R.string.read_since) + " · " + date, style = MaterialTheme.typography.labelLarge)
            if (fresh.isNotEmpty() && story.sources.any { it.id in previous.ids && !it.social }) {
                if (changes == null) TextButton(ask, enabled = enabled) { Text(tr(R.string.only_changes)) }
                else if (changes.isEmpty()) Text(tr(R.string.no_changes))
                else changes.forEach { claim ->
                    Text(claim.text)
                    story.sources.filter { it.id in claim.sources }.forEach { OriginalLink(it, byline = true) }
                }
            }
            if (correction != null) {
                Text(tr(R.string.correction), style = MaterialTheme.typography.labelMedium)
                Text(correction.text)
                story.sources.filter { it.id in correction.sources }.forEach { OriginalLink(it, byline = true) }
            } else if (fresh.isEmpty()) Text(tr(R.string.refine_updated))
            else {
                Text(tr(R.string.new_reports) + " · " + fresh.size, style = MaterialTheme.typography.labelMedium)
                fresh.take(2).forEach {
                    Text(passage(it.title, it.lang), style = MaterialTheme.typography.bodyLarge)
                    OriginalLink(it, byline = true)
                }
            }
        }
    }
}

internal fun Story.eventSnapshot(edition: Edition?): List<Story> {
    val key = episode?.key
    val known = edition?.events.orEmpty().filter {
        it.id != id && (if (key != null) it.episode?.key == key else edition?.live == false && it.id in timeline)
    }
    return known + this
}
