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
data class Checkpoint(val at: Long, val version: Int, val item: Int, val offset: Int, val article: String? = null)

internal fun Snapshot.unfinished(story: Story) = checkpoints[story.id]?.takeIf {
    !profile.paused && it.version == story.version && (story.lastCursor(profile)?.at ?: -1L) < it.at
}

internal fun Snapshot.checkpoint(story: Story, point: Checkpoint): Snapshot {
    if (profile.paused || point.version != story.version) return this
    if (point.article == null && (story.lastCursor(profile)?.version == story.readingVersion ||
        unfinished(story)?.article != null)) return this
    return copy(checkpoints = (checkpoints + (story.id to point)).entries.sortedByDescending { it.value.at }
        .take(100).associate { it.key to it.value })
}

internal class ActiveReading(chars: Int) {
    private val required = (chars * 28L).coerceIn(6000L, 60000L)
    private var elapsed = 0L
    var finished = false
        private set
    fun sample(delta: Long, atEnd: Boolean): Boolean {
        if (delta in 1..1500) elapsed += delta
        if (atEnd && elapsed >= required) finished = true
        return elapsed >= 3000
    }
}

internal class ReadingArea {
    var layout: LayoutCoordinates? = null
    val modifier = Modifier.onGloballyPositioned { layout = it }
}

@Composable
internal fun ObserveReading(reader: Reader, snapshot: Snapshot, story: Story, answer: Answer?,
    list: LazyListState, area: ReadingArea, blocked: Boolean, chars: Int) {
    val session = snapshot.session?.id
    val window = LocalWindowInfo.current
    var resumed by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) {
        resumed = true
        onPauseOrDispose { resumed = false }
    }
    val paused = snapshot.profile.paused
    val state = remember(area, paused) { ActiveReading(chars) }
    val current by rememberUpdatedState(snapshot)
    LaunchedEffect(state, blocked, resumed, session, window.isWindowFocused) {
        if (blocked || !resumed || !window.isWindowFocused || paused || session == null || state.finished) return@LaunchedEffect
        var last = SystemClock.elapsedRealtime()
        var active = last
        var previous = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
        var saved: Pair<Int, Int>? = null
        var lastSaved = 0L
        while (!state.finished) {
            delay(500)
            val now = SystemClock.elapsedRealtime()
            val delta = now - last
            last = now
            val position = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
            if (previous != position) active = now
            previous = position
            val layout = area.layout?.takeIf { it.isAttached } ?: continue
            val visible = layout.boundsInWindow()
            if (now - active > 30000L || visible.height < 12f || list.isScrollInProgress) continue
            val bottom = layout.localToWindow(Offset(0f, layout.size.height.toFloat())).y
            if (!state.sample(delta, bottom <= visible.bottom + 1f)) continue
            if (state.finished) {
                val partial = current.unfinished(story)
                // Once the article expires, a free preview can finish the story again.
                if (partial != null || story.lastCursor(current.profile)?.version != story.readingVersion)
                    reader.edit(Edit("read", story.id, cursor = story.cursor()))
            } else if (position != saved && now - lastSaved >= 3000L) {
                saved = position
                lastSaved = now
                reader.saveCheckpoint(session, story, Checkpoint(System.currentTimeMillis(), story.version,
                    position.first, position.second, answer?.readingId))
            }
        }
    }
}

internal fun Story.newReports(cursor: Cursor): List<Source> =
    if (cursor.ids.size >= 32) emptyList() else sources.filter { !it.social && it.id !in cursor.ids }

@Composable
internal fun ReturnNews(story: Story, previous: Cursor) {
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
