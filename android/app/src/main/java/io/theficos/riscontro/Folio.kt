package io.theficos.riscontro

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.LocalTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

@Composable
internal fun FolioHeading(page: FrontPage, language: String, paused: Boolean) {
    val colors = MaterialTheme.colorScheme
    val copy = EditionLabels(language)
    val locale = if (language == "en") Locale.UK else Locale.forLanguageTag(language)
    val date = runCatching { LocalDate.parse(page.editorial?.day) }.getOrNull() ?: LocalDate.now()
    val edition = when (LocalTime.now().hour) {
        in 0..11 -> "morning"
        in 12..17 -> "afternoon"
        else -> "evening"
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 19.dp).padding(top = 12.dp)) {
        FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.align(Alignment.CenterVertically)) {
                Image(painterResource(R.drawable.mark), null, Modifier.size(28.dp))
                Spacer(Modifier.width(7.dp))
                Text("Riscontro", fontFamily = FontFamily.Serif, fontSize = 29.sp, lineHeight = 34.sp,
                    letterSpacing = (-1).sp, fontWeight = FontWeight.Bold)
            }
            if (!paused) Column(Modifier.align(Alignment.CenterVertically), horizontalAlignment = Alignment.End) {
                val count = copy("readCount").replace("%1",page.finishedCount.toString()).replace("%2",page.visible.size.toString())
                Text(count, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = colors.onSurfaceVariant,
                    style = MaterialTheme.typography.labelMedium)
                Row(Modifier.padding(top = 5.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    repeat(page.visible.size) { i ->
                        Box(Modifier.size(12.dp,4.dp).background(
                            if (i < page.finishedCount) colors.primary else colors.outlineVariant, RoundedCornerShape(4.dp)))
                    }
                }
            }
        }
        if (page.limited) Text(date.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL).withLocale(locale)) + if (date == LocalDate.now()) " · " + copy(edition) else "",
            Modifier.padding(top = 5.dp, bottom = 12.dp), color = colors.onSurfaceVariant, fontSize = 13.sp, lineHeight = 18.sp)
        else Text(copy("allStories"), Modifier.padding(vertical = 9.dp), style = MaterialTheme.typography.titleMedium)
        HorizontalDivider(thickness = 2.dp, color = colors.onSurface)
    }
}

@Composable
private fun Shield(color: Color) {
    Canvas(Modifier.size(16.dp)) {
        val u = size.width / 16
        val outline = Path().apply {
            moveTo(8*u,1*u); lineTo(14*u,3.5f*u); lineTo(14*u,8*u)
            quadraticTo(14*u,12*u,8*u,15*u); quadraticTo(2*u,12*u,2*u,8*u)
            lineTo(2*u,3.5f*u); close()
        }
        drawPath(outline,color,style=Stroke(1.3f*u))
        drawLine(color,Offset(5*u,8*u),Offset(7*u,10*u),1.3f*u,StrokeCap.Round)
        drawLine(color,Offset(7*u,10*u),Offset(11*u,6*u),1.3f*u,StrokeCap.Round)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun FolioProof(story: Story, issue: Edition, copy: EditionLabels) {
    val check = story.insight?.check ?: return
    val colors = MaterialTheme.colorScheme
    var show by remember(story.id,check) { mutableStateOf(false) }
    val excerpt = remember(check, issue) {
        check.visibleExcerpt(issue.events.asSequence().flatMap { it.sources })
    }
    val contrast = remember(check, issue) { check.visibleDifference(issue.events) }
    val score = check.displayScore(check.revision == 2 && check.status == "scored" && check.excerpt != null && excerpt == null)
    val warning = check.status == "conflict" || check.status == "correction"
    val grade = when {
        warning -> tr(check.labelId())
        score != null -> "$score/" + if (check.revision == 2) "5" else "4"
        else -> tr(check.gapId(contrast, excerpt))
    }
    val title = tr(R.string.desk_reliability) + " · " + grade
    val color = when {
        warning -> colors.error
        score != null -> colors.primary
        else -> colors.onSurfaceVariant
    }
    Row(Modifier.widthIn(max = 122.dp).heightIn(min = 48.dp)
        .clickable(role = Role.Button) { show = true }
        .semantics { contentDescription = title + " · " + story.editionHeadline },
        verticalAlignment = Alignment.CenterVertically) {
        Shield(color)
        Text(grade, Modifier.padding(start = 4.dp), color = color, style = MaterialTheme.typography.labelMedium)
    }
    if (!show) return
    // Coverage can span multiple developments. Keep the claim's source
    // list local, resolving explicit external evidence separately.
    val sources = story.sources.associateBy { it.id }
    ModalBottomSheet(onDismissRequest = { show = false }, containerColor = colors.surface,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp)
            .padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(title, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.headlineSmall)
                IconButton({ show = false }) {
                    val close = tr(R.string.close)
                    Text("×", Modifier.clearAndSetSemantics { contentDescription = close }, fontSize = 26.sp)
                }
            }
            Text(if (check.fact == story.title) story.title else story.editionHeadline, style = MaterialTheme.typography.titleMedium)
            VerificationLine(check, sources, events = issue.events, headline = if (check.fact == story.title) story.title else story.editionHeadline,
                scoped = !story.insight.edition?.detail.isNullOrBlank(), expandedOnly = true)
            val reports = sources.values.filter { it.hasOriginalLink() }
            val compare = check.revision == 2 && check.status == "unknown" && reports.size > 1
            if (reports.isNotEmpty()) Text(copy("articles") + " · " + reports.size,
                style = MaterialTheme.typography.titleSmall, color = colors.primary)
            if (compare) {
                Text(tr(R.string.desk_with_excerpt) + " · " + reports.count { it.hasExcerpt() } +
                    "\n" + tr(R.string.desk_origins) + " · " + countOrigins(reports),
                    style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
            }
            for (report in reports) {
                HorizontalDivider()
                OriginalLink(report,byline = true)
                if (compare) {
                    if (report.title.isNotBlank()) Text(report.title, style = MaterialTheme.typography.bodyMedium)
                    if (!report.hasExcerpt()) Text(tr(R.string.desk_gap_missing),
                        style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
                }
            }
        }
    }
}

// Navigation may group reports across stories. Reliability still belongs to the lead.
internal fun Edition.eventReports(story: Story): List<Source> {
    val episode = story.episode?.key
    val ids = editorial?.items?.firstOrNull { it.lead == story.id || story.id in it.members }?.members.orEmpty().toSet()
    val members = events.filter { it.id in ids || episode != null && it.episode?.key == episode }
    return (listOf(story) + members).flatMap { it.sources }
        .filterNot { it.social || it.local_only || it.context_only }.distinctBy { it.id }
}

internal data class ReportSections(val lead: List<Source>, val changes: List<Source>, val rest: List<Source>)

// Presentation only. Keep the original order in the reader and in citations.
internal fun Edition.reportSections(story: Story, reports: List<Source>, language: String): ReportSections {
    if (reports.size <= 4) return ReportSections(reports, emptyList(), emptyList())
    val direct = story.sources.mapTo(hashSetOf()) { it.id }
    val lead = reports.filter { it.id in direct }.take(3)
    val used = lead.mapTo(hashSetOf()) { it.id }
    val visible = reports.mapTo(hashSetOf()) { it.id }
    val changes = mutableListOf<Source>()
    val episode = story.episode
    if (episode != null) {
        val seen = hashSetOf(episode.step)
        data class Candidate(val source: Source, val step: String, val time: Long)
        val candidates = events.flatMap { row ->
            val stage = row.episode
            if (stage == null || stage.key != episode.key || stage.rank <= 0 || stage.step.isEmpty()) return@flatMap emptyList()
            row.sources.filter {
                it.id in visible && it.id !in direct && !it.retrospective && !it.update_only &&
                    !it.social && !it.local_only && !it.context_only && it.lang == language &&
                    it.title.isNotBlank() && '?' !in it.title && it.title.trim() != story.title.trim()
            }.map { Candidate(it, stage.step, runCatching { java.time.Instant.parse(it.published_at).toEpochMilli() }.getOrDefault(0L)) }
        }.sortedWith(compareByDescending<Candidate> { it.time }.thenBy { it.source.id })
        for ((source, step) in candidates) {
            if (step in seen || source.id in used) continue
            seen.add(step)
            used.add(source.id)
            changes.add(source)
            if (changes.size == 3) break
        }
    }
    val rest = reports.filterNot { it.id in used }
    val extra = if (changes.isEmpty()) 3 - lead.size else 0
    return ReportSections(lead + rest.take(extra), changes, rest.drop(extra))
}

@Composable
private fun ReportDisclosure(story: Story, issue: Edition, reports: List<Source>, language: String) {
    val copy = EditionLabels(language)
    val label = copy("episodeReports")
    var limit by rememberSaveable(story.id) { mutableIntStateOf(0) }
    var open by rememberSaveable(story.id) { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val outlets = reports.map { it.outlet }.filter(String::isNotBlank).distinct()
    Row(Modifier.fillMaxWidth().clickable(role = Role.Button) { open = !open; limit = 0 }
        .expandedState(open).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("$label · ${reports.size}", style = MaterialTheme.typography.labelLarge, color = colors.primary)
        Text(outlets.take(2).joinToString(" · ") + if (outlets.size > 2) "\u00a0+" + (outlets.size - 2) else "",
            Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
        CompositionLocalProvider(LocalContentColor provides colors.primary) { DisclosureMark(open) }
    }
    if (open) Column(Modifier.fillMaxWidth().padding(bottom = 14.dp).drawBehind {
        drawLine(colors.outlineVariant, Offset.Zero, Offset(0f, size.height), 3.dp.toPx())
    }.padding(start = 14.dp)) {
        val parts = remember(story,issue,language) { issue.reportSections(story, reports, language) }
        @Composable fun section(key: String) {
            Text(copy(key).uppercase(), Modifier.padding(top = 14.dp).semantics { heading() },
                style = MaterialTheme.typography.labelLarge, color = colors.primary)
        }
        val visible = parts.lead + parts.changes + parts.rest.take(limit)
        for ((index, report) in visible.withIndex()) {
            if (index > 0) HorizontalDivider(Modifier.padding(top = 12.dp))
            if (index == parts.lead.size && parts.changes.isNotEmpty()) section("developments")
            if (index == parts.lead.size + parts.changes.size) section("allCoverage")
            val time = localTime(report.published_at, LocalReaderResources.current.configuration.locales[0],
                java.time.ZoneId.systemDefault())
            FlowRow(verticalArrangement = Arrangement.Center) {
                OriginalLink(report, byline = true)
                Text(listOfNotNull(report.lang.uppercase(), time).joinToString(" · "),
                    Modifier.align(Alignment.CenterVertically).padding(start = 6.dp),
                    style = MaterialTheme.typography.labelSmall, color = colors.onSurfaceVariant)
            }
            if (report.title != story.editionHeadline) {
                Text(report.title, fontFamily = FontFamily.Serif, style = MaterialTheme.typography.bodyLarge)
            }
        }
        if (limit < parts.rest.size) TextButton({ limit += 6 }) {
            Text(copy("moreReports") + " · " + (parts.rest.size - limit))
            DisclosureMark(false)
        }
    }
}

@Composable
internal fun connectionColor(): Color =
    if (MaterialTheme.colorScheme.surface.luminance() < .4f) Color(0xFFFF9869) else Color(0xFFA94019)

// Match the cover on web. A long headline can stand alone, without
// truncating a publisher excerpt or hiding a change in the reader.
internal fun Story.coverSummary(language: String): String? {
    val headline = editionHeadline
    val text = visibleSummary(language)?.trim() ?: return null
    if (text == title.trim() || text == headline) return null
    if (insight?.edition?.detail.isNullOrBlank() && headline.length >= 100 &&
        headline.length + text.length > 280) return null
    return text
}

@Composable
internal fun FolioRow(story: Story, page: FrontPage?, snapshot: Snapshot, state: ReadingState,
    first: Boolean, open: () -> Unit, explore: (EditionPath) -> Unit,
    linkCount: Int = 0, openLinks: () -> Unit = {}, tools: @Composable () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val copy = EditionLabels(snapshot.editionLanguage)
    val issue = requireNotNull(snapshot.edition)
    val archived = snapshot.archived.any { it.id == story.id }
    val reports = remember(issue, story, archived) {
        if (archived) story.sources.filter { it.visibleReport() } else issue.eventReports(story)
    }
    val pair = page?.partner(story)
    val start = pair?.a == story
    val path = if (start) pair else page?.related(story)
    val branch = pair == null && (path != null || linkCount > 0)
    val rail = pair != null || branch
    val orange = connectionColor()
    val read = page != null && state == ReadingState.READ && !snapshot.profile.paused
    val label = story.insight?.edition?.section?.takeIf { it.isNotBlank() }
        ?: story.topic.takeIf { it.isNotBlank() && story.country == "WORLD" && !story.knownWorld }
        ?: listOf(localCountry(story.country),story.topic).filter(String::isNotBlank).distinct().joinToString(" · ")
    val language = story.readingLanguage(snapshot.editionLanguage,true)
    val change = if (!read && state != ReadingState.IN_PROGRESS) story.catchUp(issue.events,snapshot.profile) else null
    val spacing = if (LocalAppearance.current.compact) 8.dp else 13.dp
    val size = LocalAppearance.current.size
    Box(Modifier.fillMaxWidth().padding(horizontal = 19.dp).drawBehind {
        if (rail) {
            val x = 9.dp.toPx()
            val y = if (start || branch) 23.dp.toPx() else this.size.height - 23.dp.toPx()
            val end = when {
                branch -> this.size.height - 24.dp.toPx()
                start -> this.size.height
                else -> 0f
            }
            drawLine(orange,Offset(x,y),Offset(x,end),2.dp.toPx())
            if (branch) drawCircle(orange,4.dp.toPx(),Offset(x,end))
            drawCircle(colors.surface,5.dp.toPx(),Offset(x,y))
            drawCircle(orange,5.dp.toPx(),Offset(x,y),style=Stroke(2.5.dp.toPx()))
        }
    }) {
        Column(Modifier.fillMaxWidth().padding(start = if (rail) 30.dp else 0.dp)) {
            if (pair != null && !start) HorizontalDivider()
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                val prefix = when (state) {
                    ReadingState.READ -> if (read) "✓ " else ""
                    ReadingState.UPDATED -> tr(R.string.refine_updated) + " · "
                    ReadingState.IN_PROGRESS -> tr(R.string.feed_in_progress) + " · "
                    else -> ""
                }
                val section = listOfNotNull(if (archived) tr(R.string.archive) else null, pair?.topic,label).distinctBy { it.lowercase() }.joinToString(" · ")
                Text(prefix + section.uppercase(Locale.forLanguageTag(snapshot.editionLanguage)),
                    Modifier.weight(1f).padding(end = 4.dp, top = 5.dp, bottom = 5.dp),
                    fontSize = 11.sp, lineHeight = 15.sp, letterSpacing = .65.sp, fontWeight = FontWeight.Bold,
                    color = if (rail) orange else colors.primary)
                FolioProof(story,issue,copy)
                tools()
            }
            Column(Modifier.fillMaxWidth().clickable(role = Role.Button,onClick = open)
                .padding(bottom = if (reports.size > 1) 0.dp else spacing)) {
                val large = first && !read
                Text(passage(story.editionHeadline,language),Modifier.semantics { heading() },
                    fontFamily = FontFamily.Serif, fontWeight = if (large) FontWeight.Bold else FontWeight.Normal,
                    fontSize = (size + if (large) 11 else 3).sp, lineHeight = (size + if (large) 13 else 6).sp,
                    letterSpacing = if (large) (-.85).sp else (-.3).sp,
                    color = if (read) colors.onSurfaceVariant else colors.onSurface)
                val deck = if (change != null) (change.first?.let { tr(it)+" · " } ?: "") + change.second
                    else if (large) story.coverSummary(language) else null
                if (!deck.isNullOrBlank()) Text(passage(deck,language),Modifier.padding(top = 8.dp),
                    color = if (change == null) colors.onSurfaceVariant else colors.primary,
                    fontSize = (size - 2).sp, lineHeight = (size + 4).sp,
                    maxLines = if (change == null && deck.length > 240) 4 else Int.MAX_VALUE, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            }
            if (reports.size > 1) ReportDisclosure(story, issue, reports, snapshot.editionLanguage)
            if (path != null || branch) {
                val text = when {
                    path == null -> copy("reason_coverage") + " · " + linkCount
                    start -> copy("connection")
                    else -> copy("mapExtra") + " · " + path.topic
                }
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .clickable(role = Role.Button) { if (path != null) explore(path) else openLinks() },
                    verticalAlignment = Alignment.CenterVertically) {
                    Text(text, Modifier.weight(1f, fill = false), color = orange,
                        style = MaterialTheme.typography.labelLarge)
                    Text(" →", Modifier.clearAndSetSemantics {}, color = orange, style = MaterialTheme.typography.titleMedium)
                }
            }
        }
        if (!start) HorizontalDivider(Modifier.align(Alignment.BottomCenter))
    }
}

@Composable
internal fun FolioNav(language: String, current: Section, navigate: (Section)->Unit, menu: Boolean, more: ()->Unit) {
    val colors = MaterialTheme.colorScheme
    val entries = listOf(Section.TODAY,Section.EXPLORE,Section.WATCH,null)
    Surface(color = colors.surfaceContainer) {
        Row(Modifier.fillMaxWidth().padding(vertical = 5.dp)) {
            for ((i,entry) in entries.withIndex()) {
                val label = when(entry) {
                    Section.WATCH -> EditionLabels(language)("followingTab")
                    null -> tr(R.string.more_sections)
                    else -> tr(entry.label)
                }
                val chosen = if (menu || current !in entries) entry == null else entry == current
                val color = if (chosen) colors.primary else colors.onSurfaceVariant
                Column(Modifier.weight(1f).clickable(role=Role.Button) { if (entry==null) more() else navigate(entry) }
                    .semantics { selected = chosen }.padding(vertical = 2.dp),horizontalAlignment=Alignment.CenterHorizontally) {
                    Box(Modifier.size(58.dp,29.dp).background(if (chosen) colors.primaryContainer else Color.Transparent,
                        RoundedCornerShape(18.dp)),contentAlignment = Alignment.Center) {
                        Canvas(Modifier.size(20.dp)) {
                            val u=size.width/20
                            fun p(x:Int,y:Int)=Offset(x*u,y*u)
                            fun line(x:Int,y:Int,a:Int,b:Int)=drawLine(color,p(x,y),p(a,b),1.6f*u,StrokeCap.Round)
                            when (i) {
                                0 -> {
                                    line(2,3,2,16); line(2,3,10,5); line(10,5,18,3); line(18,3,18,16)
                                    line(2,16,10,18); line(10,18,18,16); line(10,5,10,18)
                                }
                                1 -> {
                                    line(9,6,5,14); line(11,6,15,14)
                                    for (point in listOf(p(10,4),p(4,16),p(16,16))) drawCircle(color,2.4f*u,point,style=Stroke(1.6f*u))
                                }
                                2 -> {
                                    line(4,2,16,2);line(4,2,4,18);line(16,2,16,18)
                                    line(4,18,10,13);line(10,13,16,18)
                                }
                                else -> for (x in listOf(3,10,17)) drawCircle(color,1.65f*u,p(x,10))
                            }
                        }
                    }
                    Text(label,Modifier.padding(top=3.dp),color=color,style=MaterialTheme.typography.labelMedium)
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun FolioMenu(dismiss: () -> Unit, navigate: (Section)->Unit, settings: ()->Unit,
    refresh: ()->Unit, busy: Boolean, leads: (() -> Unit)?, tools: (() -> Unit)?) {
    ModalBottomSheet(onDismissRequest = dismiss, containerColor = MaterialTheme.colorScheme.surface,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 22.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(tr(R.string.more_sections), Modifier.weight(1f).semantics { heading() },
                    style = MaterialTheme.typography.headlineMedium)
                IconButton(dismiss) {
                    val close = tr(R.string.close)
                    Text("×", Modifier.clearAndSetSemantics { contentDescription = close }, fontSize = 26.sp)
                }
            }
            HorizontalDivider()
            BoxWithConstraints(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                val columns = if (maxWidth < 300.dp || androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.2f) 1 else 2
                val shortcuts = listOf(Section.SEARCH, Section.SAVED, Section.UPDATES, Section.RECENT)
                Column {
                    for (line in shortcuts.chunked(columns)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            for (section in line) {
                                Row(Modifier.weight(1f).clickable(role = Role.Button) { navigate(section) }
                                    .heightIn(min = 48.dp).padding(vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically) {
                                    MenuIcon(section)
                                    Text(tr(section.label), Modifier.padding(start = 9.dp),
                                        style = MaterialTheme.typography.titleMedium)
                                }
                            }
                        }
                    }
                }
            }
            HorizontalDivider()
            for (section in listOf(Section.BRIEFING, Section.WEEK, Section.ASK)) {
                MenuRow(tr(section.label)) { navigate(section) }
            }
            if (leads != null) MenuRow(tr(R.string.signal_leads), action = leads)
            HorizontalDivider()
            if (tools != null) MenuRow(tr(R.string.studio_tools), action = tools)
            MenuRow(tr(R.string.settings), action = settings)
            MenuRow(tr(R.string.refresh), !busy, refresh)
            Spacer(Modifier.height(16.dp))
        }
    }
}

@Composable
private fun MenuRow(label: String, enabled: Boolean = true, action: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Button, onClick = action)
        .heightIn(min = 48.dp).padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
        Text("›", Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.primary, fontSize = 22.sp)
    }
}

@Composable
private fun MenuIcon(section: Section) {
    val ink = MaterialTheme.colorScheme.primary
    Canvas(Modifier.size(20.dp)) {
        val unit = size.width / 24
        val stroke = Stroke(width = 1.9f * unit, cap = StrokeCap.Round)
        fun point(x: Int, y: Int) = Offset(x * unit, y * unit)
        fun line(x: Int, y: Int, u: Int, v: Int) =
            drawLine(ink, point(x,y), point(u,v), stroke.width, StrokeCap.Round)
        when (section) {
            Section.SEARCH -> {
                drawCircle(ink, 7.5f * unit, point(10,10), style = stroke)
                line(16,16,22,22)
            }
            Section.SAVED -> {
                line(5,3,19,3); line(5,3,5,21); line(19,3,19,21)
                line(5,21,12,16); line(12,16,19,21)
            }
            Section.UPDATES -> {
                drawPath(Path().apply {
                    moveTo(3*unit,17*unit)
                    quadraticTo(6*unit,14*unit,6*unit,9*unit)
                    cubicTo(6*unit,unit,18*unit,unit,18*unit,9*unit)
                    quadraticTo(18*unit,14*unit,21*unit,17*unit)
                    close()
                }, ink, style = stroke)
                line(10,21,14,21)
            }
            Section.RECENT -> {
                drawCircle(ink, 9.5f * unit, center, style = stroke)
                line(12,6,12,12); line(12,12,16,14)
            }
            else -> Unit
        }
    }
}
