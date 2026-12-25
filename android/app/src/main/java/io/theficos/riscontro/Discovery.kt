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

@Composable
internal fun Discovery(reader: Reader, screen: Screen, post: Source? = null, storyId: String? = null, restricted: Boolean = false, secondary: Boolean = false) {
    val snapshot = screen.snapshot
    val session = snapshot.session ?: return
    val edition = snapshot.edition ?: return
    val language = snapshot.editionLanguage
    var show by remember(session.id, language, post?.id) { mutableStateOf(false) }
    val title = tr(if (storyId != null) R.string.deep_explore else R.string.discover_open)
    if (storyId == null) {
        OutlinedButton({ show = true }) { Text(title) }
    } else {
        if (!secondary) Text(tr(if (restricted) R.string.one_private else R.string.one_free),
            style = MaterialTheme.typography.bodySmall)
        SearchProviders()
        if (secondary) TextButton({ show = true }) { Text(tr(R.string.one_manual)) }
        else Button({ show = true }, Modifier.fillMaxWidth()) { Text(title + " · " + tr(R.string.one_online)) }
    }
    if (!show) return
    Dialog({ show = false }) {
        Surface(shape = MaterialTheme.shapes.large) {
            val scope = rememberCoroutineScope()
            var terms by remember { mutableStateOf(post?.keywords.orEmpty()) }
            val locales = linkedMapOf("it" to "Italiano", "en" to "English", "fr" to "Français", "es" to "Español", "de" to "Deutsch")
            val initial = post?.lang?.takeIf { it in locales } ?: language
            var locale by remember { mutableStateOf(initial) }
            val words = Regex("[\\p{L}\\p{N}]+").findAll(terms).map { it.value }.toList()
            var loading by remember { mutableStateOf(false) }
            var message by remember { mutableIntStateOf(0) }
            var result by remember { mutableStateOf<Story?>(null) }
            val focus = LocalFocusManager.current
            val count = terms.codePointCount(0, terms.length)
            suspend fun search(id: String?) {
                loading = true
                result = null
                message = 0
                try {
                    val request = Api(session.origin,session)
                    val query = terms.trim()
                    val lang = locale
                    result = withContext(Dispatchers.IO) { request.research(language, query, lang, id) }
                    if (result == null) message = R.string.discover_empty
                } catch (e: CancellationException) {
                    throw e
                } catch (_: Exception) {
                    message = R.string.discover_failed
                } finally {
                    loading = false
                }
            }
            LaunchedEffect(storyId) { if (storyId != null) search(storyId) }
            Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                TextButton({ show = false }) { Text(tr(R.string.close)) }
                Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                if (storyId != null) Text(tr(if (restricted) R.string.one_private else R.string.one_free))
                var refine by remember { mutableStateOf(false) }
                if (result != null) TextButton({ refine = !refine }) { Text(tr(R.string.one_manual)) }
                if (!loading && (result == null || refine)) {
                Text(tr(R.string.discover_notice), style = MaterialTheme.typography.bodySmall)
                OutlinedTextField(terms, { terms = it; result = null; message = 0 },
                    Modifier.fillMaxWidth(), singleLine = true, enabled = !loading && !screen.busy,
                    isError = count > 100, supportingText = { Text("$count/100") },
                    label = { Text(tr(R.string.discover_terms)) })
                StudioMenu(tr(R.string.studio_lang), locales, locale, !loading && !screen.busy) {
                    locale = it; result = null; message = 0
                }
                if (words.size > 6) Text(tr(R.string.studio_limit))
                if (words.size > 1) TextButton({ terms = words.dropLast(1).joinToString(" "); result = null; message = 0 },
                    enabled = !loading && !screen.busy) { Text(tr(R.string.studio_broaden)) }
                if (post != null && terms != post.keywords) TextButton({
                    terms = post.keywords; locale = initial; result = null; message = 0
                }, enabled = !loading && !screen.busy) { Text(tr(R.string.studio_resetterms)) }
                Button({
                    focus.clearFocus()
                    scope.launch { refine = false; search(null) }
                }, enabled = !loading && !screen.busy && count <= 100 && words.size <= 6 && terms.any { it.isLetterOrDigit() }) {
                    Text(tr(R.string.discover_find))
                }
                }
                if (loading || screen.busy) LinearProgressIndicator(Modifier.fillMaxWidth())
                if (message != 0) Text(tr(message), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                result?.let { story ->
                    Text(story.title, Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.titleMedium)
                    Text(tr(R.string.evidence_count, story.sources.distinctBy { it.id }.size))
                    if (edition.route != null && (edition.budget.spent < edition.budget.limit || screen.answer?.matches(story,language) == true)) {
                        var token by remember { mutableStateOf("") }
                        var draft by remember { mutableStateOf("") }
                        LifecycleResumeEffect(Unit) { onPauseOrDispose { token = "" } }
                        screen.problem?.let {
                            Text(tr(it), Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                                color = MaterialTheme.colorScheme.error)
                        }
                        if (!snapshot.canDispatch(snapshot)) Text(tr(R.string.refresh_language))
                        AiNotice(snapshot, !edition.managed)
                        if (!edition.managed) Secret(token, { token = it }, R.string.token)
                        Exploration(story, screen.answer?.takeIf { it.matches(story, language) },
                            story.sources.associateBy { it.id }, edition.budget.spent < edition.budget.limit && snapshot.canDispatch(snapshot) &&
                                !screen.busy && (edition.managed || token.isNotBlank()),
                            screen.busy, draft, { draft = it }, reader::clearConversation,
                            canQuote = edition.budget.spent < edition.budget.limit && snapshot.canDispatch(snapshot)) { text, article, web ->
                            reader.ask(story, text, token, article, web)
                            token = ""
                        }
                    }
                    story.sources.forEachIndexed { index, source ->
                        Report(source, compact = true, number = index+1)
                    }
                }
            }
        }
    }
}
