package io.theficos.riscontro

import android.content.*
import android.media.*
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.text.BreakIterator
import java.util.Locale

internal data class Segment(val language: String, val text: String, val story: Int = 0)

internal fun spokenChunks(text: String, language: String, limit: Int = 3500): List<String> = buildList {
    require(limit >= 2)
    val sentences = BreakIterator.getSentenceInstance(Locale.forLanguageTag(language)).apply { setText(text) }
    var start = 0
    while (start < text.length) {
        var end = minOf(start + limit, text.length)
        if (end < text.length) {
            val boundary = sentences.preceding(end + 1)
            if (boundary > start) end = boundary
            if (text[end].isLowSurrogate()) end--
        }
        add(text.substring(start, end))
        start = end
    }
}

// Only public material from the visible briefing, never questions or personal details.
internal fun narration(stories: List<Story>, language: String, live: Boolean = true): List<Segment> =
    stories.flatMapIndexed { index, story ->
        val overview = story.claims.firstOrNull {
            it.kind == "overview" && it.text.isNotBlank() && it.sources.isNotEmpty()
        }
        val source = story.sources.firstOrNull()
        val lang = if (overview == null) story.readingLanguage(language, live) else language
        val body = overview?.text ?: listOf(story.title, story.summary).filter { it.isNotBlank() }.distinct().joinToString(". ")
        val intro = if (overview == null) source?.outlet.orEmpty() else when (language) {
            "fr" -> if (live) "Résumé généré par intelligence artificielle" else "Exemple de résumé"
            "de" -> if (live) "KI-generierte Zusammenfassung" else "Beispielzusammenfassung"
            "es" -> if (live) "Resumen generado por IA" else "Resumen de ejemplo"
            "it" -> if (live) "Sintesi generata con IA" else "Sintesi di esempio"
            else -> if (live) "AI-generated overview" else "Example overview"
        }
        if (body.isBlank()) emptyList() else spokenChunks(listOf(intro, body).filter(String::isNotBlank).joinToString(". "), lang)
            .map { Segment(lang, it, index) }
    }

private class Speaker(
    private val progress: (Int) -> Unit,
    private val missing: (Set<String>) -> Unit,
    private val complete: (Boolean) -> Unit
) {
    private val handler = Handler(Looper.getMainLooper())
    private var engine: TextToSpeech? = null
    private var generation = 0
    private var release: (() -> Unit)? = null
    private fun guarded(operation: () -> Unit) {
        try {
            operation()
        } catch (_: RuntimeException) {
            stop()
            complete(false)
        }
    }

    fun stop() {
        generation++
        handler.removeCallbacksAndMessages(null)
        runCatching { engine?.stop() }
        runCatching { engine?.shutdown() }
        engine = null
        release?.invoke()
        release = null
    }

    fun play(context: Context, items: List<Segment>, start: Int, partial: Boolean) {
        stop()
        val run = generation
        fun finish(success: Boolean) {
            if (generation == run) {
                stop()
                complete(success)
            }
        }
        val timeout = Runnable { finish(false) }
        guarded {
            val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
            val audio = context.getSystemService(AudioManager::class.java)
            val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                .setAudioAttributes(attributes).setWillPauseWhenDucked(true)
                .setOnAudioFocusChangeListener({ if (it < 0) finish(false) }, handler).build()
            if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return@guarded finish(false)
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) finish(false)
                }
            }
            release = {
                runCatching { audio.abandonAudioFocusRequest(focus) }
                runCatching { context.unregisterReceiver(receiver) }
            }
            ContextCompat.registerReceiver(context, receiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                ContextCompat.RECEIVER_NOT_EXPORTED)
            handler.postDelayed(timeout, 15_000)
            engine = TextToSpeech(context.applicationContext) { status ->
                handler.post {
                    if (run != generation) return@post
                    val tts = engine
                    if (status != TextToSpeech.SUCCESS || tts == null) {
                        finish(false)
                        return@post
                    }
                    guarded setup@{
                        tts.setAudioAttributes(attributes)
                        val voices = tts.voices.orEmpty().filter {
                            !it.isNetworkConnectionRequired &&
                                TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
                        }.groupBy { it.locale.language }.mapValues { (_, options) -> options.maxBy { it.quality } }
                        val absent = items.drop(start).map { it.language }.toSet() - voices.keys
                        if (absent.isNotEmpty() && (!partial || items.drop(start).none { it.language in voices })) {
                            stop()
                            missing(absent)
                            return@setup
                        }
                        var current = -1
                        fun next(from: Int) {
                            if (run != generation) return
                            val index = (from until items.size).firstOrNull { items[it].language in voices } ?: return finish(true)
                            current = index
                            progress(index)
                            val item = items[index]
                            val voice: Voice = voices.getValue(item.language)
                            handler.removeCallbacks(timeout)
                            handler.postDelayed(timeout, 20_000L + item.text.length * 300L)
                            if ((tts.voice?.name != voice.name && tts.setVoice(voice) != TextToSpeech.SUCCESS) ||
                                tts.voice?.name != voice.name || tts.voice?.isNetworkConnectionRequired != false ||
                                tts.speak(item.text, TextToSpeech.QUEUE_FLUSH, null, index.toString()) != TextToSpeech.SUCCESS)
                                finish(false)
                        }
                        tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                            override fun onStart(id: String?) = Unit
                            override fun onDone(id: String?) {
                                handler.post { if (id?.toIntOrNull() == current) guarded { next(current + 1) } }
                            }
                            @Deprecated("Required by Android")
                            override fun onError(id: String?) { handler.post { finish(false) } }
                        })
                        next(start)
                    }
                }
            }
        }
    }
}

@Composable
internal fun Listen(stories: List<Story>, language: String, live: Boolean) {
    val context = LocalContext.current
    val segments = remember(stories, language, live) { narration(stories, language, live) }
    if (segments.isEmpty()) return
    key(segments) {
        var playing by remember { mutableStateOf(false) }
        var failed by remember { mutableStateOf(false) }
        var index by remember { mutableIntStateOf(-1) }
        var missing by remember { mutableStateOf(emptySet<String>()) }
        val speaker = remember { Speaker({ index = it }, { playing = false; missing = it }) { success ->
            playing = false
            failed = !success
            if (success) index = -1
        } }
        LifecycleResumeEffect(Unit) {
            onPauseOrDispose { speaker.stop(); playing = false }
        }
        fun play(position: Int, partial: Boolean = false) {
            failed = false
            missing = emptySet()
            playing = true
            index = position
            speaker.play(context, segments, position, partial)
        }
        Column(Modifier.padding(horizontal = 16.dp).heightIn(max = 220.dp)
            .verticalScroll(rememberScrollState())) {
            val story = segments.getOrNull(index)?.story
            if (story != null) Text(tr(R.string.voice_status, story + 1, stories.size, stories[story].title),
                Modifier.semantics { liveRegion = LiveRegionMode.Polite }, maxLines = 2)
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                OutlinedButton({
                    if (playing) { speaker.stop(); playing = false } else play(index.coerceAtLeast(0))
                }) { Text(tr(when {
                    playing -> R.string.voice_pause
                    index >= 0 -> R.string.voice_resume
                    else -> R.string.listen
                })) }
                if (story != null) {
                    val previous = segments.lastOrNull { it.story < story }?.story
                    val next = segments.indexOfFirst { it.story > story }
                    TextButton({ play(segments.indexOfFirst { it.story == previous }) }, enabled = previous != null) {
                        Text(tr(R.string.voice_previous))
                    }
                    TextButton({ play(next) }, enabled = next >= 0) { Text(tr(R.string.voice_next)) }
                    TextButton({
                        speaker.stop()
                        playing = false
                        failed = false
                        missing = emptySet()
                        index = -1
                    }) { Text(tr(R.string.stop_voice)) }
                }
            }
            if (failed || missing.isNotEmpty()) {
                Text(if (failed) tr(R.string.voice_failed) else tr(R.string.voice_missing, missing.joinToString()),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
                if (missing.isNotEmpty()) {
                    val remaining = segments.drop(index).distinctBy { it.story }
                    val skipped = remaining.count { it.language in missing }
                    if (skipped < remaining.size) TextButton({ play(index, true) }) { Text(tr(R.string.voice_partial, skipped)) }
                }
                TextButton({ runCatching { context.startActivity(Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)) } }) {
                    Text(tr(R.string.voice_setup))
                }
            }
        }
    }
}
