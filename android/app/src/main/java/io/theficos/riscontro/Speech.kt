package io.theficos.riscontro

import android.content.*
import android.media.*
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.Alignment
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import java.text.BreakIterator
import java.util.Locale

internal data class Segment(val language: String, val text: String, val story: Int = 0)

internal fun spokenChunks(text: String, language: String, limit: Int = 3500): List<String> = buildList {
    require(limit >= 2)
    if (text.length <= limit) {
        if (text.isNotEmpty()) add(text)
        return@buildList
    }
    val sentences = BreakIterator.getSentenceInstance(Locale.forLanguageTag(language)).apply { setText(text) }
    var start = 0
    while (start < text.length) {
        var end = minOf(start + limit, text.length)
        if (end < text.length) {
            val boundary = sentences.preceding(end + 1)
            val word = if (boundary <= start) text.lastIndexOf(' ', end - 1) + 1 else boundary
            if (word > start) end = word
            if (text[end].isLowSurrogate()) end--
        }
        add(text.substring(start, end))
        start = end
    }
}

// Only public material from the visible briefing, never questions or personal details.
internal fun narration(stories: List<Story>, language: String, live: Boolean = true, extraLabels: Map<String, String> = emptyMap()): List<Segment> =
    stories.flatMapIndexed { index, story ->
        val reports = story.sources.filterNot { it.social }
        val cited = story.claims.filter { claim ->
            claim.text.isNotBlank() && claim.sources.isNotEmpty() &&
                claim.sources.all { id -> reports.any { it.id == id } }
        }
        val overview = cited.firstOrNull { it.kind == "overview" }
        val source = reports.firstOrNull() ?: return@flatMapIndexed emptyList()
        val lang = if (overview == null) story.readingLanguage(language, live) else language
        val body = if (overview != null) {
            val extras = cited.mapNotNull { claim ->
                extraLabels[claim.kind]?.takeIf { claim.kind in setOf("correction", "disputed", "uncertain") }
                    ?.let { "$it. ${claim.text}" }
            }
            (extras + overview.text).joinToString(". ")
        } else listOf(story.title, story.summary).filter { it.isNotBlank() }.distinct().joinToString(". ")
        val intro = if (overview == null) source.outlet else when (language) {
            "fr" -> if (live) "Résumé généré par intelligence artificielle" else "Exemple de résumé"
            "de" -> if (live) "KI-generierte Zusammenfassung" else "Beispielzusammenfassung"
            "es" -> if (live) "Resumen generado por IA" else "Resumen de ejemplo"
            "it" -> if (live) "Sintesi generata con IA" else "Sintesi di esempio"
            else -> if (live) "AI-generated overview" else "Example overview"
        }
        if (body.isBlank()) emptyList() else spokenChunks(listOf(intro, body).filter(String::isNotBlank).joinToString(". "), lang)
            .map { Segment(lang, it, index) }
    }

private fun TextToSpeech.localVoices() = voices.orEmpty().filter {
    !it.isNetworkConnectionRequired &&
        TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
}.groupBy { it.locale.language }

private fun Map<String, List<Voice>>.choices(): VoiceChoices = mapValues { (_, options) ->
    options.map { AudioVoice(it.name, it.locale.toLanguageTag(), it.quality) }
}

// Late focus and TTS callbacks belong only to the playback that registered them.
internal class SpeechRun {
    var generation = 0
        private set
    fun cancel() { generation++ }
    fun accepts(token: Int) = token == generation
}

internal class SpeechInterruption(private val stop: () -> Unit) {
    private var interrupted = false
    fun focus(change: Int) { if (change < 0) disconnected() }
    fun disconnected() {
        if (interrupted) return
        interrupted = true
        stop()
    }
}

internal fun speechLatency(requested: Long, initialized: Long, started: Long) =
    (initialized - requested) to (started - initialized)

private class Speaker(
    private val found: (VoiceChoices) -> Unit,
    private val progress: (Int) -> Unit,
    private val missing: (Set<String>) -> Unit,
    private val setupFailed: () -> Unit,
    private val complete: (Boolean) -> Unit
) {
    private val handler = Handler(Looper.getMainLooper())
    private var engine: TextToSpeech? = null
    private val playback = SpeechRun()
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
        playback.cancel()
        handler.removeCallbacksAndMessages(null)
        runCatching { engine?.stop() }
        runCatching { engine?.shutdown() }
        engine = null
        release?.invoke()
        release = null
    }

    // Enumerate on demand without acquiring audio focus or submitting text.
    fun inspect(context: Context, packageName: String?) {
        stop()
        val run = playback.generation
        handler.postDelayed({ if (playback.accepts(run)) stop() }, 15_000)
        try {
            engine = TextToSpeech(context.applicationContext, { status ->
                handler.post {
                    if (!playback.accepts(run)) return@post
                    if (status == TextToSpeech.SUCCESS) {
                        runCatching { engine?.localVoices()?.choices() }.getOrNull()?.let(found)
                    }
                    stop()
                }
            }, packageName)
        } catch (_: RuntimeException) {
            stop()
        }
    }

    fun play(context: Context, items: List<Segment>, start: Int, partial: Boolean, rate: Float, preferredVoices: Map<String, String>, packageName: String?) {
        stop()
        val run = playback.generation
        fun finish(success: Boolean) {
            if (playback.accepts(run)) {
                stop()
                complete(success)
            }
        }
        val requested = android.os.SystemClock.elapsedRealtime()
        var initialized = 0L
        var firstAudio = false
        fun startupFailure() {
            if (playback.accepts(run)) {
                stop()
                setupFailed()
            }
        }
        val timeout = Runnable { if (initialized == 0L) startupFailure() else finish(false) }
        guarded {
            val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
            val audio = context.getSystemService(AudioManager::class.java)
            val interruption = SpeechInterruption { finish(false) }
            val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                .setAudioAttributes(attributes).setWillPauseWhenDucked(true)
                .setOnAudioFocusChangeListener({ interruption.focus(it) }, handler).build()
            if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return@guarded finish(false)
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) interruption.disconnected()
                }
            }
            // Some output devices disappear without a noisy broadcast.
            // Reconnection deliberately has no callback that can restart speech.
            val routes = object : AudioDeviceCallback() {
                override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) {
                    if (removed.any { it.isSink && privateOutput(it.type) }) interruption.disconnected()
                }
            }
            release = {
                runCatching { audio.unregisterAudioDeviceCallback(routes) }
                runCatching { audio.abandonAudioFocusRequest(focus) }
                runCatching { context.unregisterReceiver(receiver) }
            }
            audio.registerAudioDeviceCallback(routes, handler)
            ContextCompat.registerReceiver(context, receiver, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
                ContextCompat.RECEIVER_NOT_EXPORTED)
            handler.postDelayed(timeout, 15_000)
            engine = TextToSpeech(context.applicationContext, { status ->
                handler.post {
                    if (!playback.accepts(run)) return@post
                    val tts = engine
                    if (status != TextToSpeech.SUCCESS || tts == null) {
                        startupFailure()
                        return@post
                    }
                    initialized = android.os.SystemClock.elapsedRealtime()
                    guarded setup@{
                        tts.setAudioAttributes(attributes)
                        if (tts.setSpeechRate(rate) != TextToSpeech.SUCCESS)
                            return@setup finish(false)
                        val available = tts.localVoices()
                        val choices = available.choices()
                        found(choices)
                        val voices = available.mapValues { (lang, group) ->
                            val preferred = choices.getValue(lang).choose(preferredVoices[lang])
                            group.first { it.name == preferred.name }
                        }
                        val absent = items.drop(start).map { it.language }.toSet() - voices.keys
                        if (absent.isNotEmpty() && (!partial || items.drop(start).none { it.language in voices })) {
                            stop()
                            missing(absent)
                            return@setup
                        }
                        var current = -1
                        fun next(from: Int) {
                            if (!playback.accepts(run)) return
                            val index = (from until items.size).firstOrNull { items[it].language in voices } ?: return finish(true)
                            current = index
                            progress(index)
                            val item = items[index]
                            val voice: Voice = voices.getValue(item.language)
                            handler.removeCallbacks(timeout)
                            handler.postDelayed(timeout, 20_000L + (item.text.length * 300L / rate).toLong())
                            if ((tts.voice?.name != voice.name && tts.setVoice(voice) != TextToSpeech.SUCCESS) ||
                                tts.voice?.name != voice.name || tts.voice?.isNetworkConnectionRequired != false ||
                                TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED in tts.voice?.features.orEmpty() ||
                                tts.speak(item.text, TextToSpeech.QUEUE_FLUSH, null, index.toString()) != TextToSpeech.SUCCESS)
                                finish(false)
                        }
                        tts.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                            override fun onStart(id: String?) {
                                val began = android.os.SystemClock.elapsedRealtime()
                                handler.post {
                                    if (playback.accepts(run) && !firstAudio && id?.toIntOrNull() == current) {
                                        firstAudio = true
                                        val (setup, latency) = speechLatency(requested, initialized, began)
                                        android.util.Log.d("RiscontroSpeech", "setup_ms=" + setup +
                                            " first_start_ms=" + latency)
                                    }
                                }
                            }
                            override fun onDone(id: String?) {
                                handler.post { if (id?.toIntOrNull() == current) guarded { next(current + 1) } }
                            }
                            @Deprecated("Required by Android")
                            override fun onError(id: String?) { handler.post { finish(false) } }
                        })
                        next(start)
                    }
                }
            }, packageName)
        }
    }
}

private val sentenceEnd = Regex("(?<=[.!?…])\\s+")

internal fun listeningPassages(segments: List<Segment>, limit: Int = 180): List<Segment> = segments.flatMap { segment ->
    segment.text.split(sentenceEnd).filter(String::isNotBlank).flatMap { sentence ->
        spokenChunks(sentence, segment.language, limit).filter(String::isNotBlank).map { segment.copy(text = it) }
    }
}

internal fun listeningMinutes(segments: List<Segment>, rate: Float): Int {
    val space = Regex("\\s+")
    val words = segments.sumOf { it.text.trim().split(space).size }
    return kotlin.math.ceil(words / (150.0 * rate)).toInt()
}

// Keep original segment indices so TTS callbacks map directly to transcript rows.
internal fun playbackQueue(items: List<Segment>, start: Int, stopAfter: Boolean): List<Segment> {
    if (!stopAfter) return items
    val end = (start until items.size).firstOrNull { items[it].story != items[start].story } ?: items.size
    return items.subList(0, end)
}

@Composable
internal fun Listen(stories: List<Story>, language: String, live: Boolean) {
    val context = LocalContext.current
    val locale = LocalReaderResources.current.configuration.locales[0]
    val number = remember(locale) { java.text.NumberFormat.getNumberInstance(locale) }
    val engines = remember(context) { context.speechEngines() }
    val preferences = remember(context) { context.listeningPreferences() }
    var choice by remember { mutableStateOf(listeningChoice(preferences.getString("choice", null), engines.keys)) }
    fun choose(next: ListeningChoice) {
        choice = next
        preferences.edit().putString("choice", next.encode()).apply()
    }
    val rate = choice.rate
    var stopAfter by remember { mutableStateOf(false) }
    var queue by remember { mutableStateOf(false) }
    var single by remember { mutableStateOf(false) }
    var extended by remember { mutableStateOf(false) }
    var quiet by remember { mutableStateOf(false) }
    val labels = if (extended) mapOf("correction" to tr(R.string.correction),
        "disputed" to tr(R.string.disputed), "uncertain" to tr(R.string.uncertain)) else emptyMap()
    val all = remember(stories, language, live, labels) {
        listeningPassages(narration(stories, language, live, labels))
    }
    if (all.isEmpty()) return
    val base = remember(all, single, language) { if (single) all.filter { it.language == language } else all }
    var shorter by remember(base) { mutableIntStateOf(-1) }
    var retry by remember(base) { mutableStateOf(false) }
    val segments = remember(base, shorter) { retryPassages(base, shorter) }
    key(segments, shorter) {
        val groups = remember(segments) { segments.indices.groupBy { segments[it].story } }
        var playing by remember { mutableStateOf(false) }
        var startup by remember { mutableStateOf(false) }
        var failed by remember { mutableStateOf(false) }
        var index by remember { mutableIntStateOf(-1) }
        var missing by remember { mutableStateOf(emptySet<String>()) }
        var voices by remember { mutableStateOf<VoiceChoices>(emptyMap()) }
        var skipping by remember { mutableStateOf(false) }
        val speaker = remember { Speaker({ voices = it }, { index = it }, { playing = false; missing = it },
            { playing = false; startup = true; failed = true }) { success ->
            playing = false
            failed = !success
            if (success) index = -1
        } }
        LifecycleResumeEffect(Unit) {
            onPauseOrDispose { speaker.stop(); playing = false }
        }
        // Playback stops in the background, so the display timeout would end it too.
        val view = LocalView.current
        DisposableEffect(view, playing) {
            view.keepScreenOn = playing
            onDispose { view.keepScreenOn = false }
        }
        if (queue && !playing) {
            LifecycleResumeEffect(choice.engine) {
                voices = emptyMap()
                val probe = Speaker({ voices = it }, {}, {}, {}, {})
                probe.inspect(context, choice.engine)
                onPauseOrDispose { probe.stop() }
            }
        }
        fun stop() {
            speaker.stop()
            playing = false
            failed = false
            startup = false
            missing = emptySet()
            index = -1
        }
        fun play(position: Int, partial: Boolean = false, hold: Boolean = false) {
            if (position !in segments.indices) return
            stop()
            index = position
            skipping = partial
            if (hold) return
            playing = true
            speaker.play(context, playbackQueue(segments, index, stopAfter), index, partial, rate, choice.voices, choice.engine)
        }
        LaunchedEffect(shorter) {
            if (retry && shorter in segments.indices) {
                retry = false
                play(shorter)
            }
        }
        fun step(position: Int) = play(position, skipping, hold = !playing && !failed && missing.isEmpty())
        val story = segments.getOrNull(index)?.story
        val minutes = remember(segments, rate) { listeningMinutes(segments, rate) }
        val remainingTime = remember(segments, index, stopAfter, skipping, rate, voices) {
            if (index < 0) null else audioTime(playbackQueue(segments, index, stopAfter).drop(index)
                .filter { !skipping || it.language in voices }, rate)
        }
        Column(Modifier.padding(horizontal = 16.dp).heightIn(max = 220.dp)
            .verticalScroll(rememberScrollState())) {
            if (story != null) {
                val parts = groups.getValue(story)
                val position = index - parts.first() + 1
                Text(tr(R.string.voice_status, groups.keys.indexOf(story) + 1, groups.size, stories[story].title),
                    Modifier.semantics { if (!quiet) liveRegion = LiveRegionMode.Polite }, maxLines = 2)
                LinearProgressIndicator(progress = { position.toFloat() / parts.size }, modifier = Modifier.fillMaxWidth())
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    val previousLabel = tr(R.string.audio_prev_passage)
                    val nextLabel = tr(R.string.audio_next_passage)
                    val replayLabel = tr(R.string.audio_replay_story)
                    IconButton({ play(parts.first()) }, Modifier.semantics { contentDescription = replayLabel }) {
                        Text("↺", style = MaterialTheme.typography.titleLarge)
                    }
                    IconButton({ step(index - 1) }, Modifier.semantics { contentDescription = previousLabel },
                        enabled = position > 1) { Text("‹", style = MaterialTheme.typography.headlineSmall) }
                    Text(tr(R.string.audio_passage_label) + " $position / ${parts.size}", Modifier.weight(1f),
                        style = MaterialTheme.typography.labelLarge, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
                    IconButton({ step(index + 1) }, Modifier.semantics { contentDescription = nextLabel },
                        enabled = index < parts.last()) { Text("›", style = MaterialTheme.typography.headlineSmall) }
                }
            }
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                OutlinedButton({
                    if (playing) { speaker.stop(); playing = false } else play(index.coerceAtLeast(0), index >= 0 && skipping)
                }, enabled = segments.isNotEmpty()) { Text(tr(when {
                    playing -> R.string.voice_pause
                    index >= 0 -> R.string.voice_resume
                    else -> R.string.listen
                })) }
                if (story != null) {
                    TextButton(::stop) { Text(tr(R.string.stop_voice)) }
                    val previous = groups.keys.lastOrNull { it < story }
                    val next = groups.keys.firstOrNull { it > story }
                    TextButton({ previous?.let { step(groups.getValue(it).first()) } }, enabled = previous != null) {
                        Text(tr(R.string.voice_previous))
                    }
                    TextButton({ next?.let { step(groups.getValue(it).first()) } }, enabled = next != null) {
                        Text(tr(R.string.voice_next))
                    }
                }
            }
            if (failed || missing.isNotEmpty()) {
                if (failed && !startup && shorter < 0 && index in base.indices && base[index].text.length > 80) TextButton({ retry = true; shorter = index }) { Text(tr(R.string.short_retry)) }
                Text(if (startup) tr(R.string.speech_init) else if (failed) tr(R.string.voice_failed) else tr(R.string.voice_missing, missing.joinToString { languageName(it) }),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
                if (missing.isNotEmpty()) {
                    val remaining = playbackQueue(segments, index, stopAfter).drop(index).distinctBy { it.story }
                    val skipped = remaining.count { it.language in missing }
                    if (skipped < remaining.size) TextButton({ play(index, true) }) { Text(tr(R.string.voice_partial, skipped)) }
                }
                var unavailable by remember { mutableStateOf(false) }
                TextButton({ unavailable = !openFirst(speechSettings(choice.engine)) { context.startActivity(it) } }) {
                    Text(tr(R.string.voice_setup))
                }
                if (unavailable) Text(tr(R.string.voice_settings_failed),
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite }, style = MaterialTheme.typography.bodySmall)
            }
            TextButton({ queue = true }) {
                val duration = remainingTime?.let { tr(R.string.audio_remaining, it) } ?: "≈ $minutes min"
                Text(tr(R.string.audio_queue_title) + " · ${groups.size}/${stories.size} · $duration · ${number.format(rate)}×")
            }
        }
        if (queue) AlertDialog(
            onDismissRequest = { queue = false },
            title = { Text(tr(R.string.audio_queue_title)) },
            confirmButton = { TextButton({ queue = false }) { Text(tr(R.string.close)) } },
            text = {
                val queueList = rememberLazyListState()
                LazyColumn(state = queueList) {
                    item {
                        if (engines.size > 1 && !playing) {
                            Text(tr(R.string.speech_engine))
                            engines.forEach { (name, label) ->
                                FilterChip(choice.engine == name, {
                                    choose(ListeningChoice(rate, name))
                                    missing = emptySet()
                                }, { Text(label) })
                            }
                        }
                        Text(tr(R.string.audio_local_only_voice) + " · ≈ $minutes min")
                        for (lang in segments.map { it.language }.distinct()) {
                            val group = voices[lang].orEmpty()
                            if (group.size > 1) key(lang) {
                                VoicePicker(lang, group, choice.voices[lang], !playing) {
                                    choose(choice.copy(voices = choice.voices + (lang to it)))
                                }
                            }
                        }
                        Text(tr(R.string.audio_voice_speed), style = MaterialTheme.typography.labelLarge)
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            for (speed in speechRates)
                                FilterChip(rate == speed, { choose(choice.copy(rate = speed)) }, { Text(number.format(speed) + "×") }, enabled = !playing)
                        }
                        SettingSwitch(tr(R.string.audio_end_story), stopAfter, index < 0) { stopAfter = it }
                        SettingSwitch(tr(R.string.audio_only_language) + " · " + languageName(language), single, index < 0) { single = it }
                        SettingSwitch(tr(R.string.audio_extended_voice), extended, index < 0) { extended = it }
                        SettingSwitch(tr(R.string.audio_quiet_voice), quiet) { quiet = it }
                        if (groups.isEmpty()) {
                            Text(tr(R.string.voice_empty), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                            TextButton({ single = false }) { Text(tr(R.string.all_stories)) }
                        }
                    }
                    itemsIndexed(groups.keys.toList(), key = { _, id -> stories[id].id }) { position, id ->
                        val parts = groups.getValue(id)
                        var expanded by remember { mutableStateOf(false) }
                        HorizontalDivider()
                        TextButton({
                            expanded = !expanded
                            if (expanded) queueList.requestScrollToItem(position + 1)
                        }, Modifier.expandedState(expanded).fillMaxWidth().semantics { selected = story == id }) {
                            if (story == id) Text(if (playing) "▶  " else "Ⅱ  ", Modifier.clearAndSetSemantics {})
                            val duration = remember(parts, rate) { audioTime(parts.map { segments[it] }, rate) }
                            Text(segments[parts.first()].language.uppercase() + " · ≈ $duration · " + stories[id].title,
                                Modifier.weight(1f), color = if (story == id) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                            DisclosureMark(expanded)
                        }
                        if (expanded) {
                            OutlinedButton({ play(parts.first()); queue = false }) { Text(tr(R.string.listen)) }
                            parts.forEachIndexed { n, part ->
                                val action = tr(R.string.audio_play_passage) + " ${n + 1}"
                                Surface(onClick = { play(part); queue = false },
                                    modifier = Modifier.fillMaxWidth().semantics { selected = index == part },
                                    color = if (index == part) MaterialTheme.colorScheme.primaryContainer else androidx.compose.ui.graphics.Color.Transparent) {
                                    Column(Modifier.padding(10.dp)) {
                                        Text(action, style = MaterialTheme.typography.labelMedium)
                                        Text(passage(segments[part].text, segments[part].language))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        )
    }
}

// Keep every completed passage in place so the old index starts the retry.
internal fun retryPassages(base: List<Segment>, index: Int) =
    if (index !in base.indices) base else base.take(index) + listeningPassages(base.drop(index), 80)

internal fun privateOutput(type: Int) = when (type) {
    AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
    AudioDeviceInfo.TYPE_USB_HEADSET, AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
    AudioDeviceInfo.TYPE_BLUETOOTH_SCO, AudioDeviceInfo.TYPE_BLE_HEADSET,
    AudioDeviceInfo.TYPE_HEARING_AID -> true
    else -> false
}
