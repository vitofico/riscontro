package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.*

@Composable
internal fun Discovery(reader: Reader, screen: Screen, post: Source? = null) {
    val snapshot = screen.snapshot
    val session = snapshot.session ?: return
    val edition = snapshot.edition ?: return
    val language = snapshot.editionLanguage
    var show by remember(session.id, language, post?.id) { mutableStateOf(false) }
    OutlinedButton({ show = true }) { Text(tr(R.string.discover_open)) }
    if (!show) return
    Dialog({ show = false }) {
        Surface(shape = MaterialTheme.shapes.large) {
            val scope = rememberCoroutineScope()
            var terms by remember { mutableStateOf(post?.keywords.orEmpty()) }
            var loading by remember { mutableStateOf(false) }
            var message by remember { mutableIntStateOf(0) }
            var result by remember { mutableStateOf<Story?>(null) }
            Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                TextButton({ show = false }) { Text(tr(R.string.close)) }
                Text(tr(R.string.discover_open), style = MaterialTheme.typography.titleLarge)
                Text(tr(R.string.discover_notice), style = MaterialTheme.typography.bodySmall)
                OutlinedTextField(terms, { terms = it.take(100); result = null; message = 0 },
                    Modifier.fillMaxWidth(), singleLine = true, enabled = !loading && !screen.busy,
                    label = { Text(tr(R.string.discover_terms)) })
                Button({
                    loading = true
                    result = null
                    message = 0
                    scope.launch {
                        try {
                            val query = terms.trim()
                            result = withContext(Dispatchers.IO) {
                                Api(session.origin, session).research(language, query,
                                    if (query == post?.keywords) post.lang else language)
                            }
                            if (result == null) message = R.string.discover_empty
                        } catch (e: CancellationException) {
                            throw e
                        } catch (_: Exception) {
                            message = R.string.discover_failed
                        } finally {
                            loading = false
                        }
                    }
                }, enabled = !loading && !screen.busy && terms.any { it.isLetterOrDigit() }) {
                    Text(tr(R.string.discover_find))
                }
                if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
                if (message != 0) Text(tr(message))
                result?.let { story ->
                    if (edition.route != null) {
                        var token by remember { mutableStateOf("") }
                        var draft by remember { mutableStateOf("") }
                        AiNotice(snapshot, !edition.managed)
                        if (!edition.managed) Secret(token, { token = it }, R.string.token)
                        Exploration(story, screen.answer?.takeIf { it.matches(story, language) },
                            story.sources.associateBy { it.id }, snapshot.canDispatch(snapshot) &&
                                !screen.busy && (edition.managed || token.isNotBlank()),
                            screen.busy, draft, { draft = it }, reader::clearConversation) { text, article, web ->
                            reader.ask(story, text, token, article, web)
                            token = ""
                        }
                    }
                    story.sources.forEach { source ->
                        Text(source.outlet + " · " + source.date, style = MaterialTheme.typography.labelLarge)
                        Report(source, compact = true)
                    }
                }
            }
        }
    }
}
