package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.*

internal class Turn(val question: String, val claims: List<Claim>, val background: List<Source>? = null, val fallback: Boolean = false,
    val reading: List<ReadingItem> = emptyList(), val article: Boolean = false,
    val sections: List<ReadingSection> = emptyList(), val coverage: String = "", val insufficient: Boolean = false)
internal fun coverageLabel(name: String): Int? = when (name) {
    "single" -> R.string.read_single
    "multiple" -> R.string.read_multiple
    "headlines" -> R.string.read_headlines
    "limited" -> R.string.read_limited
    else -> null
}

internal fun <T : Any> setSaver() = listSaver<Set<T>, T>({ it.toList() }, { it.toSet() })

internal class ArticleRequest(val style: String, val depth: String, val angle: String = "general", val sources: List<String>? = null, val quick: Boolean = false)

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
        if (article?.quick == true && article.depth == "flash" && article.sources == null) put("quick", true)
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
    turns.none { !it.fallback && !it.insufficient } -> null
    else -> buildJsonObject {
        putJsonArray("history") {
            for (turn in turns.filterNot { it.fallback || it.insufficient }.takeLast(3)) addJsonObject {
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
// Keep the request and previous question history compatible with existing servers.
private val depths = mapOf("flash" to "30 s", "short" to "2 min", "medium" to "5 min", "long" to "10 min")

@Composable
internal fun Exploration(
    story: Story, answer: Answer?, evidence: Map<String, Source>, enabled: Boolean, busy: Boolean,
    draft: String, edit: (String) -> Unit, clear: () -> Unit,
    learned: ArticleRequest? = null, forget: () -> Unit = {},
    suggestion: String? = null, consumed: () -> Unit = {}, canAsk: Boolean = true,
    extras: SourceExtras? = null, originals: List<Source> = emptyList(), readingArea: ReadingArea? = null,
    managed: Boolean = false, sourcesInHeader: Boolean = false, preview: Boolean = false, openUpdate: (() -> Unit)? = null,
    drafts: MutableMap<String, String> = remember { mutableStateMapOf() },
    send: (String, ArticleRequest?, Boolean) -> Unit
) {
    var depth by rememberSaveable(story.id) {
        mutableStateOf(learned?.depth?.takeIf { it == "flash" || it == "medium" } ?: "short")
    }
    // The list disposes this item once it leaves the screen. Name the evidence in
    // the keys, so that choices made for other evidence are not restored.
    // Text the reader typed stays in the drafts, never in saved instance state.
    val evidenceKey = story.id + ":" + story.version
    var skipped by rememberSaveable(evidenceKey, key = "skipped:$evidenceKey", stateSaver = setSaver<String>()) { mutableStateOf(emptySet()) }
    val found = story.id.startsWith("research-")
    var web by rememberSaveable(story.id) { mutableStateOf(true) }
    var quick by rememberSaveable(evidenceKey, key = "quick:$evidenceKey") { mutableStateOf(false) }
    val fastAvailable = managed && web && !found && depth == "flash" && skipped.isEmpty()
    var expanded by rememberSaveable { mutableStateOf(false) }
    var composing by remember { mutableStateOf(draft.isNotBlank()) }
    var parked by remember { mutableStateOf("") }
    val questionFocus = remember { androidx.compose.ui.focus.FocusRequester() }
    var focusDraft by remember { mutableStateOf(false) }
    fun suggest(value: String) {
        if (draft.isNotBlank()) parked = draft
        edit(value)
        composing = true
        focusDraft = true
    }
    LaunchedEffect(suggestion) {
        if (suggestion != null) {
            if (canAsk && story.canQuote) suggest(suggestion)
            consumed()
        }
    }
    val questionPosition = remember { BringIntoViewRequester() }
    LaunchedEffect(focusDraft, busy, canAsk) {
        if (focusDraft && !busy && canAsk && answer?.insufficient != true) {
            questionFocus.requestFocus()
            questionPosition.bringIntoView()
            focusDraft = false
        }
    }
    val start = remember { BringIntoViewRequester() }
    var waiting by remember { mutableStateOf(false) }
    var ready by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    fun begin() { focus.clearFocus(); waiting = true; ready = false }
    var resetting by remember { mutableStateOf(false) }
    LaunchedEffect(answer) {
        if (waiting && answer != null) {
            waiting = false
            ready = !answer.insufficient && (answer.claims.isNotEmpty() || answer.reading.isNotEmpty())
            if (answer.question == draft.trim()) edit("")
            expanded = false
            composing = draft.isNotBlank() && answer.question != draft.trim()
            start.bringIntoView()
        }
    }
    // A failure returns no answer. Do not report the next save as a reading.
    LaunchedEffect(busy) { if (!busy) waiting = false }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        val options = story.sources.filter { it.aiEligible }
        val eligible = options.filterNot { it.id in skipped }
        if ((answer == null || answer.insufficient) && eligible.isNotEmpty() &&
            eligible.all { it.text.isBlank() || it.text.trim() == it.title.trim() }) {
            Text(tr(R.string.headline_preview), style = MaterialTheme.typography.bodyMedium)
        }
        val label = tr(if (story.id.startsWith("research-")) R.string.one_details else R.string.deep_explore)
        if (answer == null) {
            if (sourcesInHeader && !found && !composing) SettingSwitch(tr(R.string.one_online), web, !busy) { web = it }
            Button({
                begin()
                val choice = ArticleRequest(if (depth == "flash") "brief" else "news", depth,
                    sources = eligible.map { it.id }.takeIf { skipped.isNotEmpty() }, quick = quick && fastAvailable)
                send(label + " · " + depths.getValue(depth), choice, web)
            }, Modifier.fillMaxWidth().heightIn(min = 50.dp), enabled = enabled && eligible.isNotEmpty(),
                shape = MaterialTheme.shapes.medium) {
                Text(label + " · " + tr(R.string.one_cost), style = MaterialTheme.typography.titleMedium)
            }
        }
        val preparing = busy && waiting
        if (preparing) LinearProgressIndicator(Modifier.fillMaxWidth())
        // One node for both messages, so that screen readers announce the change.
        if (preparing || ready && answer != null) Text(tr(if (preparing) R.string.studio_loading else R.string.reading_ready),
            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (answer == null) {
            FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                TextButton({ expanded = !expanded }, Modifier.expandedState(expanded)) {
                    Text(tr(R.string.one_options))
                    DisclosureMark(expanded)
                }
                val selection = if (canAsk && story.canQuote && !busy)
                    PassageActions(LocalReaderResources.current.configuration.locales[0].language, ::suggest) else null
                if (!sourcesInHeader) ReadingSources(story.sources + originals, selection, extras)
                else TextButton({
                    composing = !composing
                    focusDraft = composing
                    if (!composing) focus.clearFocus()
                }, Modifier.expandedState(composing), enabled = !busy && canAsk) {
                    Text(tr(R.string.one_ask))
                    DisclosureMark(composing)
                }
            }
            if (eligible.isEmpty()) Text(tr(R.string.studio_one))
            if (expanded) {
                if (!found && !sourcesInHeader) SettingSwitch(tr(R.string.one_online), web, !busy) { web = it }
                if (fastAvailable) SettingSwitch(tr(R.string.quick_reading), quick, !busy) { quick = it }
                Text(tr(R.string.one_why), style = MaterialTheme.typography.bodyMedium)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((id, name) in listOf("flash" to R.string.depth_brief, "short" to R.string.depth_standard,
                        "medium" to R.string.depth_extended)) {
                        FilterChip(depth == id, { depth = id }, { Text(tr(name)) }, enabled = !busy)
                    }
                }
                if (learned != null) TextButton({ depth = "short"; forget() }, enabled = !busy) { Text(tr(R.string.deep_forgetstyle)) }
                if (web && !found) SearchProviders()
                if (options.size > 1) options.forEach { report ->
                    SettingSwitch(report.outlet + " · " + report.title, report.id !in skipped, !busy) {
                        skipped = if (it) skipped - report.id else skipped + report.id
                    }
                }
                if (skipped.isNotEmpty()) Text(tr(R.string.studio_scope), style = MaterialTheme.typography.bodySmall)
            }
        }
        val turns = remember(answer) { answer?.turns().orEmpty() }
        val answerKey = answer?.readingId.orEmpty()
        var selected by rememberSaveable(answerKey, key = "selected:$answerKey") { mutableIntStateOf(turns.lastIndex) }
        if (answer != null) {
            if (preview) {
                if (openUpdate == null) Text(tr(R.string.reading_checking))
                else Button(openUpdate, enabled = !busy) { Text(tr(R.string.reading_update)) }
            }
            val turn = turns.getOrElse(selected) { turns.last() }
            val reading = turn.reading.ifEmpty { if ((turn.fallback || turn.insufficient) && found) story.source_reading else emptyList() }
            val references = remember(turn, evidence) { evidence + turn.background.orEmpty().associateBy { it.id } }
            val article = turn.article && !turn.insufficient && !turn.fallback && reading.isEmpty()
            val title = when {
                turn.insufficient || turn.fallback || reading.isNotEmpty() -> tr(R.string.from_sources)
                article -> tr(R.string.generated_article)
                else -> turn.question
            }
            val coverage = coverageLabel(turn.coverage.takeIf { it == "single" || turn.claims.firstOrNull()?.verification == null }.orEmpty())?.let { " · " + tr(it) }.orEmpty()
            Text(title + coverage, Modifier.bringIntoViewRequester(start).semantics { heading() },
                style = if (article) MaterialTheme.typography.labelLarge else MaterialTheme.typography.titleLarge,
                color = if (article) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface)
            if (turns.size > 1) FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                turns.indices.forEach { index ->
                    FilterChip(index == selected, { selected = index }, { Text(tr(R.string.answer) + " " + (index + 1)) })
                }
            }
            if (turn.insufficient) Text(tr(R.string.read_free), Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                style = MaterialTheme.typography.bodyMedium)
            if (reading.isNotEmpty()) SourceReading(reading, references)
            if (!turn.insufficient && turn.fallback)
                Text(tr(R.string.reading_unverified), style = MaterialTheme.typography.bodySmall)
            else if (!turn.insufficient && turn.claims.isEmpty() && reading.isEmpty()) Text(tr(R.string.insufficient))
            if (turn.background?.isEmpty() == true && reading.isEmpty() && !turn.insufficient)
                Text(tr(R.string.deep_noweb), style = MaterialTheme.typography.bodySmall)
            val actions = if (!preview && canAsk && story.canQuote && !busy && !turn.insufficient)
                PassageActions(answer.language, ::suggest) else null
            val reports = remember(turn, story, originals, references) {
                val ids = (turn.claims + turn.sections.flatMap { it.claims }).citationOrder(references)
                ids.mapNotNull { references[it] } + story.sources + turn.background.orEmpty() + originals
            }
            key(answerKey, selected) {
                val find = "find:$answerKey:$selected"
                StudioReading(turn.claims, references, actions, turn.sections, reports, extras,
                    query = drafts[find].orEmpty(), search = { drafts[find] = it },
                    readingArea = readingArea?.takeIf { !preview && article && selected == turns.lastIndex },
                    followUp = {
                    if (!preview && canAsk && !turn.insufficient && !composing && draft.isBlank()) {
                        TextButton({ composing = true; focusDraft = true }, enabled = !busy) {
                            Text(tr(R.string.ask))
                        }
                    }
                }) {
                    if (!preview) TextButton({ resetting = true }, enabled = !busy) { Text(tr(R.string.deep_reset)) }
                }
            }
            if (resetting) ConfirmAction(R.string.reset_chat, R.string.deep_reset, { resetting = false }) {
                resetting = false
                parked = ""
                composing = false
                edit("")
                clear()
            }
            if (preview || turn.insufficient || !canAsk) return@Column
            if (composing && !turn.fallback) Text(tr(R.string.deep_memory), style = MaterialTheme.typography.bodySmall)
        }
        if (sourcesInHeader && !composing) return@Column
        if (answer != null && !composing && draft.isBlank()) return@Column
        OutlinedTextField(draft, { edit(it) }, Modifier.fillMaxWidth()
            .onFocusChanged { if (it.isFocused) composing = true }
            .focusRequester(questionFocus).bringIntoViewRequester(questionPosition),
            maxLines = 5, enabled = !busy, isError = draft.length > 1000,
            supportingText = if (draft.isBlank()) null else ({ QuestionCounter(draft) }),
            label = { Text(tr(if (answer == null) R.string.one_ask else R.string.ask)) })
        if (composing) {
            if (found || answer != null || sourcesInHeader || !expanded) SettingSwitch(tr(R.string.one_online), web, !busy) { web = it }
            val prompt = tr(if (answer == null) R.string.deep_impact else R.string.deep_gaps)
            if (draft.isBlank()) TextButton({ suggest(prompt) }, enabled = !busy) { Text(prompt) }
            if (parked.isNotBlank()) TextButton({
                val old = parked
                parked = draft
                edit(old)
                questionFocus.requestFocus()
            }, enabled = !busy) { Text(tr(R.string.studio_restore)) }
            Button({ begin(); send(draft.trim(), null, web) }, enabled = enabled && validQuestion(draft)) {
                Text(tr(R.string.send) + " · " + tr(R.string.one_cost))
            }
        }
    }
}
