package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.*

@Composable
internal fun SearchProviders() {
    Text(tr(R.string.one_terms) + " Google News · Wikipedia · GOV.UK · Europe PMC",
        style = MaterialTheme.typography.bodySmall)
}

// A lazy list can dispose the reading controls while the reader scrolls.
// The detail owns this state, scoped to one session, story version and language.
internal fun Snapshot.canReadPublic(original: Story, requested: Snapshot): Boolean {
    val current = edition ?: return false
    return canDispatch(requested) && current.live && current.managed && current.route != null &&
        current.budget.spent < current.budget.limit && !original.hasAiSource &&
        current.events.any { it.id == original.id && it.version == original.version && !it.hasAiSource }
}

internal class StoryResearch {
    var loading by mutableStateOf(false)
    var result by mutableStateOf<Story?>(null)
    var message by mutableIntStateOf(0)
    var manual by mutableStateOf(false)
    var requested by mutableStateOf(false)

    suspend fun load(automatic: Boolean, read: (suspend (Story) -> Unit)? = null, fetch: suspend () -> Story?) {
        if (loading) return
        loading = true
        result = null
        if (automatic) manual = false
        requested = true
        message = 0
        try {
            val found = fetch()
            if (found != null) {
                manual = false
                if (automatic && read != null && found.researchChecked && !found.insufficient &&
                    found.id.startsWith("research-") && found.hasAiSource && found.sources.all { it.aiEligible }) {
                    currentCoroutineContext().ensureActive()
                    read(found)
                }
                result = found
            } else message = if (automatic) R.string.coverage_empty else R.string.discover_empty
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            message = when {
                e is Failure && e.invalidatesSession() -> R.string.expired
                // The server also answers 503 when a search provider is down.
                else -> e.messageId().takeUnless { it == R.string.invalid || it == R.string.server_unavailable } ?: R.string.discover_failed
            }
        } finally {
            loading = false
        }
    }
}

@Composable
internal fun SourceReading(items: List<ReadingItem>, sources: Map<String, Source>) {
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        items.forEach { item ->
            val source = sources[item.id]?.takeIf { it.aiEligible } ?: return@forEach
            Column {
                if (item.translation_withheld) Text(tr(R.string.withheld_translation))
                Text(item.text, style = MaterialTheme.typography.bodyLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.Center) {
                    if (source.url.isBlank()) Text(source.outlet, style = MaterialTheme.typography.labelLarge)
                    else OriginalLink(source, byline = true)
                    val credit = listOfNotNull(displayDay(source.date),
                        if (item.headline) tr(R.string.headline_only) else null,
                        if (item.translated) tr(R.string.translated_item) else source.lang.uppercase()
                    ).filter { it.isNotBlank() }.joinToString(" · ")
                    Text(credit, Modifier.padding(vertical = 14.dp), style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
internal fun Discovery(reader: Reader, screen: Screen, post: Source? = null, story: Story? = null,
    state: StoryResearch = remember(post?.id) { StoryResearch() }, secondary: Boolean = false,
    scope: CoroutineScope = rememberCoroutineScope(), extras: SourceExtras? = null,
    manualOnly: Boolean = false, dismiss: () -> Unit = {}) {
    val snapshot = screen.snapshot
    val session = snapshot.session ?: return
    val edition = snapshot.edition ?: return
    val language = snapshot.editionLanguage
    var show by remember(session.id, language, post?.id) { mutableStateOf(false) }
    val title = tr(if (story != null) R.string.deep_explore else R.string.discover_open)
    val termsDraft = "terms:" + (post?.id ?: story?.id)
    val terms = reader.drafts[termsDraft] ?: post?.keywords.orEmpty()
    fun editTerms(value: String) { reader.drafts[termsDraft] = value; state.message = 0 }
    val locales = linkedMapOf("it" to "Italiano", "en" to "English", "fr" to "Français", "es" to "Español", "de" to "Deutsch")
    val initial = post?.lang?.takeIf { it in locales } ?: language
    var locale by remember { mutableStateOf(initial) }
    val loading = state.loading
    val oneTap = !secondary && story != null && snapshot.canReadPublic(story, snapshot)
    val prompt = tr(R.string.one_details) + " · 2 min"
    fun search(id: String?, read: Boolean = false) {
        val query = if (id == null) terms.trim() else ""
        val lang = locale
        scope.launch {
            val continueReading: (suspend (Story) -> Unit)? = if (read && oneTap) {
                { found ->
                    val now = reader.state.value
                    if (!now.busy && now.snapshot.canReadPublic(story, snapshot) &&
                        now.answer?.matches(found, language) != true) {
                        reader.ask(found, prompt, "", ArticleRequest("news", "short"), web = true).join()
                    }
                }
            } else null
            state.load(id != null, continueReading) {
                try {
                    reader.research(session, language, query, lang, id)
                } catch (e: Failure) {
                    reader.rejected(session, e)
                    throw e
                }
            }
        }
    }

    val content: @Composable () -> Unit = {
        val focus = LocalFocusManager.current
        val count = terms.codePointCount(0, terms.length)
        val words = Regex("[\\p{L}\\p{N}]+").findAll(terms).map { it.value }.toList()
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (!manualOnly) {
                if (story == null) {
                    TextButton({ show = false }) { Text(tr(R.string.close)) }
                    Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                } else if (state.result == null || !state.requested) {
                    var info by remember { mutableStateOf(false) }
                    Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                        val enabled = !loading && !screen.busy
                        val match = state.result
                        if (match == null && !secondary) {
                            Button({ search(story.id, oneTap) }, Modifier.weight(1f).heightIn(min = 50.dp),
                                shape = MaterialTheme.shapes.medium, enabled = enabled) {
                                Text(title + " · " + tr(if (oneTap) R.string.one_cost else R.string.one_online),
                                    style = MaterialTheme.typography.titleMedium)
                            }
                        } else {
                            TextButton({ if (match == null) search(story.id) else state.requested = !state.requested },
                                Modifier.weight(1f).expandedState(state.requested), enabled = enabled) {
                                Text(if (match == null) tr(R.string.one_manual) else
                                    tr(R.string.one_results) + " · " + match.sources.size)
                                if (match != null) DisclosureMark(state.requested)
                            }
                        }
                        val help = tr(R.string.coverage_info)
                        IconButton({ info = !info }, Modifier.expandedState(info).semantics { contentDescription = help }) {
                            Text("ⓘ", style = MaterialTheme.typography.titleLarge)
                        }
                    }
                    if (info) {
                        Text(tr(if (!story.hasAiSource) R.string.one_private else R.string.one_free),
                            style = MaterialTheme.typography.bodySmall)
                        SearchProviders()
                        if (oneTap && state.result == null) {
                            TextButton({ search(story.id) }, enabled = !loading && !screen.busy) {
                                Text(tr(R.string.public_only))
                            }
                        }
                    }
                }
                if (loading) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                    if (screen.busy) Text(tr(R.string.studio_loading), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                }
                if (state.message != 0) Text(tr(state.message), Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    style = MaterialTheme.typography.bodyMedium)
                if (state.message == R.string.coverage_empty && story != null) {
                    story.sources.drop(1).firstOrNull { !it.social && (language != "it" || it.lang == "it") && it.text.isNotBlank() && it.text != story.summary }?.let {
                        Text(it.outlet + " · " + it.lang.uppercase(), style = MaterialTheme.typography.labelLarge)
                        Text(passage(it.text, it.lang), style = MaterialTheme.typography.bodyLarge)
                        OriginalLink(it, compact = true)
                    }
                }
                val originals = if (extras != null) story?.sources.orEmpty() else emptyList()
                if (state.requested) state.result?.let { story ->
                    key(story.id, story.version) {
                        val answer = screen.visibleAnswer?.takeIf { !story.insufficient && it.matches(story, language) }
                        if (answer == null) {
                            coverageLabel(story.coverage)?.let { Text(tr(it), style = MaterialTheme.typography.labelLarge) }
                            if (story.insufficient) Text(tr(R.string.read_free), style = MaterialTheme.typography.bodyMedium)
                        }
                        if (answer == null && story.source_reading.isNotEmpty()) {
                            Text(tr(R.string.one_found), style = MaterialTheme.typography.labelMedium)
                            SourceReading(story.source_reading, story.sources.associateBy { it.id })
                        } else if (answer == null && (language != "it" || story.readingLanguage(language, true) == language)) {
                            Text(tr(R.string.one_found), style = MaterialTheme.typography.labelMedium)
                            Text(story.title, Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite },
                                style = MaterialTheme.typography.titleMedium)
                            if (story.summary_kind != "metadata" && story.summary.isNotBlank())
                                Text(story.summary, style = MaterialTheme.typography.bodyLarge)
                            story.sources.firstOrNull()?.let { OriginalLink(it, byline = true) }
                        }
                        if (!story.insufficient && edition.route != null &&
                            (edition.budget.spent < edition.budget.limit || answer != null)) {
                            var token by remember { mutableStateOf("") }
                            val draft = "ask:" + story.id
                            LifecycleResumeEffect(Unit) { onPauseOrDispose { token = "" } }
                            screen.problem?.let {
                                Text(tr(it), Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                                    color = MaterialTheme.colorScheme.error)
                            }
                            if (!snapshot.canDispatch(snapshot)) Text(tr(R.string.refresh_language))
                            val canAsk = edition.budget.spent < edition.budget.limit && snapshot.canDispatch(snapshot)
                            if (!edition.managed && canAsk && answer?.insufficient != true) {
                                AiNotice(snapshot, true)
                                Secret(token, { token = it }, R.string.token)
                            }
                            Exploration(story, answer,
                                story.sources.associateBy { it.id }, canAsk && !screen.busy && (edition.managed || token.isNotBlank()),
                                screen.busy, reader.drafts[draft].orEmpty(), { reader.drafts[draft] = it }, reader::clearConversation,
                                managed = edition.live && edition.managed, preview = answer != null && answer === screen.preview,
                                openUpdate = if (screen.preview != null && screen.previewId == null) reader::openUpdate else null,
                                extras = extras, originals = originals, canAsk = canAsk, drafts = reader.drafts) { text, article, web ->
                                reader.ask(story, text, token, article, web)
                                token = ""
                            }
                        } else ReadingSources(story.sources + originals, extras = extras)
                        if (!story.insufficient && edition.route != null) AllowanceNote(edition.budget)
                        if (extras != null) TextButton({ state.requested = false }, enabled = !screen.busy) {
                            Text(tr(R.string.read_return))
                        }
                    }
                }
            }
            if (manualOnly || extras == null && (story == null || state.requested && !loading)) {
                if (manualOnly || story != null || state.result != null)
                    TextButton({ state.manual = !state.manual }, Modifier.expandedState(state.manual)) {
                        Text(tr(R.string.coverage_manual))
                        DisclosureMark(state.manual)
                    }
                if (state.manual || story == null && state.result == null) {
                    Text(tr(R.string.discover_notice), style = MaterialTheme.typography.bodySmall)
                    OutlinedTextField(terms, ::editTerms,
                        Modifier.fillMaxWidth(), singleLine = true, enabled = !loading && !screen.busy,
                        isError = count > 100, supportingText = { Text("$count/100") },
                        label = { Text(tr(R.string.discover_terms)) })
                    StudioMenu(tr(R.string.studio_lang), locales, locale, !loading && !screen.busy) {
                        locale = it; state.message = 0
                    }
                    if (words.size > 6) Text(tr(R.string.studio_limit))
                    if (words.size > 1) TextButton({ editTerms(words.dropLast(1).joinToString(" ")) },
                        enabled = !loading && !screen.busy) { Text(tr(R.string.studio_broaden)) }
                    if (post != null && terms != post.keywords) TextButton({
                        editTerms(post.keywords); locale = initial
                    }, enabled = !loading && !screen.busy) { Text(tr(R.string.studio_resetterms)) }
                    Button({
                        focus.clearFocus()
                        search(null)
                        dismiss()
                    }, enabled = !loading && !screen.busy && count <= 100 && words.size <= 6 && terms.any { it.isLetterOrDigit() }) {
                        Text(tr(R.string.discover_find))
                    }
                }
            }
        }
    }
    if (story != null) content() else {
        OutlinedButton({ show = true }) { Text(title) }
        if (show) Dialog({ show = false }) {
            Surface(shape = MaterialTheme.shapes.large) {
                Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) { content() }
            }
        }
    }
}
