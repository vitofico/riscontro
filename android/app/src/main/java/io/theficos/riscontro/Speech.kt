package io.theficos.riscontro

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect

internal data class Segment(val language: String, val text: String)

// Only public material from the visible briefing, never questions or personal details.
internal fun narration(stories: List<Story>, language: String): List<Segment> = stories.mapNotNull { story ->
    val overview = story.claims.firstOrNull { it.kind == "overview" && it.sources.isNotEmpty() }
    val lang = if (overview == null) story.sources.firstOrNull()?.lang ?: language else language
    val text = overview?.text ?: listOf(story.title, story.summary).filter { it.isNotBlank() }.distinct().joinToString(". ")
    if (text.isBlank()) null else Segment(lang, text.take(3500))
}

// Choose a specific installed offline voice before every language change.
// Do not use setLanguage, which can select a network voice or request a download.
private class Speaker(private val complete: (Boolean) -> Unit) {
    private val handler = Handler(Looper.getMainLooper())
    private var engine: TextToSpeech? = null
    private var generation = 0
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
        runCatching { engine?.stop() }
        runCatching { engine?.shutdown() }
        engine = null
    }

    fun play(context: Context, items: List<Segment>) {
        stop()
        val run = generation
        fun finish(success: Boolean) {
            if (generation == run) {
                stop()
                complete(success)
            }
        }
        try {
            engine = TextToSpeech(context.applicationContext) { status ->
                handler.post {
                    if (run != generation) return@post
                    val tts = engine
                    if (status != TextToSpeech.SUCCESS || tts == null) {
                        finish(false)
                        return@post
                    }
                    guarded {
                        val voices = tts.voices.orEmpty().filter {
                            !it.isNetworkConnectionRequired &&
                                TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
                        }.groupBy { it.locale.language }.mapValues { (_, options) -> options.maxBy { it.quality } }
                        if (items.any { it.language !in voices }) {
                            finish(false)
                            return@guarded
                        }
                        fun next(index: Int) {
                            if (run != generation) return
                            if (index >= items.size) return finish(true)
                            val item = items[index]
                            val voice: Voice = voices.getValue(item.language)
                            if (tts.setVoice(voice) != TextToSpeech.SUCCESS || tts.voice?.name != voice.name ||
                                tts.speak(item.text, TextToSpeech.QUEUE_FLUSH, null, index.toString()) != TextToSpeech.SUCCESS)
                                finish(false)
                        }
                        tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                            override fun onStart(id: String?) = Unit
                            override fun onDone(id: String?) {
                                handler.post { guarded { id?.toIntOrNull()?.let { next(it + 1) } } }
                            }
                            @Deprecated("Required by Android")
                            override fun onError(id: String?) { handler.post { finish(false) } }
                        })
                        next(0)
                    }
                }
            }
        } catch (_: RuntimeException) { finish(false) }
    }
}

@Composable
internal fun Listen(stories: List<Story>, language: String) {
    val context = LocalContext.current
    val segments = remember(stories, language) { narration(stories, language) }
    if (segments.isEmpty()) return
    var playing by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    val speaker = remember { Speaker { success -> playing = false; failed = !success } }
    LifecycleResumeEffect(segments) {
        onPauseOrDispose { speaker.stop(); playing = false }
    }
    Column(Modifier.padding(horizontal = 16.dp)) {
        OutlinedButton({
            failed = false
            playing = !playing
            if (playing) speaker.play(context, segments) else speaker.stop()
        }) { Text(tr(if (playing) R.string.stop_voice else R.string.listen)) }
        if (failed) Text(tr(R.string.no_voice), style = MaterialTheme.typography.bodySmall)
    }
}
