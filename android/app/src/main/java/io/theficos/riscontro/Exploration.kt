package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.*

internal class Turn(val question: String, val claims: List<Claim>, val background: List<Source>? = null)
internal class ArticleRequest(val style: String, val depth: String)

private fun String.excerpt(limit: Int) = substring(0, offsetByCodePoints(0, minOf(limit, codePointCount(0, length))))

internal fun quotePrompt(prompt: String, text: String): String {
    val room = 1000 - prompt.length - 3 // space and two quotation marks
    val quote = if (text.length <= room) text else text.take(room - 1).dropLastWhile { it.isHighSurrogate() } + "…"
    return "$prompt «$quote»"
}

internal fun readingOptions(article: ArticleRequest?, turns: List<Turn>, web: Boolean = false): JsonObject? {
    if (web) return buildJsonObject {
        readingOptions(article, turns)?.let { options -> options.forEach { (k,v) -> put(k,v) } }
        put("web",true)
    }
    return when {
    article != null -> buildJsonObject {
        putJsonObject("article") {
            put("style", article.style)
            put("depth", article.depth)
        }
    }
    turns.isEmpty() -> null
    else -> buildJsonObject {
        putJsonArray("history") {
            for (turn in turns.takeLast(3)) addJsonObject {
                put("question", turn.question.trim().excerpt(200))
                put("answer", turn.claims.joinToString(" ") { it.text }.excerpt(440))
            }
        }
    }
}

}

internal fun Story.readingTopic() = topic_key.ifBlank { topic }

internal fun Snapshot.learnStyle(story: Story, choice: ArticleRequest): Snapshot {
    if (profile.paused || story.readingTopic().isBlank()) return this
    val topic = story.readingTopic()
    val recent = (readingChoices[topic].orEmpty() + "${choice.style}/${choice.depth}").takeLast(5)
    return copy(readingChoices = (readingChoices - topic).entries.toList().takeLast(63)
        .associate { it.key to it.value } + (topic to recent))
}

internal fun Snapshot.learnedStyle(story: Story): ArticleRequest? {
    if (profile.paused) return null
    val choices = readingChoices[story.readingTopic()]?.asReversed() ?: return null
    fun favorite(values: List<String>) = values.maxByOrNull { v -> values.count { it == v } }
    val style = favorite(choices.map { it.substringBefore('/') }) ?: return null
    val depth = favorite(choices.map { it.substringAfter('/') }) ?: return null
    return if (style in styles && depth in depths) ArticleRequest(style, depth) else null
}

private val styles = mapOf("news" to R.string.deep_news, "plain" to R.string.deep_plain,
    "technical" to R.string.deep_technical, "narrative" to R.string.deep_narrative,
    "brief" to R.string.deep_brief, "analysis" to R.string.deep_analysis)
private val depths = mapOf("flash" to "30 s", "short" to "2 min", "medium" to "5 min", "long" to "10 min")

@OptIn(ExperimentalLayoutApi::class, androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
internal fun Exploration(
    story: Story, answer: Answer?, evidence: Map<String, Source>, enabled: Boolean, busy: Boolean,
    draft: String, edit: (String) -> Unit, clear: () -> Unit,
    learned: ArticleRequest? = null, forget: () -> Unit = {}, send: (String, ArticleRequest?, Boolean) -> Unit
) {
    var style by rememberSaveable(learned?.style) { mutableStateOf(learned?.style ?: "news") }
    var depth by rememberSaveable(learned?.depth) { mutableStateOf(learned?.depth ?: "short") }
    var web by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(false) }
    val start = remember { BringIntoViewRequester() }
    var waiting by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    var resetting by remember { mutableStateOf(false) }
    LaunchedEffect(answer) {
        if (waiting && answer != null) {
            waiting = false
            edit("")
            expanded = false
            start.bringIntoView()
        }
    }
    Column(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton({ expanded = !expanded }, Modifier.fillMaxWidth().then(expandedState(expanded))) {
            Text(tr(R.string.deep_explore), Modifier.weight(1f))
            DisclosureMark(expanded)
        }
        SettingSwitch(tr(R.string.deep_search), web, !busy) { web = it }
        if (web) Text(tr(R.string.deep_disclosure) + " Wikipedia · GOV.UK · Europe PMC", style = MaterialTheme.typography.bodySmall)
        if (expanded) {
            if (learned != null) {
                Text(tr(R.string.deep_learned), style = MaterialTheme.typography.bodySmall)
                TextButton(forget, enabled = !busy) { Text(tr(R.string.deep_forgetstyle)) }
            }
            Text(tr(R.string.deep_style), style = MaterialTheme.typography.labelLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                styles.forEach { (id, label) ->
                    FilterChip(style == id, { style = id }, { Text(tr(label)) }, enabled = !busy)
                }
            }
            Text(tr(R.string.deep_duration), style = MaterialTheme.typography.labelLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                depths.forEach { (id, label) ->
                    FilterChip(depth == id, { depth = id }, { Text(label) }, enabled = !busy)
                }
            }
            val label = tr(R.string.deep_read)
            val title = label + " · " + tr(styles.getValue(style)) + " · " + depths.getValue(depth)
            Text(tr(R.string.deep_length), style = MaterialTheme.typography.bodySmall)
            Button({ waiting = true; send(title, ArticleRequest(style, depth), web) },
                Modifier.fillMaxWidth(), enabled = enabled && draft.isBlank()) { Text(label) }
        }
        val turns = remember(answer) { answer?.turns().orEmpty() }
        var selected by remember(answer) { mutableIntStateOf(turns.lastIndex) }
        if (answer != null) {
            val turn = turns[selected]
            Text(turn.question, Modifier.bringIntoViewRequester(start).semantics { heading() },
                style = MaterialTheme.typography.titleLarge)
            if (turns.size > 1) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                turns.indices.forEach { index ->
                    FilterChip(index == selected, { selected = index }, { Text(tr(R.string.answer) + " " + (index + 1)) })
                }
            }
            if (turn.claims.isEmpty()) Text(tr(R.string.insufficient))
            val references = remember(turn, evidence) { evidence + turn.background.orEmpty().associateBy { it.id } }
            turn.claims.forEach { ClaimPassage(it, references) }
            turn.background?.let { reports ->
                if (reports.isEmpty()) Text(tr(R.string.deep_noweb), style = MaterialTheme.typography.bodySmall)
                else {
                    Text(tr(R.string.deep_background), style = MaterialTheme.typography.titleMedium)
                    reports.forEach { Report(it, compact = true) }
                }
            }
            TextButton({ resetting = true }, enabled = !busy) { Text(tr(R.string.deep_reset)) }
            if (resetting) ConfirmAction(R.string.reset_chat, R.string.deep_reset, { resetting = false }) {
                resetting = false
                edit("")
                clear()
            }
            Text(tr(R.string.deep_memory), style = MaterialTheme.typography.bodySmall)
        }
        Text(tr(R.string.ask), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
        val outlet = story.sources.firstOrNull { it.aiEligible }?.outlet
        val prompts = listOfNotNull(
            if (answer != null) tr(R.string.deep_gaps) else outlet?.let { tr(R.string.deep_outlet, it) },
            tr(if (story.timeline.isNotEmpty()) R.string.deep_changes else R.string.deep_impact)
        )
        if (draft.isBlank()) turns.getOrNull(selected)?.claims?.lastOrNull()?.let { claim ->
            val explain = tr(R.string.deep_explain)
            val short = claim.text.excerpt(68)
            OutlinedButton({ edit(quotePrompt(explain, claim.text)) }, enabled = !busy) {
                Text("$explain «$short" + (if (short == claim.text) "»" else "…»"))
            }
        }
        if (draft.isBlank()) prompts.forEach { prompt ->
            OutlinedButton({ edit(prompt) }, enabled = !busy) { Text(prompt) }
        }
        OutlinedTextField(draft, { edit(it) }, Modifier.fillMaxWidth(), maxLines = 5, enabled = !busy,
            isError = draft.length > 1000, supportingText = { QuestionCounter(draft) },
            label = { Text(tr(R.string.ask)) })
        Button({ focus.clearFocus(); waiting = true; send(draft.trim(), null, web) }, enabled = enabled && validQuestion(draft)) {
            Text(tr(R.string.send))
        }
    }
}
