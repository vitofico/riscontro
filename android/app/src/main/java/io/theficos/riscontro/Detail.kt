package io.theficos.riscontro

import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.foundation.gestures.scrollBy
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.isTraversalGroup
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.LiveRegionMode
import kotlinx.coroutines.launch
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

@Composable
internal fun StoryMenu(reader: Reader, snapshot: Snapshot, story: Story, removing: Boolean, confirm: (Boolean) -> Unit, daily: Boolean = false, settings: () -> Unit) {
    val profile = snapshot.profile
    val archived = snapshot.archived.any { it.id == story.id }
    val saved = story.saved(profile)
    val followKey = story.followKey(profile)
    val followed = followKey != null
    if (removing) ConfirmAction(R.string.discard_archive, R.string.unsave, { confirm(false) }) {
        confirm(false)
        reader.unsave(story)
    }
    var show by remember(story.id) { mutableStateOf(false) }
    fun follow() {
        if (followed) reader.edit(*(story.thread + story.id).map { Edit("following", it, false) }.toTypedArray())
        else reader.edit(Edit("following", story.id, true))
    }
    fun saveStory() { when {
        saved && archived -> confirm(true)
        saved -> reader.unsave(story)
        else -> reader.edit(Edit("saved", story.id, true))
    } }
    val saveLabel = tr(if (saved) R.string.unsave else R.string.save)
    if (daily) TextButton(::follow) {
        Text(if (followed) "✓ " + EditionLabels(snapshot.editionLanguage)("followingTab") else "+ " + tr(R.string.follow))
    } else TextButton(::saveStory) { Text(saveLabel) }
    Box {
        TextButton({ show = true }, Modifier.expandedState(show)) { Text(tr(R.string.more_sections) + " ⋯") }
        DropdownMenu(expanded = show, onDismissRequest = { show = false }) {
            if (daily) DropdownMenuItem(text = { Text(saveLabel) }, onClick = { show = false; saveStory() })
            else DropdownMenuItem(text = { Text(tr(if (followed) R.string.unfollow else R.string.follow)) },
                onClick = { show = false; follow() })
            DropdownMenuItem(text = { Text(tr(R.string.settings)) }, onClick = { show = false; settings() })
        }
    }
}

@Composable
internal fun Detail(reader: Reader, screen: Screen, story: Story, covered: Boolean, next: Story?,
    showNavigation: (Boolean) -> Unit, advance: (String) -> Unit,
    research: StoryResearch = remember(screen.snapshot.session?.id, story.id, story.version,
        screen.snapshot.editionLanguage) { StoryResearch() },
    open: (String) -> Unit, quiet: ((QuietPlan) -> Unit)? = null, daily: Boolean = false, finish: (() -> Unit)? = null, caughtUp: Boolean = false) {
    val snapshot = screen.snapshot
    val profile = snapshot.profile
    val edition = snapshot.edition ?: return
    val display = story.readingLanguage(snapshot.editionLanguage, edition.live)
    val archived = snapshot.archived.any { it.id == story.id }
    val followKey = story.followKey(profile)
    var showTimeline by rememberSaveable(story.id) { mutableStateOf(false) }
    val related = remember(edition, snapshot.archived, story) {
        (edition.events + snapshot.archived).filter { it.id in story.timeline }.distinctBy { it.id }.sortedBy { it.date }
    }
    val evidence = remember(story, related) { (listOf(story) + related).flatMap { it.sources }.distinctBy { it.id }.associateBy { it.id } }
    val draft = "ask:" + story.id
    var suggested by remember { mutableStateOf<String?>(null) }
    var token by remember { mutableStateOf("") }
    val needsToken = edition.route != null && !edition.managed
    val answers = screen.visibleAnswer?.takeIf { !archived && it.matches(story, snapshot.editionLanguage) &&
        snapshot.editionLanguage == profile.language }
    // Capture before the lazy coverage panel mounts and reading advances the cursor.
    val readAtOpen = remember(story.id, profile.paused, profile.clearAt, profile.retention) { profile.read }
    val previous = remember(story.id, story.version, profile.paused, profile.clearAt) { story.lastCursor(profile) }
    val start = remember(story.id, story.version) { snapshot.unfinished(story) }
    val resume = remember { start?.takeIf { it.article == answers?.readingId } }
    var saved by remember(story.id, story.version, profile.retention, profile.paused, profile.clearAt) { mutableStateOf<Answer?>(null) }
    var restoring by remember { mutableStateOf(false) }
    var changes by remember(story.id, story.version, profile.paused, profile.clearAt) { mutableStateOf<List<Claim>?>(null) }
    LaunchedEffect(story.id, story.version, profile.retention, profile.paused, profile.clearAt) {
        if (!archived && !profile.paused && profile.retention > 0 && answers == null && !screen.busy) {
            restoring = start?.receipt != null
            try {
                val cached = reader.saved(story, snapshot) ?: return@LaunchedEffect
                if (cached.receipt == start?.receipt) reader.reopen(cached) else saved = cached
            } finally { restoring = false }
        }
    }
    val sources = remember(story.sources) { story.sources.distinctBy { it.id } }
    val reports = remember(sources) { sources.filterNot { it.social } }
    val list = rememberLazyListState(resume?.item ?: 0, resume?.offset ?: 0)
    val scope = rememberCoroutineScope()
    val navigation by rememberUpdatedState(showNavigation)
    LaunchedEffect(list) {
        snapshotFlow {
            when {
                !list.canScrollBackward || list.lastScrolledBackward -> true
                list.isScrollInProgress && list.lastScrolledForward -> false
                else -> null
            }
        }.collect { visible -> if (visible != null) navigation(visible) }
    }
    var allowance by remember(story.id, story.version) { mutableLongStateOf(if (story.headlineOnly) 10L else 90L) }
    val exposure = remember(story.id, story.version) { ReadingExposure() }
    LaunchedEffect(list) {
        snapshotFlow { list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset }.collect {
            exposure.touch(SystemClock.elapsedRealtime())
        }
    }
    LifecycleResumeEffect(exposure, profile.paused, covered) {
        val start = SystemClock.elapsedRealtime()
        val learning = !profile.paused && !covered
        exposure.reset(start)
        onPauseOrDispose {
            token = ""
            if (learning) {
                val elapsed = (exposure.touch(SystemClock.elapsedRealtime()) / 1000).coerceIn(0L, allowance)
                allowance -= elapsed
                if (elapsed >= 3) reader.dwell(snapshot.session?.id, story.interestKey(), elapsed)
            }
        }
    }
    val sections = remember(story.claims) { comparisonSections(story.claims) }
    val watchMatch = story.match(profile)
    val hasPrivate = story.sources.any { it.local_only }
    val available = !archived && (!edition.live || (edition.route != null && story.hasAiSource &&
        edition.budget.spent < edition.budget.limit && snapshot.canDispatch(snapshot)))
    val enabled = available && !screen.busy && (!needsToken || token.isNotBlank())
    val actions = if (available && edition.route != null && story.canQuote && !screen.busy) {
        PassageActions(snapshot.editionLanguage) { selection ->
            suggested = selection
            // The question field is lazily composed after the opening.
            if (list.layoutInfo.visibleItemsInfo.none { it.index == 1 }) scope.launch { list.scrollToItem(1) }
        }
    } else null
    val lookup = research.requested && research.result != null
    val area = remember(story.id, story.version, answers) { ReadingArea() }
    var viewport by remember { mutableStateOf<LayoutCoordinates?>(null) }
    LaunchedEffect(area) {
        if (start?.receipt == null || answers?.readingId != start.receipt || resume != null && snapshot.checkpoints[story.id]?.at == start.at) return@LaunchedEffect
        list.scrollToItem(1)
        repeat(10) {
            withFrameNanos { }
            val paragraph = area.paragraphs[start.paragraph]?.takeIf { it.isAttached }
            if (paragraph != null) {
                val top = viewport?.takeIf { it.isAttached } ?: return@LaunchedEffect
                val distance = top.localPositionOf(paragraph, Offset.Zero).y - list.layoutInfo.beforeContentPadding
                list.scrollBy(distance.coerceAtLeast(0f))
                return@LaunchedEffect
            }
        }
    }
    val group = remember(edition.events, story.id, readAtOpen, archived) {
        if (archived) null else story.episode?.let { episode ->
            coverageIndex(edition.events.filter { it.episode?.key == episode.key }, profile.copy(read = readAtOpen))[episode.key]
        }
    }
    val earlier = if (lookup || answers != null) null else remember(group, story) { group?.previousDevelopment(story) }
    val shortReading = answers == null && !lookup
    val focused = daily
    // A public search is a detour within the event. Keep its edition
    // navigation and return to the original before leaving the reader.
    androidx.activity.compose.BackHandler(focused && lookup && !covered && !screen.busy) {
        research.requested = false
    }
    val sourcesInHeader = focused && story.insight != null && answers == null
    // Keep distinct background and archive links. Avoid listing the same
    // clickable development in the event timeline and again below it.
    val timeline = remember(focused, story, related, edition.events) {
        if (!focused || related.isEmpty()) related else {
            val steps = graphNodes(story, edition.events)
            if (steps.size < 2 || steps.none { it.chains.isNotEmpty() }) related
            else related.filterNot { link -> steps.any { it.lead.id == link.id } }
        }
    }
    val eventReports = remember(edition, story, daily, archived) {
        if (daily && !archived) edition.eventReports(story) else emptyList()
    }
    val otherReports = remember(eventReports, sources) {
        val known = sources.map { it.id }.toSet()
        eventReports.filterNot { it.id in known }
    }
    val labels = EditionLabels(snapshot.editionLanguage)
    val titleOnly = earlier == null && answers == null && (previous == null || previous.version == story.readingVersion) &&
        story.titleOnlyPreview && story.insight?.brief == null
    var undone by remember(story.id, story.version) { mutableStateOf(false) }
    ObserveReading(reader, snapshot, story, answers, list, area,
        undone || covered || restoring || lookup || screen.busy || research.loading || (answers != null &&
            (!answers.article || answers.fallback || answers.insufficient || answers.claims.isEmpty())))
    val extras: SourceExtras = { dismiss ->
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (sections.isEmpty()) {
                if (available && (!edition.live || story.aiOriginCount >= 2)) {
                    TextButton({
                        reader.compare(story, token)
                        token = ""
                    }, enabled = enabled) {
                        Text(tr(R.string.compare) + if (edition.live) " · " + tr(R.string.one_cost) else "")
                    }
                } else LocalComparison(story.sources)
            } else {
                Text(tr(if (edition.live) R.string.generated_comparison else R.string.demo_comparison),
                    Modifier.semantics { heading() }, style = MaterialTheme.typography.labelLarge)
                sections.forEach { ComparisonCard(it, evidence, if (lookup) null else actions?.let { action ->
                    PassageActions(action.language) { dismiss(); action.draft(it) }
                }) }
            }
            if (edition.live) {
                Discovery(reader, screen, story = story, state = research, scope = scope, manualOnly = true, dismiss = dismiss)
                OtherNewspapers(story.title)
                EvidenceSignal(story)
            }
            Text(listOf(localCountry(story.country), story.topic).filter(String::isNotBlank).distinct().joinToString(" · "),
                style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (followKey != null) {
                val confirmation = profile.rules[followKey]?.confirm == true
                FilterChip(confirmation, { reader.edit(Edit("confirmation", followKey, !confirmation)) },
                    { Text(tr(R.string.wait_for_second)) },
                    enabled = followKey in profile.rules || profile.rules.size < 500)
                profile.rules[followKey]?.until?.let { Text(tr(R.string.follow_until, displayDay(it))) }
            }
            if (watchMatch != null) Text(tr(R.string.matches_watch, watchMatch), style = MaterialTheme.typography.labelLarge)
            if (hasPrivate) Text(tr(R.string.personal_headlines), style = MaterialTheme.typography.bodySmall)
        }
    }
    val storyActions: @Composable () -> Unit = {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            if (!archived) {
                if (quiet != null) TextButton({
                    quiet(quietPlan(listOf(story), coverageIndex(edition.events, profile), profile, single = true))
                }) { Text(EditionLabels(snapshot.editionLanguage)("quiet")) }
                Questions(reader, snapshot, story)
            }
            if (!profile.paused && story.lastCursor(profile)?.version == story.readingVersion) {
                TextButton({
                    undone = true
                    val ids = story.eventSnapshot(edition).flatMap { it.aliases + it.id }.distinct()
                    val edits = ids.mapNotNull { id ->
                        profile.read[id]?.let { Edit("unread", id, cursor = it) }
                    }
                    if (edits.isNotEmpty()) reader.edit(*edits.toTypedArray())
                }) { Text(tr(R.string.desk_unread)) }
            }
        }
    }
    val measure = if (LocalAppearance.current.narrow) 510.dp else 710.dp
    LazyColumn(Modifier.widthIn(max = measure).fillMaxWidth().onGloballyPositioned { viewport = it }.semantics {
        paneTitle = story.editionHeadline
        isTraversalGroup = true
    }, state = list, contentPadding = PaddingValues(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            if (archived) Text(tr(R.string.archive), fontWeight = FontWeight.Bold)
            val showExtract = !lookup && (answers == null && story.insight?.brief == null ||
                answers != null && answers.claims.isEmpty() && answers.reading.isEmpty())
            Column(if (answers == null && !titleOnly) area.modifier else Modifier) {
                val state = snapshot.readingState(story)
                StoryKicker(story, if (state == ReadingState.IN_PROGRESS) ReadingState.NEW else state, daily)
                ReadingText(passage(story.editionHeadline, display), actions?.takeUnless { lookup || answers?.insufficient == true },
                    Modifier.padding(top = 8.dp, bottom = 4.dp).then(if (titleOnly) area.modifier else Modifier)
                        .semantics { heading() }, MaterialTheme.typography.headlineLarge,
                    original = reports.any { it.title == story.editionHeadline })
                if (edition.live) reports.firstOrNull()?.let { OriginalLink(it, byline = true) }
                if (!lookup && answers == null && story.insight?.brief != null) {
                    Text(tr(R.string.desk_summary) + " · " + story.insight.brief.summary,
                        style = MaterialTheme.typography.bodyLarge, modifier = Modifier.padding(vertical = 6.dp))
                } else if (showExtract)
                    StoryExtract(story, display, Int.MAX_VALUE, actions?.takeUnless { answers?.insufficient == true })
                if (!profile.paused && previous != null && previous.version != story.readingVersion)
                    ReturnNews(story, previous, enabled, changes) {
                        reader.changes(story, previous, token) { changes = it }
                        token = ""
                    }
                if (edition.live && story.signal() in listOf(R.string.signal_correction,
                        R.string.signal_conflict, R.string.signal_uncertain)) EvidenceSignal(story)
                if (earlier != null) {
                    val source = earlier.sources.first()
                    val locale = LocalReaderResources.current.configuration.locales[0]
                    val date = localTime(source.published_at, locale, java.time.ZoneId.systemDefault()) ?: earlier.reportDate()
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(EditionLabels(snapshot.editionLanguage)("previousStory") + " · " + date,
                            Modifier.align(androidx.compose.ui.Alignment.CenterVertically),
                            style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        OriginalLink(source, byline = true)
                    }
                    TextButton({ open(earlier.id) }, Modifier.fillMaxWidth(), shape = MaterialTheme.shapes.small,
                        contentPadding = PaddingValues(0.dp)) {
                        Text(passage(earlier.title, earlier.readingLanguage(snapshot.editionLanguage, edition.live)),
                            Modifier.fillMaxWidth(), style = MaterialTheme.typography.titleMedium)
                    }
                }
            }
            if (!lookup) {
                if (focused && story.insight != null) {
                    HorizontalDivider()
                    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        FolioProof(story,edition,labels)
                        if (sourcesInHeader) ReadingSources(sources + otherReports, actions, extras, inline = true)
                    }
                    HorizontalDivider()
                } else InsightLine(story, profile, edition.events, true,
                    shownText = if (showExtract) story.visibleSummary(display) else null)
                if (shortReading && !focused) ReadingStep(next, advance, finish)
                if (!focused) storyActions()
            }
        }
        item(key = "reading:" + story.id) {
            if (!lookup && edition.route != null && (available || answers != null)) {
                if (available && needsToken && answers?.insufficient != true) {
                    AiNotice(snapshot, true)
                    Secret(token, { token = it }, R.string.token)
                }
                if (answers == null && saved != null) TextButton({
                    saved?.let(reader::reopen)
                    saved = null
                }, enabled = !screen.busy) { Text(tr(R.string.reopen_saved)) }
                Exploration(story, answers, evidence, enabled, screen.busy, reader.drafts[draft].orEmpty(), { reader.drafts[draft] = it }, reader::clearConversation,
                    snapshot.learnedStyle(story), { reader.forgetStyle(story) },
                    managed = edition.live && edition.managed, preview = answers != null && answers === screen.preview,
                    openUpdate = if (screen.preview != null && screen.previewId == null) reader::openUpdate else null,
                    suggestion = suggested, consumed = { suggested = null }, canAsk = available, extras = extras, readingArea = area,
                    originals = if (focused) otherReports else emptyList(),
                    sourcesInHeader = sourcesInHeader,
                    drafts = reader.drafts) { text, article, web ->
                    reader.ask(story, text, token, article, web)
                    token = ""
                }
            }
            if (!lookup && !archived && edition.live && edition.route != null && story.hasAiSource) AllowanceNote(edition.budget)
            if (edition.live && (research.result != null || research.loading || research.message != 0 ||
                    answers == null && (!available || needsToken || screen.problem != null))) {
                Discovery(reader, screen, story = story, state = research, secondary = available, scope = scope,
                    extras = extras)
            }
            if (!lookup && !sourcesInHeader && (edition.route == null || !available && answers == null)) ReadingSources(if (focused) sources + otherReports else sources, actions, extras)
        }
        if (focused) item(key = "advance:" + story.id) {
            Column(Modifier.fillMaxWidth()) {
                for ((topic,target) in edition.topicLinks(story)) {
                    if (next?.id != target.id) {
                        TopicLink(topic, target.editionHeadline, focused = true) { open(target.id) }
                    }
                }
                EventGraph(story, edition.events, snapshot.editionLanguage, group?.updates.orEmpty(), open, stepsOnly = true)
                if (group != null) EventCoverage(story, group, snapshot.editionLanguage, open)
                if (caughtUp && finish != null && next == null) Text("✓ " + labels("caught"),
                    Modifier.padding(vertical = 12.dp).semantics { liveRegion = LiveRegionMode.Polite },
                    color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleMedium)
                ReadingStep(next, advance, finish, true)
                var tools by rememberSaveable(story.id) { mutableStateOf(false) }
                TextButton({ tools = !tools }, Modifier.expandedState(tools)) {
                    Text(tr(R.string.studio_tools))
                    DisclosureMark(tools)
                }
                if (tools) storyActions()
            }
        }
        if (!focused && !archived && !lookup) item(key = "connections:" + story.id) {
            Column {
                EventGraph(story, edition.events, snapshot.editionLanguage, group?.updates.orEmpty(), open)
                if (group != null) EventCoverage(story,group,snapshot.editionLanguage,open)
                for ((topic,target) in remember(edition,story) { edition.topicLinks(story) }) {
                    TopicLink(topic, target.title, focused = false) { open(target.id) }
                }
            }
        }
        if (story.history_gap || related.size < story.timeline.size) item(key="gap:"+story.id) {
            Text(tr(R.string.history_gap), style=MaterialTheme.typography.bodyMedium)
        }
        if (timeline.isNotEmpty()) item(key = "timeline:" + story.id) {
            TextButton({ showTimeline = !showTimeline }, Modifier.expandedState(showTimeline)) {
                Text(tr(R.string.timeline) + " · " + timeline.size)
                DisclosureMark(showTimeline)
            }
        }
        if (showTimeline) items(timeline, key = { "related:${it.id}" }, contentType = { "related" }) { other ->
            val relation = when (story.links.find { it.id == other.id }?.kind) {
                "background" -> R.string.background_story
                "follow-up" -> R.string.follow_story
                "reaction" -> R.string.reaction_story
                else -> R.string.timeline
            }
            TextButton({ open(other.id) }, Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(other.reportDate() + " · " + tr(relation), style = MaterialTheme.typography.labelMedium)
                    Text(other.title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                }
            }
        }
        item(key = "reading-end") {
            HorizontalDivider()
            if (!shortReading && !focused) ReadingStep(next, advance, finish)
            if (list.canScrollBackward) TextButton({ scope.launch { list.scrollToItem(0); navigation(true) } }, Modifier.fillMaxWidth()) {
                Text(tr(R.string.story_top))
            }
        }
    }
}

// Long headlines need a rectangular target so the first line stays
// clear of the button corners. Use the same accent as the map.
@Composable
private fun TopicLink(topic: String, title: String, focused: Boolean, open: () -> Unit) {
    val accent = connectionColor()
    TextButton(open, Modifier.fillMaxWidth(), shape = MaterialTheme.shapes.small,
        contentPadding = PaddingValues(vertical = 8.dp)) {
        Column(Modifier.fillMaxWidth().drawBehind {
            val width = 3.dp.toPx()
            drawLine(accent, Offset(width / 2, 0f), Offset(width / 2, size.height), width)
        }.padding(start = 12.dp)) {
            Text("$topic →", style = MaterialTheme.typography.labelLarge, color = accent)
            Text(title, style = if (focused) MaterialTheme.typography.titleLarge else MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurface)
        }
    }
}

@Composable
private fun ReadingStep(next: Story?, advance: (String) -> Unit, finish: (() -> Unit)?, focused: Boolean = false) {
    if (next == null && finish == null) return
    if (focused) {
        val copy = EditionLabels(LocalReaderResources.current.configuration.locales[0].language)
        HorizontalDivider(Modifier.padding(top = 12.dp))
        TextButton({ if (next != null) advance(next.id) else finish?.invoke() },
            Modifier.fillMaxWidth().heightIn(min = 52.dp), shape = MaterialTheme.shapes.small,
            contentPadding = PaddingValues(vertical = 12.dp)) {
            Text(if (next == null) copy("finishEdition") + " →" else
                tr(R.string.next_story) + " · " + (next.insight?.edition?.section?.takeIf { it.isNotBlank() } ?: next.topic) + " →",
                style = MaterialTheme.typography.titleMedium)
        }
        HorizontalDivider()
        return
    }
    Surface(onClick = { if (next != null) advance(next.id) else finish?.invoke() }, modifier = Modifier.fillMaxWidth().padding(vertical = 8.dp),
        color = MaterialTheme.colorScheme.primaryContainer, shape = MaterialTheme.shapes.medium) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val lang = LocalReaderResources.current.configuration.locales[0].language
            Text(if (next != null) tr(R.string.next_story) + "  →" else EditionLabels(lang)("editionEnd"),
                style = MaterialTheme.typography.labelLarge)
            Text(next?.title ?: ("← " + tr(R.string.edition)), style = MaterialTheme.typography.titleMedium)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun LocalComparison(sources: List<Source>) {
    val reports = remember(sources) { sources.distinctBy { it.id } }
    if (reports.size < 2) return
    var open by rememberSaveable { mutableStateOf(false) }
    TextButton({ open = true }) { Text(tr(R.string.local_comparison)) }
    if (!open) return
    ModalBottomSheet(
        onDismissRequest = { open = false },
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            Text(tr(R.string.local_comparison), Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleLarge)
            TextButton({ open = false }) { Text(tr(R.string.close)) }
        }
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            items(reports, key = { it.id }) { source ->
                Card(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(listOf(source.outlet, source.credit, if (source.update_only) tr(R.string.update_only) else "").filter(String::isNotBlank).distinct().joinToString(" · "),
                            color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.Bold)
                        Text(passage(source.title, source.lang), Modifier.semantics { heading() },
                            style = MaterialTheme.typography.titleMedium)
                        if (source.text.isNotBlank() && source.text != source.title)
                            Text(passage(source.text, source.lang), style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
        }
    }
}

@Composable
internal fun AllowanceNote(budget: Budget) {
    if (budget.usedUp) Text(tr(R.string.allowance_used), style = MaterialTheme.typography.bodyMedium)
}

@Composable
internal fun AiNotice(snapshot: Snapshot, needsToken: Boolean) {
    val budget = snapshot.edition?.budget ?: return
    Text(tr(R.string.ai_remaining, (budget.limit - budget.spent).coerceAtLeast(0)))
    Text(tr(if (needsToken) R.string.ai_token else R.string.ai_managed, snapshot.session?.origin.orEmpty()),
        style = MaterialTheme.typography.bodySmall)
}

internal fun passage(text: String, lang: String?): AnnotatedString =
    if (lang != null && lang in languages) AnnotatedString(text, SpanStyle(localeList = LocaleList(lang)))
    else AnnotatedString(text)

@Composable
private fun SourceLabel(source: Source) {
    Text(listOf(source.outlet, source.credit, if (source.update_only) tr(R.string.update_only) else "").filter(String::isNotBlank).distinct().joinToString(" · "),
        fontWeight = FontWeight.Bold)
    Text(tr(R.string.original_lang, source.lang.uppercase()) + (if (source.date.isBlank()) "" else " · " + displayDay(source.date)), style = MaterialTheme.typography.labelMedium)
    if (source.local_only) Text(tr(R.string.excluded_from_ai), style = MaterialTheme.typography.labelMedium)
    if (source.primary) Text(tr(R.string.institution), color = MaterialTheme.colorScheme.secondary)
}

@Composable
internal fun OriginalLink(source: Source, compact: Boolean = false, report: Boolean = false, byline: Boolean = false) {
    val context = LocalContext.current
    val url = remember(source.url) { source.url.toHttpUrlOrNull()?.takeIf {
        it.username.isEmpty() && it.password.isEmpty()
    } }
    var failed by remember(url) { mutableStateOf(false) }
    if (url != null) {
        val name = tr(R.string.original) + " · " + source.title + " · " + url.host
        TextButton({
            failed = runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url.toString()))
                .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.isFailure
        }, Modifier.semantics { contentDescription = name },
            contentPadding = if (byline) PaddingValues(0.dp) else ButtonDefaults.TextButtonContentPadding) {
            Text(when {
                byline -> source.outlet + " ↗"
                compact -> url.host + " ↗"
                else -> tr(R.string.original) + " · " + url.host + " ↗"
            })
        }
        if (!compact && report) TextButton({
            val intent = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url.toString())
                .putExtra(Intent.EXTRA_TITLE, source.title)
            failed = runCatching { context.startActivity(Intent.createChooser(intent, null)) }.isFailure
        }) { Text(tr(R.string.share_report)) }
        if (failed) {
            Text(tr(R.string.browser_error), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            SelectionContainer { Text(url.toString()) }
        }
    } else if (byline) {
        Text(source.outlet, style = MaterialTheme.typography.labelMedium)
    } else if (report) {
        Text(tr(if (source.url.isBlank()) R.string.reports_missing else R.string.reports_unsafe),
            style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
internal fun Report(source: Source, compact: Boolean = false, number: Int? = null, actions: PassageActions? = null,
    excerpts: List<EvidencePassage> = emptyList()) {
    Column {
        if (number != null) ReportCredit(source, number)
        else if (!compact) SourceLabel(source)
        if (source.lookup_terms.isNotEmpty()) Text("⌕ " + source.lookup_terms.joinToString(" · "), style=MaterialTheme.typography.labelSmall)
        val quotation = actions?.takeIf { source.aiEligible }
        if (excerpts.isNotEmpty()) {
            val translated = excerpts.any { !it.translation_withheld && !it.translation.isNullOrBlank() }
            var original by remember(source, excerpts) { mutableStateOf(false) }
            CitedPassages(source, excerpts, quotation, translated, original) { original = !original }
            if (translated && !original) {
                OriginalLink(source, compact = true)
                return@Column
            }
        }
        val title = if (excerpts.any { it.text == source.title }) "«" + source.title + "»" else source.title
        ReadingText(passage(title, source.lang), quotation, Modifier.semantics { heading() },
            if (compact) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge, original = true)
        if ((!compact || number != null) && source.byline.isNotBlank()) Text(source.byline, style = MaterialTheme.typography.bodySmall)
        if (!compact && source.text.isNotBlank()) ReadingText(passage(source.text, source.lang), quotation, original = true)
        OriginalLink(source, compact, report = true)
        // An exact full passage already provides selectable original wording.
        if (excerpts.any { it.text == source.text }) return@Column
        if (number != null && !source.social && source.text.isNotBlank()) {
            var expanded by rememberSaveable(source.id) { mutableStateOf(false) }
            val name = tr(R.string.reports_excerpt) + " · " + source.title
            TextButton({ expanded = !expanded }, Modifier.expandedState(expanded).semantics { contentDescription = name }) {
                Text(tr(R.string.reports_excerpt))
                DisclosureMark(expanded)
            }
            if (expanded) ReadingText(passage(source.text, source.lang), quotation, original = true)
        } else if (number != null && !source.social) {
            Text(tr(R.string.reports_headline), style = MaterialTheme.typography.labelMedium)
        }
    }
}

internal data class ComparisonSection(val kind: String, val claims: List<Claim>, val folded: Boolean = false)

internal fun comparisonSections(claims: List<Claim>): List<ComparisonSection> {
    val lead = claims.firstOrNull { it.kind == "overview" }
    return claims.groupBy { it.kind }.map { (kind, points) ->
        // Older comparisons often repeat the overview as an agreement. Keep
        // it accessible, and leave additional evidence open by default.
        val folded = kind == "agreement" && points.size == 1 && lead != null &&
            lead.sources.isNotEmpty() && points.single().sources.toSet() == lead.sources.toSet()
        ComparisonSection(kind, points, folded)
    }
}

@Composable
internal fun ClaimCard(claim: Claim, sources: Map<String, Source>) =
    ComparisonCard(ComparisonSection(claim.kind, listOf(claim)), sources)

@Composable
internal fun DisclosureMark(open: Boolean) {
    val color = LocalContentColor.current
    Canvas(Modifier.size(20.dp).rotate(if (open) 180f else 0f)) {
        val mid = Offset(size.width * .5f, size.height * .64f)
        for (x in listOf(.24f, .76f)) {
            drawLine(color, Offset(size.width * x, size.height * .38f), mid, 2.dp.toPx(), StrokeCap.Round)
        }
    }
}

@Composable
internal fun ComparisonCard(section: ComparisonSection, sources: Map<String, Source>, actions: PassageActions? = null) {
    val label = when (section.kind) {
        "agreement" -> R.string.agreement
        "disputed" -> R.string.disputed
        "emphasis" -> R.string.emphasis
        "uncertain" -> R.string.uncertain
        "correction" -> R.string.correction
        "answer" -> R.string.answer
        "overview" -> R.string.overview
        else -> R.string.unknown_claim
    }
    var open by rememberSaveable(section) { mutableStateOf(!section.folded) }
    val colors = MaterialTheme.colorScheme
    val lead = section.kind == "overview"
    val accent = if (section.kind in setOf("correction", "disputed")) colors.error else colors.primary
    Surface(Modifier.fillMaxWidth(), shape = MaterialTheme.shapes.large,
        color = if (lead) colors.primaryContainer else colors.surfaceContainer,
        contentColor = if (lead) colors.onPrimaryContainer else colors.onSurface) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
            if (section.folded) {
                val state = tr(if (open) R.string.settings_expanded else R.string.settings_collapsed)
                TextButton({ open = !open }, Modifier.fillMaxWidth().semantics { stateDescription = state },
                    contentPadding = PaddingValues(0.dp)) {
                    Text(tr(label), Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                    DisclosureMark(open)
                }
            } else {
                Text(tr(label), Modifier.padding(top = 8.dp, bottom = 6.dp).semantics { heading() },
                    style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, color = accent)
            }
            if (open) section.claims.forEachIndexed { index, claim ->
                if (index > 0) HorizontalDivider(Modifier.padding(bottom = 12.dp))
                ClaimPassage(claim, sources, actions = actions)
            }
        }
    }
}

@Composable
internal fun ClaimPassage(claim: Claim, sources: Map<String, Source>, actions: PassageActions? = null) {
    var expanded by rememberSaveable(claim) { mutableStateOf(false) }
    val ids = claim.sources.distinct()
    val evidence = ids.mapNotNull { sources[it] }
    if (evidence.isEmpty() || evidence.size != ids.size) {
        Text(tr(R.string.insufficient), Modifier.padding(vertical = 12.dp))
        return
    }
    val quotation = actions?.takeIf { evidence.all { it.aiEligible } }
    ReadingText(AnnotatedString(claim.text), quotation, style = MaterialTheme.typography.bodyLarge)
    val institution = tr(R.string.institution)
    val description = tr(if (expanded) R.string.expanded else R.string.collapsed)
    val names = evidence.map { if (it.primary) "${it.outlet} ($institution)" else it.outlet }.distinct()
    TextButton({ expanded = !expanded }, Modifier.semantics { stateDescription = description },
        colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.secondary),
        contentPadding = PaddingValues(0.dp)) {
        val extra = if (names.size > 2 && !expanded) " +${names.size - 2}" else ""
        val visible = if (expanded) names else names.take(2)
        Text(visible.joinToString(" · ") + extra, Modifier.weight(1f, fill = false).padding(end = 8.dp),
            style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.Medium)
        DisclosureMark(expanded)
    }
    if (expanded) evidence.forEach {
        HorizontalDivider(Modifier.padding(vertical = 10.dp))
        Report(it, actions = quotation)
    }
}

@Composable
internal fun displayDay(raw: String): String {
    val locale = LocalReaderResources.current.configuration.locales[0]
    return remember(raw, locale) {
        runCatching { LocalDate.parse(raw).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale)) }
            .getOrDefault(raw)
    }
}

@Composable
internal fun localCountry(country: String): String {
    if (country == "WORLD") return tr(R.string.world_region)
    if (country == "EU") return tr(R.string.europe_region)
    val locale = LocalReaderResources.current.configuration.locales[0]
    return remember(country, locale) {
        runCatching { Locale.Builder().setRegion(country).build().getDisplayCountry(locale) }.getOrDefault(country)
    }
}

// A new scroll starts another active interval. Never credit the idle gap.
internal class ReadingExposure {
    private var last = 0L
    private var active = 0L

    fun reset(now: Long) {
        last = now
        active = 0L
    }

    fun touch(now: Long): Long {
        active += (now - last).coerceIn(0L, 30_000L)
        last = now
        return active
    }
}

internal fun Story.visibleSummary(language: String): String? =
    insight?.edition?.detail?.takeIf { it.isNotBlank() } ?: if (summary_kind == "related" || summary_kind == "metadata") null else summary.takeIf { it.isNotBlank() }
        ?: originalExcerpt()?.takeIf { language != "it" || it.lang == language }?.text

@Composable
internal fun StoryExtract(story: Story, language: String, lines: Int, actions: PassageActions? = null) {
    val original = story.sources.firstOrNull()?.lang
    if (original != null) {
        val label = when {
            original != language -> tr(R.string.display_lang, language.uppercase()) + " · " + tr(R.string.original_lang, original.uppercase())
            language != LocalReaderResources.current.configuration.locales[0].language -> tr(R.string.original_lang, original.uppercase())
            else -> null
        }
        if (label != null) Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.secondary)
    }
    story.insight?.edition?.detail?.takeIf { it.isNotBlank() }?.let {
        Text(it, maxLines = lines, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
        return
    }
    if (story.summary_kind == "related") return
    if (story.summary_kind == "metadata") {
        if (lines == Int.MAX_VALUE) Text(tr(R.string.headline_only), style = MaterialTheme.typography.labelMedium)
        return
    }
    if (story.summary.isNotBlank()) {
        if (lines == Int.MAX_VALUE) ReadingText(passage(story.summary, language), actions, Modifier.padding(top = 6.dp))
        else Text(passage(story.summary, language), maxLines = lines,
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    } else story.originalExcerpt()?.takeIf { language != "it" || it.lang == language }?.let { report ->
        Text(tr(R.string.original_excerpt, report.outlet, report.lang.uppercase()),
            style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.secondary)
        if (lines == Int.MAX_VALUE) ReadingText(passage(report.text, report.lang), actions?.takeIf { report.aiEligible }, original = true)
        else Text(passage(report.text, report.lang), maxLines = minOf(lines, 5),
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    }
}

// These are fixed home pages, kept separate from the evidence and its origin count.
internal fun newspaperHomes(language: String): List<Pair<String, String>> = when (language) {
    "it" -> listOf("Corriere della Sera" to "https://www.corriere.it/", "la Repubblica" to "https://www.repubblica.it/")
    "es" -> listOf("EL PAÍS" to "https://elpais.com/", "El Mundo" to "https://www.elmundo.es/")
    "de" -> listOf("Süddeutsche Zeitung" to "https://www.sueddeutsche.de/", "FAZ" to "https://www.faz.net/")
    "fr" -> listOf("Le Monde" to "https://www.lemonde.fr/", "Le Figaro" to "https://www.lefigaro.fr/")
    else -> listOf("The Guardian" to "https://www.theguardian.com/", "The Independent" to "https://www.independent.co.uk/")
}

@Composable
private fun OtherNewspapers(headline: String) {
    val context = LocalContext.current
    val language = LocalReaderResources.current.configuration.locales[0].language
    var open by rememberSaveable { mutableStateOf(false) }
    var failed by remember(language) { mutableStateOf<String?>(null) }
    var copied by remember(headline) { mutableStateOf(false) }
    HorizontalDivider()
    TextButton({ open = !open }, Modifier.expandedState(open)) {
        Text(tr(R.string.other_newspapers) + if (open) " −" else " +")
    }
    if (!open) return
    Text(tr(R.string.other_newspapers_hint), style = MaterialTheme.typography.bodySmall)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        newspaperHomes(language).forEach { (name, home) ->
            TextButton({
                failed = runCatching {
                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(home))
                        .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }.exceptionOrNull()?.let { home }
            }) { Text("$name ↗") }
        }
        if (headline.isNotBlank()) OutlinedButton({
            context.getSystemService(android.content.ClipboardManager::class.java)
                .setPrimaryClip(android.content.ClipData.newPlainText("Riscontro", headline))
            copied = true
        }) { Text(tr(if (copied) R.string.headline_copied else R.string.copy_headline)) }
    }
    failed?.let {
        Text(tr(R.string.browser_error), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        SelectionContainer { Text(it) }
    }
}
