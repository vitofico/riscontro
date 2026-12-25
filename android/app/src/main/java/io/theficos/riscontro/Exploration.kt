package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.*

internal class Turn(val question: String, val claims: List<Claim>, val background: List<Source>? = null)
internal class ArticleRequest(val style: String, val depth: String, val angle: String = "general", val sources: List<String>? = null)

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
            article.sources?.let { put("sources",JsonArray(it.map(::JsonPrimitive))) }
            if (article.angle != "general") put("angle", article.angle)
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
    var skipped by remember(story.id, story.version) { mutableStateOf(setOf<String>()) }
    var choose by remember { mutableStateOf(false) }
    var angle by rememberSaveable(story.id) { mutableStateOf("general") }
    var parked by remember(story.id) { mutableStateOf("") }
    var library by remember { mutableStateOf(false) }
    val questionFocus = remember { androidx.compose.ui.focus.FocusRequester() }
    fun suggest(value: String) {
        if (draft.isNotBlank() && parked.isBlank()) parked = draft
        edit(value)
        library = false
        questionFocus.requestFocus()
    }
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
        if (!expanded) Text(tr(styles.getValue(style)) + " · " + depths.getValue(depth) + " · " + tr(angles.getValue(angle)),
            style = MaterialTheme.typography.labelMedium)
        if (busy && waiting) {
            LinearProgressIndicator(Modifier.fillMaxWidth())
            Text(tr(R.string.studio_loading))
        }
        SettingSwitch(tr(R.string.deep_search), web, !busy) { web = it }
        if (web) Text(tr(R.string.deep_disclosure) + " Wikipedia · GOV.UK · Europe PMC", style = MaterialTheme.typography.bodySmall)
        if (expanded) {
            val options = story.sources.filter { it.aiEligible }
            val eligible = options.filterNot { it.id in skipped }
            val texts = eligible.count { it.text.isNotBlank() }
            ElevatedCard(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(tr(R.string.studio_ready) + " · " + eligible.size, style = MaterialTheme.typography.titleMedium)
                    Text(tr(R.string.studio_texts) + " · $texts   " + tr(R.string.studio_excluded) + " · " + (story.sources.size - eligible.size))
                    if (eligible.isEmpty()) Text(tr(R.string.studio_one))
                    else if (texts == 0) Text(tr(R.string.studio_headlines))
                    if (options.size > 1) {
                        TextButton({ choose = !choose }, Modifier.fillMaxWidth().then(expandedState(choose))) {
                            Text(tr(R.string.studio_select), Modifier.weight(1f))
                            DisclosureMark(choose)
                        }
                        if (choose) {
                            FlowRow {
                                TextButton({ skipped = emptySet() }, enabled = !busy) { Text(tr(R.string.studio_all)) }
                                if (options.any { it.text.isNotBlank() } && options.any { it.text.isBlank() })
                                    TextButton({ skipped = options.filter { it.text.isBlank() }.map { it.id }.toSet() },
                                        enabled = !busy) { Text(tr(R.string.studio_onlytext)) }
                                if (options.any { it.primary } && options.any { !it.primary })
                                    TextButton({ skipped = options.filter { it.primary }.map { it.id }.toSet() },
                                        enabled = !busy) { Text(tr(R.string.studio_onlynews)) }
                            }
                            options.forEach { report ->
                                SettingSwitch(report.outlet + " · " + report.title, report.id !in skipped, !busy) {
                                    skipped = if (it) skipped - report.id else skipped + report.id
                                }
                            }
                        }
                    }
                    if (skipped.isNotEmpty()) Text(tr(R.string.studio_scope), style = MaterialTheme.typography.bodySmall)
                }
            }
            Text(tr(R.string.studio_quick), style = MaterialTheme.typography.labelLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                AssistChip({ style = "brief"; depth = "flash"; angle = "general" }, { Text(tr(R.string.deep_brief) + " · 30 s") }, enabled = !busy)
                AssistChip({ style = "plain"; depth = "short"; angle = "glossary" }, { Text(tr(R.string.studio_starter)) }, enabled = !busy)
                AssistChip({ style = "analysis"; depth = "medium"; angle = "evidence" }, { Text(tr(R.string.studio_verify)) }, enabled = !busy)
                AssistChip({ style = "narrative"; depth = "short"; angle = "timeline" }, { Text(tr(R.string.studio_timeline)) }, enabled = !busy)
            }
            val labels = linkedMapOf<String,String>()
            for ((id,res) in angles) labels[id] = tr(res)
            StudioMenu(tr(R.string.studio_angle), labels, angle, !busy) { angle = it }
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
            Text(tr(explanations.getValue(style)), style = MaterialTheme.typography.bodySmall)
            Text(tr(R.string.deep_duration), style = MaterialTheme.typography.labelLarge)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                depths.forEach { (id, label) ->
                    FilterChip(depth == id, { depth = id }, { Text(label) }, enabled = !busy)
                }
            }
            val label = tr(R.string.deep_read)
            val title = label + " · " + tr(styles.getValue(style)) + " · " + depths.getValue(depth) + " · " + tr(angles.getValue(angle))
            val maximum = mapOf("flash" to 90,"short" to 350,"medium" to 850,"long" to 1600).getValue(depth)
            Text("≤ $maximum " + tr(R.string.studio_words))
            TextButton({ style = "news"; angle = "general"; depth = "short"; web = false; skipped = emptySet() }, enabled = !busy) { Text(tr(R.string.studio_defaults)) }
            if (draft.isNotBlank()) TextButton({ parked = draft; edit("") }, enabled = !busy) { Text(tr(R.string.studio_draft)) }
            Text(tr(R.string.deep_length), style = MaterialTheme.typography.bodySmall)
            Button({ waiting = true; send(title, ArticleRequest(style, depth, angle, eligible.map { it.id }.takeIf { skipped.isNotEmpty() }), web) },
                Modifier.fillMaxWidth(), enabled = enabled && draft.isBlank() && eligible.isNotEmpty()) { Text(label) }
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
            key(turn) { StudioReading(turn.claims, references, busy, ::suggest) }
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
        OutlinedButton({ library = !library }, Modifier.fillMaxWidth().then(expandedState(library))) {
            Text(tr(R.string.studio_prompts), Modifier.weight(1f))
            DisclosureMark(library)
        }
        if (library) for (id in promptsLibrary) {
            val text = tr(id)
            TextButton({ suggest(text) }, enabled = !busy) { Text(text) }
        }
        if (parked.isNotBlank()) TextButton({
            val old = parked
            parked = draft
            edit(old)
            questionFocus.requestFocus()
        }, enabled = !busy) { Text(tr(R.string.studio_restore)) }
        OutlinedTextField(draft, { edit(it) }, Modifier.fillMaxWidth().focusRequester(questionFocus), maxLines = 5, enabled = !busy,
            isError = draft.length > 1000, supportingText = { QuestionCounter(draft) },
            label = { Text(tr(R.string.ask)) })
        Button({ focus.clearFocus(); waiting = true; send(draft.trim(), null, web) }, enabled = enabled && validQuestion(draft)) {
            Text(tr(R.string.send))
        }
    }
}
