package io.theficos.riscontro

import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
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
internal fun StoryMenu(reader: Reader, snapshot: Snapshot, story: Story, removing: Boolean, confirm: (Boolean) -> Unit, settings: () -> Unit) {
    val profile = snapshot.profile
    val archived = snapshot.archived.any { it.id == story.id }
    val saved = story.saved(profile)
    val followKey = story.followKey(profile)
    val followed = followKey != null
    fun unsave() = reader.edit(*(story.aliases + story.id).map { Edit("saved", it, false) }.toTypedArray())
    if (removing) ConfirmAction(R.string.discard_archive, R.string.unsave, { confirm(false) }) {
        confirm(false)
        unsave()
    }
    var show by remember(story.id) { mutableStateOf(false) }
    TextButton({ when {
        saved && archived -> confirm(true)
        saved -> unsave()
        else -> reader.edit(Edit("saved", story.id, true))
    } }) { Text(tr(if (saved) R.string.unsave else R.string.save)) }
    Box {
        TextButton({ show = true }, Modifier.expandedState(show)) { Text(tr(R.string.more_sections) + " ⋯") }
        DropdownMenu(expanded = show, onDismissRequest = { show = false }) {
            DropdownMenuItem(text = { Text(tr(if (followed) R.string.unfollow else R.string.follow)) }, onClick = {
                show = false
                if (followed) reader.edit(*(story.thread + story.id).map { Edit("following", it, false) }.toTypedArray())
                else reader.edit(Edit("following", story.id, true))
            })
            DropdownMenuItem(text = { Text(tr(R.string.settings)) }, onClick = { show = false; settings() })
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Detail(reader: Reader, screen: Screen, story: Story, covered: Boolean, next: Story?,
    showNavigation: (Boolean) -> Unit, advance: (String) -> Unit, open: (String) -> Unit) {
    val snapshot = screen.snapshot
    val profile = snapshot.profile
    val edition = snapshot.edition ?: return
    val display = story.readingLanguage(snapshot.editionLanguage, edition.live)
    val archived = snapshot.archived.any { it.id == story.id }
    val followKey = story.followKey(profile)
    var showTimeline by rememberSaveable(story.id) { mutableStateOf(false) }
    var originals by rememberSaveable(story.id) { mutableStateOf(false) }
    val research = remember(snapshot.session?.id, story.id, story.version, snapshot.editionLanguage) { StoryResearch() }
    val related = remember(edition, snapshot.archived, story) {
        (edition.events + snapshot.archived).filter { it.id in story.timeline }.distinctBy { it.id }.sortedBy { it.date }
    }
    val evidence = remember(story, related) { (listOf(story) + related).flatMap { it.sources }.distinctBy { it.id }.associateBy { it.id } }
    var question by remember { mutableStateOf("") }
    var suggested by remember { mutableStateOf<String?>(null) }
    var token by remember { mutableStateOf("") }
    val needsToken = edition.route != null && !edition.managed
    val answers = screen.answer?.takeIf { !archived && it.matches(story, snapshot.editionLanguage) &&
        snapshot.editionLanguage == profile.language }
    LaunchedEffect(story.id, story.version) {
        if (!profile.paused) reader.edit(Edit("read", story.id, cursor = story.cursor()))
    }
    val sources = remember(story.sources) { story.sources.distinctBy { it.id } }
    val reports = remember(sources) { sources.filterNot { it.social } }
    val numbers = remember(sources) { sources.mapIndexed { i, source -> source.id to i + 1 }.toMap() }
    val filterable = reports.size > 1
    var reportFilter by remember(story.id, filterable) { mutableStateOf(ReportFilter()) }
    val matches = remember(sources, reportFilter) { reportFilter.matching(sources) }
    val list = rememberLazyListState()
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
    var awaitingComparison by remember(story.id, story.version) { mutableStateOf(false) }
    // Only move the reader after a deliberate request, never on a background refresh.
    LaunchedEffect(awaitingComparison, story.claims, screen.problem) {
        if (awaitingComparison && (sections.isNotEmpty() || screen.problem != null)) {
            if (screen.problem == null) {
                originals = false
                list.animateScrollToItem(3)
            }
            awaitingComparison = false
        }
    }
    val measure = if (LocalAppearance.current.narrow) 510.dp else 710.dp
    LazyColumn(Modifier.widthIn(max = measure).fillMaxWidth().semantics {
        paneTitle = story.title
        isTraversalGroup = true
    }, state = list, contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            if (archived) Text(tr(R.string.archive), fontWeight = FontWeight.Bold)
            FlowRow(verticalArrangement = Arrangement.Center, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (edition.live) reports.firstOrNull()?.let { OriginalLink(it, byline = true) }
                Text(displayDay(story.localDay()), Modifier.align(androidx.compose.ui.Alignment.CenterVertically),
                    style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            ReadingText(passage(story.title, display), actions,
                Modifier.padding(bottom = 10.dp).semantics { heading() }, MaterialTheme.typography.headlineMedium,
                original = reports.any { it.title == story.title })
            val article = answers?.article == true && !answers.fallback && answers.claims.isNotEmpty()
            if (!article) StoryExtract(story, display, Int.MAX_VALUE, actions)
        }
        item(key = "reading:" + story.id) {
            if (edition.route != null && (available || answers != null)) {
                if (available && needsToken) {
                    AiNotice(snapshot, true)
                    Secret(token, { token = it }, R.string.token)
                }
                Exploration(story, answers, evidence, enabled, screen.busy, question, { question = it }, reader::clearConversation,
                    snapshot.learnedStyle(story), { reader.forgetStyle(story) },
                    suggestion = suggested, consumed = { suggested = null }, canQuote = available) { text, article, web ->
                    reader.ask(story, text, token, article, web)
                    token = ""
                }
            }
            if (edition.live && (!available || needsToken || screen.problem != null || (answers?.claims?.isEmpty() == true && answers.background.isNullOrEmpty()))) {
                Discovery(reader, screen, story = story, state = research, secondary = available, scope = scope)
            }
        }
        item(key = "sources:" + story.id) {
            FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton({
                    originals = !originals
                    if (originals) scope.launch { list.animateScrollToItem(2) }
                }, Modifier.expandedState(originals)) {
                    Text(tr(R.string.sources) + " · " + reports.size)
                    DisclosureMark(originals)
                }
                if (sections.isEmpty()) {
                    if (available && (!edition.live || story.aiOriginCount >= 2)) {
                        TextButton({
                            awaitingComparison = true
                            reader.compare(story, token)
                            token = ""
                        }, enabled = enabled) {
                            Text(tr(R.string.compare) + if (edition.live) " · " + tr(R.string.one_cost) else "")
                        }
                    } else LocalComparison(story.sources)
                }
            }
            if (originals) {
                Text(listOf(localCountry(story.country), story.topic).filter(String::isNotBlank).joinToString(" · "),
                    style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (followKey != null) {
                    val confirmation = profile.rules[followKey]?.confirm == true
                    FilterChip(confirmation, { reader.edit(Edit("confirmation", followKey, !confirmation)) },
                        { Text(tr(R.string.wait_for_second)) })
                    profile.rules[followKey]?.until?.let { Text(tr(R.string.follow_until, displayDay(it))) }
                }
                if (watchMatch != null) Text(tr(R.string.matches_watch, watchMatch), style = MaterialTheme.typography.labelLarge)
                if (hasPrivate) Text(tr(R.string.personal_headlines), style = MaterialTheme.typography.bodySmall)
            }
            if (edition.live && (originals || story.signal() in listOf(R.string.signal_correction,
                    R.string.signal_conflict, R.string.signal_uncertain))) EvidenceSignal(story)
        }
        if (originals) {
            if (filterable) item(key = "report-tools:${story.id}") {
                ReportTools(reports, matches.size, reportFilter) { reportFilter = it }
            }
            items(matches + sources.filter { it.social }, key = { "source:${it.id}" }, contentType = { "source" }) {
                Report(it, compact = true, number = numbers[it.id], actions = actions)
            }
            if (edition.live) item(key = "other-newspapers") { OtherNewspapers(story.title) }
        }
        if (sections.isNotEmpty()) item(key = "comparison-heading") {
            HorizontalDivider()
            Text(tr(if (edition.live) R.string.generated_comparison else R.string.demo_comparison),
                Modifier.padding(top = 12.dp).semantics { heading() },
                style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        items(sections, key = { "comparison:${story.id}:${it.kind}" }) { section ->
            ComparisonCard(section, evidence, actions)
        }
        if (related.isNotEmpty()) item(key = "timeline:" + story.id) {
            TextButton({ showTimeline = !showTimeline }, Modifier.expandedState(showTimeline)) {
                Text(tr(R.string.timeline) + " · " + related.size)
                DisclosureMark(showTimeline)
            }
        }
        if (showTimeline) items(related, key = { "related:${it.id}" }, contentType = { "related" }) { other ->
            val relation = when (story.links.find { it.id == other.id }?.kind) {
                "background" -> R.string.background_story
                "follow-up" -> R.string.follow_story
                "reaction" -> R.string.reaction_story
                else -> R.string.timeline
            }
            TextButton({ open(other.id) }, Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(displayDay(other.localDay()) + " · " + tr(relation), style = MaterialTheme.typography.labelMedium)
                    Text(other.title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                }
            }
        }
        item(key = "reading-end") {
            HorizontalDivider()
            if (next != null) TextButton({ advance(next.id) }, Modifier.fillMaxWidth().padding(top = 12.dp)) {
                Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                    Text(tr(R.string.next_story), style = MaterialTheme.typography.labelLarge)
                    Text(next.title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                }
            }
            if (list.canScrollBackward) TextButton({ scope.launch { list.scrollToItem(0); navigation(true) } }, Modifier.fillMaxWidth()) {
                Text(tr(R.string.story_top))
            }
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
                        Text(listOf(source.outlet, source.origin).filter(String::isNotBlank).distinct().joinToString(" · "),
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
    Text(listOf(source.outlet, source.origin).filter(String::isNotBlank).distinct().joinToString(" · "),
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
internal fun Report(source: Source, compact: Boolean = false, number: Int? = null, actions: PassageActions? = null) {
    Column {
        if (number != null) ReportCredit(source, number)
        else if (!compact) SourceLabel(source)
        val quotation = actions?.takeIf { source.aiEligible }
        ReadingText(passage(source.title, source.lang), quotation, Modifier.semantics { heading() },
            if (compact) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge, original = true)
        if ((!compact || number != null) && source.byline.isNotBlank()) Text(source.byline, style = MaterialTheme.typography.bodySmall)
        if (!compact && source.text.isNotBlank()) ReadingText(passage(source.text, source.lang), quotation, original = true)
        OriginalLink(source, compact, report = true)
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

@Composable
private fun Heading(label: Int) {
    HorizontalDivider()
    Text(tr(label), Modifier.padding(top = 14.dp).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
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
internal fun ClaimPassage(claim: Claim, sources: Map<String, Source>,
    body: androidx.compose.ui.text.TextStyle = MaterialTheme.typography.bodyLarge, actions: PassageActions? = null) {
    var expanded by rememberSaveable(claim) { mutableStateOf(false) }
    val ids = claim.sources.distinct()
    val evidence = ids.mapNotNull { sources[it] }
    if (evidence.isEmpty() || evidence.size != ids.size) {
        Text(tr(R.string.insufficient), Modifier.padding(vertical = 12.dp))
        return
    }
    val quotation = actions?.takeIf { evidence.all { it.aiEligible } }
    ReadingText(AnnotatedString(claim.text), quotation, style = body)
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
    if (story.summary.isNotBlank()) {
        if (lines == Int.MAX_VALUE) ReadingText(passage(story.summary, language), actions, Modifier.padding(top = 6.dp))
        else Text(passage(story.summary, language), Modifier.padding(top = 6.dp), maxLines = lines,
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

@OptIn(ExperimentalLayoutApi::class)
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
