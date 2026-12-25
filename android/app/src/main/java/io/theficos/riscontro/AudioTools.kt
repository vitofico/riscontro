package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import java.util.Locale
import kotlin.math.ceil

internal data class AudioVoice(val name: String, val locale: String, val quality: Int)
internal typealias VoiceChoices = Map<String, List<AudioVoice>>

internal fun List<AudioVoice>.choose(name: String?) = firstOrNull { it.name == name } ?: maxBy { it.quality }

internal fun audioTime(items: List<Segment>, rate: Float): String {
    val words = items.sumOf { it.text.trim().split(Regex("\\s+")).size }
    val seconds = ceil(words * 60.0 / (150 * rate)).toInt()
    return String.format(Locale.ROOT, "%d:%02d", seconds / 60, seconds % 60)
}

@Composable
internal fun VoicePicker(language: String, choices: List<AudioVoice>, preference: String?, enabled: Boolean,
                         pick: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val current = choices.choose(preference)
    Box {
        OutlinedButton({ open = true }, enabled = enabled) {
            Text(tr(R.string.audio_voice, language.uppercase()) + " · " + current.name + " ▾")
        }
        DropdownMenu(open, { open = false }) {
            for (voice in choices) {
                DropdownMenuItem({
                    Text("${voice.name} (${voice.locale})", Modifier.semantics { selected = voice == current })
                }, { pick(voice.name); open = false })
            }
        }
    }
}
