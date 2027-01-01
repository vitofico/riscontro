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

internal fun Story.catchUp(events: List<Story>, profile: Profile): Pair<Int?, String>? {
    if (profile.paused) return null
    val reading = insight?.edition ?: return null
    val cursor = lastCursor(profile)
    if (cursor != null) {
        if (cursor.version == readingVersion || cursor.ids.size >= 32) return null
        val added = sources.filter { it.aiEligible && !it.context_only && it.id !in cursor.ids }
        return if (added.isEmpty()) null else R.string.desk_gap_added to added.map { it.outlet }.distinct().joinToString()
    }
    if (reading.previous.isEmpty()) return null
    val earlier = events.find { it.id == reading.previous } ?: return null
    if (earlier.lastCursor(profile)?.version != earlier.readingVersion) return null
    return if (reading.detail.isNotBlank()) R.string.desk_in_report to reading.detail else R.string.desk_gap_previous to earlier.title
}

private const val FRONT_PAGE_SIZE = 5

internal fun Edition.topicLinks(story: Story): List<Pair<String,Story>> {
    val plan = editorial ?: return emptyList()
    if (plan.items.none { it.lead == story.id }) return emptyList()
    return editionPaths(events, plan).mapNotNull { (a,b,topic) ->
        val target = when (story.id) {
            a.id -> b
            b.id -> a
            else -> return@mapNotNull null
        }
        if (target.id in story.timeline ||
            target.episode != null && target.episode.key == story.episode?.key) return@mapNotNull null
        topic to target
    }
}

internal data class FrontPage(
    val stories: List<Story>, val total: Int, val unread: Int, val resume: Story?,
    val coverage: Map<String,Coverage> = emptyMap(), val featured: Int = 0,
    val limited: Boolean = false, val editorial: EditorialEdition? = null,
    val remainingIds: Set<String>? = null
) {
    // Select before checking read status, so finishing the fifth story does not refill Today.
    private val selected = if (!limited) stories else if (editorial == null || editorial.items.isEmpty()) {
        stories.take(FRONT_PAGE_SIZE)
    } else {
        // Respect local removals and any unfinished step in the same episode.
        val index = stories.associateBy { it.id }.toMutableMap()
        for (story in stories) {
            coverage[story.episode?.key]?.members?.forEach { index[it.id] = story }
        }
        editorial.items.take(FRONT_PAGE_SIZE).mapNotNull { index[it.lead] }
            .distinctBy { it.id }.ifEmpty { stories.take(FRONT_PAGE_SIZE) }
            .sortedBy { remainingIds != null && it.id !in remainingIds }
    }

    // Pair only visible leads in the same completion group. A related
    // article outside Today can be opened from the story, never promoted.
    private val links = editionPaths(selected, editorial)
    private val partners = mutableMapOf<String, EditionPath>()
    val visible = buildList<Story> {
        val pending = selected.toMutableList()
        while (pending.isNotEmpty()) {
            val first = pending.removeAt(0)
            add(first)
            val index = pending.indexOfFirst { other ->
                (remainingIds?.contains(first.id) == remainingIds?.contains(other.id)) &&
                    links.any { (a,b,_) -> a == first && b == other || b == first && a == other }
            }
            if (index < 0) continue
            val last = pending.removeAt(index)
            val link = links.first { (a,b,_) -> a == first && b == last || b == first && a == last }
            val pair = EditionPath(first,last,link.topic)
            partners[first.id] = pair
            partners[last.id] = pair
            add(last)
        }
    }

    fun partner(story: Story) = partners[story.id]

    val finishedCount get() = if (remainingIds == null) 0 else visible.count { it.id !in remainingIds }

    fun readingOrder(opened: String): List<String> {
        val ids = visible.filter {
            it.id == opened || remainingIds == null || it.id in remainingIds
        }.map { it.id }
        return if (remainingIds != null && opened in ids) listOf(opened) + (ids - opened) else ids
    }
}

internal fun Snapshot.frontPage(base: List<Story>, filters: Refinements, dismissed: Set<String>,
    expanded: Boolean = false): FrontPage {
    val matches = refineEdition(base, profile, filters.copy(unread = false))
    val dailyView = edition?.live != false && !expanded && filters.count == 0
    val plan = edition?.editorial?.takeIf { dailyView && it.items.isNotEmpty() }
    val coverage = coverageIndex(matches, profile, plan?.day)
    val all = groupStories(matches, coverage, preferLatest = edition?.live == true) { unfinished(it) != null }.filterNot { it.revision in dismissed || coverage[it.episode?.key]?.members?.any { row -> row.revision in dismissed } == true }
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
        else todayRows(shown, coverage) else shown to 0
    val limited = dailyView && ordered.isNotEmpty()
    // Saved sort preferences belong to the full feed, including on an upgrade.
    val daily = plan?.takeIf { limited }
    return FrontPage(ordered, all.size, remaining.size, recent?.takeUnless { it.id == ordered.firstOrNull()?.id },
        coverage, featured, limited = limited, editorial = daily,
        remainingIds = if (daily == null || profile.paused) null else remaining.mapTo(hashSetOf()) { it.id })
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
        val daily = page.limited && page.editorial != null && !open
        if (daily && page.finishedCount > 0) {
            val label = if (page.finishedCount == page.visible.size)
                EditionLabels(LocalReaderResources.current.configuration.locales[0].language)("caught")
            else tr(R.string.refine_read) + " · " + page.finishedCount + " / " + page.visible.size
            Text(label, Modifier.align(Alignment.CenterVertically).padding(horizontal = 4.dp)
                .semantics { liveRegion = LiveRegionMode.Polite }, color = MaterialTheme.colorScheme.primary,
                style = MaterialTheme.typography.titleMedium)
        } else if (daily || page.total == page.unread && !filters.unread) {
            // On a first visit there is no reason to choose between two identical lists.
            val locale = LocalReaderResources.current.configuration.locales[0]
            val pattern = android.text.format.DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd")
            Text(LocalDate.now().format(DateTimeFormatter.ofPattern(pattern, locale)),
                Modifier.align(Alignment.CenterVertically).padding(horizontal = 4.dp),
                color = MaterialTheme.colorScheme.onSurface, style = MaterialTheme.typography.titleMedium)
        } else Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (unread in listOf(false, true)) {
                val label = tr(when {
                    unread -> R.string.refine_unread
                    page.visible.size < page.total -> R.string.edition
                    else -> R.string.feed_all
                })
                val count = if (unread) page.unread else if (page.limited) page.visible.size else page.total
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
        val description = tr(R.string.refine_edition) + " · " + tr(R.string.refine_results) + " " + (if (daily) page.visible.size else page.stories.size)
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
internal fun StoryKicker(story: Story, state: ReadingState, daily: Boolean = false) {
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
        Box(Modifier.padding(vertical = 3.dp)) { StoryDateline(story, daily) }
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
