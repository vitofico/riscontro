package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.ui.res.painterResource
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
internal fun EditionStatus(refreshed: Long, live: Boolean, downloaded: Long = 0) {
    val locale = LocalReaderResources.current.configuration.locales[0]
    val status = when {
        !live -> EditionLabels(locale.language)("demo")
        refreshed <= 0L -> tr(R.string.cache_hint)
        else -> {
            val stamp = Instant.ofEpochMilli(refreshed).atZone(ZoneId.systemDefault())
            tr(R.string.last_sync, stamp.format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)))
        }
    }
    if (live && downloaded > 0) {
        val stamp = Instant.ofEpochMilli(downloaded).atZone(ZoneId.systemDefault())
        Text(tr(R.string.download_stamp) + " · " + stamp.format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.SHORT).withLocale(locale)),
            style = MaterialTheme.typography.labelLarge)
    }
    Text(status, Modifier.padding(vertical = 4.dp),
        style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

internal val briefingLengths = listOf(5, 10, 20)

@Composable
internal fun EditionHeading(day: LocalDate, since: LocalDate?, minutes: Int, onMinutes: (Int) -> Unit) {
    val locale = LocalReaderResources.current.configuration.locales[0]
    val date = DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL).withLocale(locale)
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
        HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.onSurface)
        Text(day.format(date), Modifier.padding(vertical = 8.dp).semantics { heading() },
            style = MaterialTheme.typography.titleLarge)
        Text(if (since == null) tr(R.string.digest_help) else tr(R.string.catchup_help, since.format(date)),
            style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (choice in briefingLengths) {
                FilterChip(minutes == choice, { onMinutes(choice) }, { Text(tr(R.string.minutes, choice)) })
            }
        }
        HorizontalDivider()
    }
}

internal enum class ReadingState { NEW, READ, IN_PROGRESS, UPDATED }

internal fun Snapshot.readingState(story: Story): ReadingState {
    val cursor = story.lastCursor(profile)
    return when {
        unfinished(story) != null -> ReadingState.IN_PROGRESS
        cursor == null -> ReadingState.NEW
        cursor.version == story.readingVersion -> ReadingState.READ
        else -> ReadingState.UPDATED
    }
}

internal data class FrontPage(val stories: List<Story>, val total: Int, val unread: Int, val resume: Story?, val coverage: Map<String,Coverage> = emptyMap(), val featured: Int = 0)

internal fun Snapshot.frontPage(base: List<Story>, filters: Refinements, dismissed: Set<String>): FrontPage {
    val matches = refineEdition(base, profile, filters.copy(unread = false))
    val coverage = coverageIndex(matches, profile)
    val all = groupStories(matches, coverage) { unfinished(it) != null }.filterNot { it.revision in dismissed || coverage[it.episode?.key]?.members?.any { row -> row.revision in dismissed } == true }
    var recent: Story? = null
    var latest = Long.MIN_VALUE
    val remaining = all.filter { story ->
        val point = unfinished(story)
        if (point != null && point.at > latest) {
            recent = story
            latest = point.at
        }
        point != null || (coverage[story.episode?.key]?.let { !it.caughtUp } ?: (story.lastCursor(profile)?.version != story.readingVersion))
    }
    val shown = if (filters.unread) remaining else all
    val (ordered, featured) = if (filters.sort == EditionSort.DEFAULT && !profile.chronological)
        if (edition?.live == false) shown to minOf(3, shown.size)
        else todayRows(shown.map { row ->
            val group = coverage[row.episode?.key]
            if (group == null || unfinished(row) != null) row
            else group.updates.firstOrNull() ?: group.developments.firstOrNull() ?: row
        }, coverage) else shown to 0
    return FrontPage(ordered, all.size, remaining.size, recent?.takeUnless { it.id == ordered.firstOrNull()?.id }, coverage, featured)
}

@Composable
internal fun UpdateMasthead(screen: Screen, filters: Refinements, dismissed: Set<String>, show: () -> Unit) {
    val count = remember(screen.held, screen.snapshot.edition, screen.snapshot.profile, screen.snapshot.checkpoints, filters, dismissed) {
        screen.newStories(filters, dismissed)
    }
    val message = if (count == 0) tr(R.string.updated_edition) else
        LocalReaderResources.current.getQuantityString(R.plurals.new_stories, count, count)
    // Use the existing masthead slot so arriving news never inserts a row above the list.
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Image(painterResource(R.drawable.mark), null, Modifier.size(32.dp))
        FilledTonalButton(show, contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp)) {
            Text(message, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }
    }
}

@Composable
internal fun FeedControls(page: FrontPage, filters: Refinements, open: Boolean, toggle: () -> Unit, change: (Refinements) -> Unit) {
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        if (page.total == page.unread && !filters.unread) {
            // On a first visit there is no reason to choose between two identical lists.
            val locale = LocalReaderResources.current.configuration.locales[0]
            val pattern = android.text.format.DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd")
            Text(LocalDate.now().format(DateTimeFormatter.ofPattern(pattern, locale)),
                Modifier.align(Alignment.CenterVertically).padding(horizontal = 4.dp),
                color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.titleMedium)
        } else Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (unread in listOf(false, true)) {
                val label = tr(if (unread) R.string.refine_unread else R.string.feed_all)
                val count = if (unread) page.unread else page.total
                val selected = unread == filters.unread
                val colors = MaterialTheme.colorScheme
                Box(Modifier.heightIn(min = 48.dp).selectable(selected, role = Role.RadioButton) {
                    change(filters.copy(unread = unread))
                }, contentAlignment = Alignment.Center) {
                    Surface(shape = MaterialTheme.shapes.extraLarge,
                        color = if (selected) colors.primary else colors.surfaceVariant) {
                        Text("$label  $count", Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                            style = MaterialTheme.typography.labelLarge,
                            color = if (selected) colors.onPrimary else colors.onSurfaceVariant)
                    }
                }
            }
        }
        val description = tr(R.string.refine_edition) + " · " + tr(R.string.refine_results) + " " + page.stories.size
        TextButton(toggle, Modifier.expandedState(open).semantics {
            contentDescription = description
            liveRegion = LiveRegionMode.Polite
        }, contentPadding = PaddingValues(horizontal = 6.dp)) {
            Text(tr(R.string.feed_filters))
            Spacer(Modifier.width(6.dp))
            DisclosureMark(open)
        }
    }
}

@Composable
internal fun ContinueStory(story: Story, open: () -> Unit) {
    Surface(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = open),
        color = MaterialTheme.colorScheme.primaryContainer) {
        Column(Modifier.padding(horizontal = 20.dp, vertical = 10.dp)) {
            Text(tr(R.string.resume_story) + "  →", style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.primary)
            Text(story.title, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
internal fun StoryKicker(story: Story, state: ReadingState) {
    val colors = MaterialTheme.colorScheme
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        if (state != ReadingState.NEW) {
            val label = when (state) {
                ReadingState.READ -> "✓ " + tr(R.string.refine_read)
                ReadingState.IN_PROGRESS -> tr(R.string.feed_in_progress)
                else -> tr(R.string.refine_updated)
            }
            Surface(shape = MaterialTheme.shapes.small,
                color = if (state == ReadingState.READ) colors.surfaceVariant else colors.primaryContainer) {
                Text(label, Modifier.padding(horizontal = 7.dp, vertical = 3.dp), color = colors.primary,
                    style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Bold)
            }
        }
        Box(Modifier.padding(vertical = 3.dp)) { StoryDateline(story) }
    }
}

@Composable
internal fun FeedMenu(reader: Reader, story: Story, snapshot: Snapshot, busy: Boolean, hide: (() -> Unit)?) {
    var open by remember(story.id) { mutableStateOf(false) }
    var removing by remember(story.id) { mutableStateOf(false) }
    if (removing) ConfirmAction(R.string.discard_archive, R.string.unsave, { removing = false }) {
        removing = false
        reader.unsave(story)
    }
    val saved = story.saved(snapshot.profile)
    val more = tr(R.string.more_sections) + " · " + story.title
    Box {
        IconButton({ open = true }, Modifier.expandedState(open).semantics { contentDescription = more }) {
            Text("⋯", style = MaterialTheme.typography.headlineSmall)
        }
        DropdownMenu(open, { open = false }) {
            DropdownMenuItem(text = { Text(tr(if (saved) R.string.unsave else R.string.save)) }, enabled = !busy, onClick = {
                open = false
                when {
                    saved && snapshot.archived.any { it.id == story.id } -> removing = true
                    saved -> reader.unsave(story)
                    else -> reader.edit(Edit("saved", story.id, true))
                }
            })
            if (hide != null) DropdownMenuItem(text = { Text(tr(R.string.dismiss_story)) }, onClick = {
                open = false
                hide()
            })
        }
    }
}
