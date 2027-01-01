package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

@Composable
internal fun ChoiceItem(label: String, current: Boolean, enabled: Boolean = true, pick: () -> Unit) {
    DropdownMenuItem({ Text(label) }, pick, Modifier.semantics { role = Role.RadioButton; selected = current },
        trailingIcon = { if (current) Text("✓", Modifier.clearAndSetSemantics {}) }, enabled = enabled)
}

@Composable
internal fun StudioMenu(label: String, choices: Map<String,String>, value: String,
                        enabled: Boolean, change: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        OutlinedButton({ open = true }, Modifier.fillMaxWidth().expandedState(open), enabled = enabled) {
            Text(label + " · " + choices[value].orEmpty(), Modifier.weight(1f))
            DisclosureMark(open)
        }
        DropdownMenu(open, { open = false }) {
            choices.forEach { (id, name) ->
                ChoiceItem(name, id == value) { open = false; change(id) }
            }
        }
    }
}

internal fun matchingParagraphs(claims: List<Claim>, query: String, filter: String,
                                marked: Set<Int>, source: String) = claims.indices.filter { index ->
    val c = claims[index]
    (source.isEmpty() || source in c.sources) && c.text.contains(query.trim(), ignoreCase = true) &&
        when (filter) {
            "figures" -> c.text.any(Char::isDigit)
            "multi" -> c.sources.distinct().size > 1
            "single" -> c.sources.distinct().size == 1
            "marked" -> index in marked
            else -> true
        }
}

internal fun citedText(claims: List<Claim>, references: Map<String,Source>): String {
    val ids = claims.flatMap { it.sources }.distinct()
    return claims.joinToString("\n\n") { c ->
        c.text + " " + c.sources.distinct().joinToString(" ") { "[${ids.indexOf(it) + 1}]" }
    } + "\n\n" + ids.mapIndexed { i,id ->
        val s = references.getValue(id)
        val link = s.url.toHttpUrlOrNull()?.takeIf { it.username.isEmpty() && it.password.isEmpty() }
        "[${i + 1}] ${s.outlet} · ${s.title} " + (link?.toString() ?: "")
    }.joinToString("\n")
}

internal fun Claim.hasReferences(references: Map<String, Source>) =
    sources.isNotEmpty() && sources.all { it in references }

internal fun List<Claim>.citationOrder(references: Map<String, Source>) =
    filter { it.hasReferences(references) }.flatMap { it.sources }.distinct()

internal typealias SourceExtras = @Composable (dismiss: () -> Unit) -> Unit

internal fun Claim.excerptsFor(source: Source): List<EvidencePassage> =
    if (!source.aiEligible || source.id !in sources) emptyList() else passages.filter {
        it.source == source.id && it.text.isNotBlank() && (it.text in source.title || it.text in source.text)
    }

@Composable
private fun EvidenceReport(
    source: Source, number: Int, excerpts: List<EvidencePassage>, actions: PassageActions?
) {
    val translated = excerpts.any { !it.translation_withheld && !it.translation.isNullOrBlank() }
    var original by remember(source, excerpts) { mutableStateOf(false) }
    // A cited headline is already shown by the report. Quote it once there.
    val passages = if (translated) excerpts else excerpts.filterNot { !it.translation_withheld && it.text == source.title }
    if (passages.isNotEmpty()) {
        val label = tr(if (translated) R.string.translated_item else R.string.read_excerpt)
        Text("[" + number + "] " + source.outlet + " · " + label,
            style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.secondary)
        for (excerpt in passages) {
            if (excerpt.translation_withheld) Text(tr(R.string.withheld_translation))
            val translation = excerpt.translation?.takeIf { !excerpt.translation_withheld && it.isNotBlank() }
            Text("«" + (translation ?: excerpt.text) + "»", Modifier.padding(vertical = 6.dp),
                style = MaterialTheme.typography.bodyLarge)
        }
        if (translated) {
            TextButton({ original = !original }, Modifier.expandedState(original)) {
                Text(tr(R.string.original_lang, source.lang.uppercase()))
                DisclosureMark(original)
            }
            if (original) excerpts.filter { !it.translation.isNullOrBlank() && it.text != source.title }.forEach {
                Text(passage("«" + it.text + "»", source.lang), style = MaterialTheme.typography.bodyLarge)
            }
        }
    }
    if (!translated || original) Report(source, compact = true, number = number, actions = actions,
        quotedHeadline = excerpts.any { it.text == source.title })
    else OriginalLink(source, compact = true)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ReadingSources(
    reports: List<Source>, actions: PassageActions? = null, extras: SourceExtras? = null,
    claims: List<Claim> = emptyList(), focus: Claim? = null, inline: Boolean = false, clear: () -> Unit = {}
) {
    val references = remember(reports) { reports.distinctBy { it.id }.associateBy { it.id } }
    val cited = remember(claims, references) { claims.citationOrder(references) }
    val order = remember(cited, references) { (cited + references.keys).distinct() }
    var open by remember { mutableStateOf(false) }
    if (inline) TextButton({ open = true }, Modifier.heightIn(min = 48.dp)) {
        Text(tr(R.string.sources) + " · " + order.size)
        DisclosureMark(open)
    } else FilledTonalButton({ open = true }, contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp)) {
        Icon(painterResource(R.drawable.reports), null)
        Spacer(Modifier.width(8.dp))
        Text(tr(R.string.sources) + " · " + order.size)
    }
    if (!open && focus == null) return
    fun dismiss() { open = false; clear() }
    val quotation = actions?.let { PassageActions(it.language) { text -> dismiss(); it.draft(text) } }
    ModalBottomSheet(onDismissRequest = ::dismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            Text(tr(if (focus == null) R.string.sources else R.string.article_citations),
                Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            TextButton(::dismiss) { Text(tr(R.string.close)) }
        }
        key(focus) {
            val sources = order.mapNotNull { references[it] }
            val news = sources.filterNot { it.social }
            var filter by remember { mutableStateOf(ReportFilter()) }
            val matches = filter.matching(news)
            val grouped = when {
                focus != null -> sources.filter { it.id in focus.sources }
                filter == ReportFilter() -> sources
                else -> matches + sources.filter { it.social }
            }
            LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (focus == null) {
                    if (extras != null && !inline) item { extras(::dismiss) }
                    if (news.size > 1) item { ReportTools(news, matches.size, filter) { filter = it } }
                }
                itemsIndexed(grouped, key = { _, source -> source.id }) { index, source ->
                    val number = order.indexOf(source.id) + 1
                    if (focus == null && cited.isNotEmpty() && filter == ReportFilter() &&
                        (index == 0 || index == cited.size)) {
                        Text(tr(if (index == 0) R.string.article_citations else R.string.read_originals),
                            Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
                    }
                    val excerpts = (focus?.let { listOf(it) } ?: claims).flatMap { it.excerptsFor(source) }.distinct()
                    EvidenceReport(source, number, excerpts, quotation)
                }
                if (inline && focus == null && extras != null) item { extras(::dismiss) }
                if (focus != null) item {
                    TextButton({ open = true; clear() }) { Text(tr(R.string.all_results) + " · " + order.size) }
                }
            }
        }
    }
}

@Composable
private fun ArticleParagraph(claim: Claim, references: Map<String,Source>, actions: PassageActions?,
    ids: List<String>, body: androidx.compose.ui.text.TextStyle, cite: (Claim) -> Unit) {
    if (claim.hasReferences(references)) {
        val sources = claim.sources.distinct()
        val marker = sources.joinToString(",", "[", "]") { (ids.indexOf(it) + 1).toString() }
        val quotation = actions?.takeIf { sources.all { references[it]?.aiEligible == true } }
        ReadingText(AnnotatedString(claim.text), quotation, Modifier.padding(bottom = 6.dp),
            body, citation = Citation(marker) { cite(claim) })
    } else Text(tr(R.string.insufficient))
}

@Suppress("DEPRECATION")
@Composable
internal fun StudioReading(claims: List<Claim>, references: Map<String,Source>, actions: PassageActions?,
    sections: List<ReadingSection>, reports: List<Source>, extras: SourceExtras?,
    query: String, search: (String) -> Unit,
    readingArea: ReadingArea?, followUp: @Composable () -> Unit, reset: @Composable () -> Unit) {
    // Saved because the list disposes the reading once it leaves the screen.
    // The caller keys this function by answer.
    var open by rememberSaveable { mutableStateOf(false) }
    var filter by rememberSaveable { mutableStateOf("all") }
    var source by rememberSaveable { mutableStateOf("") }
    var marked by rememberSaveable(stateSaver = setSaver<Int>()) { mutableStateOf(emptySet()) }
    var focus by rememberSaveable { mutableStateOf(false) }
    var large by rememberSaveable { mutableStateOf(false) }
    var space by rememberSaveable { mutableStateOf(false) }
    var page by rememberSaveable(query,filter,source) { mutableIntStateOf(0) }
    val matches = matchingParagraphs(claims, query, filter, marked, source)
    val pos = page.coerceIn(0, matches.lastIndex.coerceAtLeast(0))
    val shown = if (focus) matches.drop(pos).take(1) else matches
    val context = remember(sections, references) { sections.filter {
        it.title.isNotBlank() && it.claims.isNotEmpty() && it.claims.all { claim ->
            claim.hasReferences(references) && claim.sources.all { id -> references[id]?.aiEligible == true }
        }
    } }
    val all = remember(claims, context) { claims + context.flatMap { it.claims } }
    val ids = remember(all, references) { all.citationOrder(references) }
    var cited by remember { mutableStateOf<Claim?>(null) }
    if (matches.size < claims.size || query.isNotEmpty() || source.isNotEmpty() || filter != "all") {
        TextButton({ search(""); filter = "all"; source = "" }) {
            Text(tr(R.string.studio_clear) + " · ${matches.size}/${claims.size}")
        }
    }
    if (claims.isNotEmpty() && matches.isEmpty()) Text(tr(R.string.studio_empty))
    if (focus && matches.isNotEmpty()) {
        LinearProgressIndicator(progress = { (pos + 1f) / matches.size }, modifier = Modifier.fillMaxWidth())
        FlowRow {
            TextButton({ page = pos - 1 }, enabled = pos > 0) { Text(tr(R.string.studio_prev)) }
            TextButton({ focus = false }) { Text(tr(R.string.studio_all) + " · ${pos+1}/${matches.size}") }
            TextButton({ page = pos + 1 }, enabled = pos < matches.lastIndex) { Text(tr(R.string.studio_nextpage)) }
        }
    }
    val prompt = tr(R.string.deep_explain)
    val normal = MaterialTheme.typography.bodyLarge
    val size = normal.fontSize.value + if (large) 4 else 0
    val body = if (!large && !space) normal else normal.copy(fontSize = size.sp,
            lineHeight = (size * (if (space) 1.95 else 1.58)).sp)
    val visibleArea = readingArea?.takeIf { shown.size == claims.size }
    DisposableEffect(visibleArea) {
        onDispose { visibleArea?.layout = null }
    }
    Column(visibleArea?.modifier ?: Modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (index in shown) key(index) {
            val claim = claims[index]
            if (open || focus) Text(tr(R.string.studio_paragraph) + " ${index+1}", style = MaterialTheme.typography.labelMedium)
            Box(visibleArea?.mark(index) ?: Modifier) {
                ArticleParagraph(claim, references, actions, ids, body) { cited = it }
            }
            if (index == 0) claim.verification?.let { VerificationLine(it, references) }
            if (open || focus) FlowRow {
                TextButton({ marked = if (index in marked) marked - index else marked + index }) {
                    Text(tr(if (index in marked) R.string.studio_unmark else R.string.studio_mark) + " · ${index+1}")
                }
                if (actions != null && claim.sources.isNotEmpty() && claim.sources.all { references[it]?.aiEligible == true }) {
                    TextButton({ actions.draft(quotePrompt(prompt, claim.text)) }) { Text(prompt) }
                }
            }
        }
    }
    if (!focus && context.isNotEmpty()) {
        var more by rememberSaveable { mutableStateOf(false) }
        if (context.size > 3) TextButton({ more = !more }, Modifier.fillMaxWidth().expandedState(more)) {
            Text(tr(R.string.read_context) + " · " + context.size, Modifier.weight(1f))
            DisclosureMark(more)
        }
        if (context.size <= 3 || more) context.forEachIndexed { index, section ->
            key(index) {
                var expanded by rememberSaveable { mutableStateOf(false) }
                HorizontalDivider()
                TextButton({ expanded = !expanded }, Modifier.fillMaxWidth().heightIn(min = 48.dp).expandedState(expanded)) {
                    Text(section.title, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                    DisclosureMark(expanded)
                }
                if (expanded) section.claims.forEach {
                    ArticleParagraph(it, references, actions, ids, body) { claim -> cited = claim }
                }
            }
        }
    }
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        ReadingSources(reports, actions, { dismiss ->
            Column(Modifier.fillMaxWidth()) {
                if (claims.isEmpty()) reset()
                else TextButton({ open = true; dismiss() }) { Text(tr(R.string.studio_tools)) }
                extras?.invoke(dismiss)
            }
        }, all, cited) { cited = null }
        followUp()
        if (open) TextButton({ open = false }, Modifier.expandedState(true)) {
            Text(tr(R.string.studio_tools))
            DisclosureMark(true)
        }
    }
    if (open) {
        OutlinedTextField(query, search, Modifier.fillMaxWidth(), singleLine = true,
            label = { Text(tr(R.string.studio_find)) })
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((id,label) in listOf("all" to R.string.studio_all, "figures" to R.string.studio_figures,
                "single" to R.string.studio_single, "multi" to R.string.studio_multi, "marked" to R.string.studio_marked)) {
                FilterChip(filter == id, { filter = id }, { Text(tr(label)) })
            }
        }
        val choices = linkedMapOf("" to tr(R.string.studio_all))
        claims.citationOrder(references).forEach { id -> references[id]?.let { choices[id] = it.outlet + " · " + it.title.take(65) } }
        StudioMenu(tr(R.string.studio_source), choices, source, true) { source = it }
        SettingSwitch(tr(R.string.studio_larger), large) { large = it }
        SettingSwitch(tr(R.string.studio_spacing), space) { space = it }
        SettingSwitch(tr(R.string.studio_focus), focus) { focus = it }
        reset()
        val clipboard = LocalClipboardManager.current
        var copied by remember(shown) { mutableStateOf(false) }
        TextButton({
            clipboard.setText(AnnotatedString(citedText(shown.map { claims[it] }, references)))
            copied = true
        }, enabled = shown.isNotEmpty() && shown.all { claims[it].hasReferences(references) } &&
            ids.all { references[it]?.aiEligible == true }) {
            Text(tr(if (copied) R.string.studio_copied else R.string.studio_copy))
        }
    }
}
