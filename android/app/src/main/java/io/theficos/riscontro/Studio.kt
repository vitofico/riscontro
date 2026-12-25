package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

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
                DropdownMenuItem(text = { Text(if (id == value) "✓ $name" else name) },
                    onClick = { open = false; change(id) })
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

private val word = Regex("\\S+")
internal fun articleWordCount(claims: List<Claim>, references: Map<String, Source>) =
    claims.filter { it.hasReferences(references) }.sumOf { word.findAll(it.text).count() }

internal fun List<Claim>.citationOrder(references: Map<String, Source>) =
    filter { it.hasReferences(references) }.flatMap { it.sources }.distinct()

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ArticleSources(
    shown: List<String>, order: List<String>, references: Map<String, Source>,
    actions: PassageActions?, dismiss: () -> Unit
) {
    ModalBottomSheet(onDismissRequest = dismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp),
            verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            Text(tr(R.string.article_citations), Modifier.weight(1f).semantics { heading() },
                style = MaterialTheme.typography.titleLarge)
            TextButton(dismiss) { Text(tr(R.string.close)) }
        }
        val quotation = actions?.let { PassageActions(it.language) { text -> dismiss(); it.draft(text) } }
        LazyColumn(contentPadding = PaddingValues(16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            itemsIndexed(shown, key = { _, id -> id }) { _, id ->
                val source = references[id] ?: return@itemsIndexed
                Text("[" + (order.indexOf(id) + 1) + "]", color = MaterialTheme.colorScheme.secondary,
                    style = MaterialTheme.typography.labelLarge)
                Report(source, actions = quotation)
            }
        }
    }
}

@Suppress("DEPRECATION")
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun StudioReading(claims: List<Claim>, references: Map<String,Source>, actions: PassageActions?) {
    if (claims.isEmpty()) return
    var open by remember { mutableStateOf(false) }
    var query by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf("all") }
    var source by remember { mutableStateOf("") }
    var marked by remember { mutableStateOf(setOf<Int>()) }
    var focus by remember { mutableStateOf(false) }
    var large by remember { mutableStateOf(false) }
    var space by remember { mutableStateOf(false) }
    var page by remember(query,filter,source) { mutableIntStateOf(0) }
    val matches = matchingParagraphs(claims, query, filter, marked, source)
    val pos = page.coerceIn(0, matches.lastIndex.coerceAtLeast(0))
    val shown = if (focus) matches.drop(pos).take(1) else matches
    val ids = remember(claims, references) { claims.citationOrder(references) }
    var cited by remember(claims, references) { mutableStateOf<List<String>?>(null) }
    cited?.let { ArticleSources(it, ids, references, actions) { cited = null } }
    if (matches.size < claims.size || query.isNotEmpty() || source.isNotEmpty() || filter != "all") {
        TextButton({ query = ""; filter = "all"; source = "" }) {
            Text(tr(R.string.studio_clear) + " · ${matches.size}/${claims.size}")
        }
    }
    if (matches.isEmpty()) Text(tr(R.string.studio_empty))
    if (focus && matches.isNotEmpty()) {
        LinearProgressIndicator(progress = { (pos + 1f) / matches.size }, modifier = Modifier.fillMaxWidth())
        FlowRow {
            TextButton({ page = pos - 1 }, enabled = pos > 0) { Text(tr(R.string.studio_prev)) }
            TextButton({ focus = false }) { Text(tr(R.string.studio_all) + " · ${pos+1}/${matches.size}") }
            TextButton({ page = pos + 1 }, enabled = pos < matches.lastIndex) { Text(tr(R.string.studio_nextpage)) }
        }
    }
    val prompt = tr(R.string.deep_explain)
    for (index in shown) key(index) {
        val claim = claims[index]
        val normal = MaterialTheme.typography.bodyLarge
        val size = normal.fontSize.value + if (large) 4 else 0
        val body = if (!large && !space) normal else normal.copy(fontSize = size.sp,
            lineHeight = (size * (if (space) 1.95 else 1.58)).sp)
        if (open || focus) Text(tr(R.string.studio_paragraph) + " ${index+1}", style = MaterialTheme.typography.labelMedium)
        if (claim.hasReferences(references)) {
            val sources = claim.sources.distinct()
            val marker = sources.joinToString(",", "[", "]") { (ids.indexOf(it) + 1).toString() }
            val quotation = actions?.takeIf { sources.all { references[it]?.aiEligible == true } }
            ReadingText(AnnotatedString(claim.text), quotation, Modifier.padding(bottom = 6.dp),
                body, citation = Citation(marker) { cited = sources })
        } else Text(tr(R.string.insufficient))
        if (open || focus) FlowRow {
            TextButton({ marked = if (index in marked) marked - index else marked + index }) {
                Text(tr(if (index in marked) R.string.studio_unmark else R.string.studio_mark) + " · ${index+1}")
            }
            if (actions != null && claim.sources.isNotEmpty() && claim.sources.all { references[it]?.aiEligible == true }) {
                TextButton({ actions.draft(quotePrompt(prompt, claim.text)) }) { Text(prompt) }
            }
        }
    }
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        if (ids.isNotEmpty()) TextButton({ cited = ids }) {
            Text(tr(R.string.article_citations) + " · " + ids.size)
        }
        TextButton({ open = !open }, Modifier.expandedState(open)) {
            Text(tr(R.string.studio_tools))
            DisclosureMark(open)
        }
    }
    if (open) {
        OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), singleLine = true,
            label = { Text(tr(R.string.studio_find)) })
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((id,label) in listOf("all" to R.string.studio_all, "figures" to R.string.studio_figures,
                "single" to R.string.studio_single, "multi" to R.string.studio_multi, "marked" to R.string.studio_marked)) {
                FilterChip(filter == id, { filter = id }, { Text(tr(label)) })
            }
        }
        val choices = linkedMapOf("" to tr(R.string.studio_all))
        ids.forEach { id -> references[id]?.let { choices[id] = it.outlet + " · " + it.title.take(65) } }
        StudioMenu(tr(R.string.studio_source), choices, source, true) { source = it }
        SettingSwitch(tr(R.string.studio_larger), large) { large = it }
        SettingSwitch(tr(R.string.studio_spacing), space) { space = it }
        SettingSwitch(tr(R.string.studio_focus), focus) { focus = it }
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
