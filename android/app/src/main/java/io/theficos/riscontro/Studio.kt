package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

internal val angles = linkedMapOf(
    "general" to R.string.studio_general, "timeline" to R.string.studio_timeline,
    "people" to R.string.studio_people, "numbers" to R.string.studio_numbers,
    "impact" to R.string.studio_impact, "causes" to R.string.studio_causes,
    "evidence" to R.string.studio_evidence, "voices" to R.string.studio_voices,
    "next" to R.string.studio_next, "glossary" to R.string.studio_glossary,
    "geography" to R.string.studio_geography, "costs" to R.string.studio_costs,
    "method" to R.string.studio_method, "rules" to R.string.studio_rules,
    "updates" to R.string.studio_updates
)
internal val explanations = mapOf(
    "news" to R.string.studio_hintnews, "plain" to R.string.studio_hintplain,
    "technical" to R.string.studio_hinttechnical, "narrative" to R.string.studio_hintnarrative,
    "brief" to R.string.studio_hintbrief, "analysis" to R.string.studio_hintanalysis
)
internal val promptsLibrary = listOf(
    R.string.studio_qdates, R.string.studio_qpeople, R.string.studio_qdata,
    R.string.studio_qcompare, R.string.studio_qorigin, R.string.studio_qclaim,
    R.string.studio_qcontext, R.string.studio_qmissing, R.string.studio_qlimits,
    R.string.studio_qchange, R.string.studio_qterms, R.string.studio_qcorrect
)

@Composable
internal fun StudioMenu(label: String, choices: Map<String,String>, value: String,
                        enabled: Boolean, change: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        OutlinedButton({ open = true }, Modifier.fillMaxWidth().then(expandedState(open)), enabled = enabled) {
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

@Suppress("DEPRECATION")
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun StudioReading(claims: List<Claim>, references: Map<String,Source>, busy: Boolean,
                           explain: (String) -> Unit) {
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
    val ids = claims.flatMap { it.sources }.distinct()
    val words = remember(claims) { claims.sumOf { Regex("\\S+").findAll(it.text).count() } }
    Text("$words " + tr(R.string.studio_words) + " · " + tr(R.string.evidence_count, ids.size),
        style = MaterialTheme.typography.labelLarge)
    OutlinedButton({ open = !open }, Modifier.fillMaxWidth().then(expandedState(open))) {
        Text(tr(R.string.studio_tools), Modifier.weight(1f))
        DisclosureMark(open)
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
        }, enabled = shown.isNotEmpty() && ids.all { references[it]?.aiEligible == true }) {
            Text(tr(if (copied) R.string.studio_copied else R.string.studio_copy))
        }
    }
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
        val size = if (large) 21 else 16
        val body = if (!large && !space) MaterialTheme.typography.bodyLarge else MaterialTheme.typography.bodyLarge.copy(fontSize = size.sp,
            lineHeight = (size * (if (space) 1.95 else 1.5)).sp)
        if (open || focus) Text(tr(R.string.studio_paragraph) + " ${index+1}", style = MaterialTheme.typography.labelMedium)
        ClaimPassage(claim, references, body)
        if (open || focus) FlowRow {
            TextButton({ marked = if (index in marked) marked - index else marked + index }) {
                Text(tr(if (index in marked) R.string.studio_unmark else R.string.studio_mark) + " · ${index+1}")
            }
            TextButton({ explain(quotePrompt(prompt, claim.text)) }, enabled = !busy) { Text(prompt) }
        }
    }
}
