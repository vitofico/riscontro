package io.theficos.riscontro

import android.content.Context
import android.content.Intent
import android.speech.tts.TextToSpeech
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import java.util.Locale
import kotlin.math.ceil
import kotlinx.serialization.Serializable

internal data class AudioVoice(val name: String, val locale: String, val quality: Int)
internal typealias VoiceChoices = Map<String, List<AudioVoice>>

internal fun List<AudioVoice>.choose(name: String?) = firstOrNull { it.name == name } ?: maxBy { it.quality }

internal fun audioTime(items: List<Segment>, rate: Float): String {
    val words = items.sumOf { it.text.trim().split(Regex("\\s+")).size }
    val seconds = ceil(words * 60.0 / (150 * rate)).toInt()
    return String.format(Locale.ROOT, "%d:%02d", seconds / 60, seconds % 60)
}

internal val speechRates = listOf(.75f, 1f, 1.25f, 1.5f, 2f)

// Voice names belong to the engine that offers them. A voice that was removed
// later falls back to the best remaining one in choose().
@Serializable data class ListeningChoice(val rate: Float = 1f, val engine: String? = null,
    val voices: Map<String, String> = emptyMap())

internal fun ListeningChoice.encode() = json.encodeToString(ListeningChoice.serializer(), this)

internal fun listeningChoice(saved: String?, engines: Set<String>): ListeningChoice {
    val choice = saved?.let { runCatching { json.decodeFromString<ListeningChoice>(it) }.getOrNull() } ?: return ListeningChoice()
    val rate = choice.rate.takeIf { it in speechRates } ?: 1f
    return if (choice.engine == null || choice.engine in engines) choice.copy(rate = rate) else ListeningChoice(rate)
}

// Kept on this device only and cleared on sign-out.
internal fun Context.listeningPreferences() = getSharedPreferences("listening", Context.MODE_PRIVATE)

@Suppress("DEPRECATION")
internal fun Context.speechEngines(): Map<String, String> =
    packageManager.queryIntentServices(Intent(TextToSpeech.Engine.INTENT_ACTION_TTS_SERVICE), 0)
        .associate { it.serviceInfo.packageName to it.loadLabel(packageManager).toString() }

// Most direct page first. Not every device offers each of them.
internal fun speechSettings(engine: String?) = listOf(
    Intent("com.android.settings.TTS_SETTINGS"),
    Intent(TextToSpeech.Engine.ACTION_INSTALL_TTS_DATA).setPackage(engine),
    Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)
)

internal fun <T> openFirst(options: List<T>, open: (T) -> Unit) = options.any { runCatching { open(it) }.isSuccess }

@Composable
internal fun VoicePicker(language: String, choices: List<AudioVoice>, preference: String?, enabled: Boolean,
                         pick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val current = choices.choose(preference)
    Box {
        OutlinedButton({ open = true }, enabled = enabled) {
            Text(tr(R.string.audio_voice, languageName(language)) + " · " + current.name + " ▾")
        }
        DropdownMenu(open, { open = false }) {
            for (voice in choices) {
                ChoiceItem("${voice.name} (${voice.locale})", voice == current) { pick(voice.name); open = false }
            }
        }
    }
}
