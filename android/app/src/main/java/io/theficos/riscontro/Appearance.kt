package io.theficos.riscontro

import android.content.Context
import androidx.activity.ComponentActivity
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat

internal data class Sheet(
    val paper: Color, val raised: Color, val sunken: Color, val ink: Color,
    val muted: Color, val rule: Color, val field: Color, val accent: Color,
    val strong: Color, val soft: Color, val onAccent: Color, val danger: Color
)

internal enum class Day(val label: Int, val sheet: Sheet) {
    EDICOLA(R.string.edicola, Sheet(
        Color(0xFFFCFAF3), Color(0xFFFFFFFB), Color(0xFFF0F1E9), Color(0xFF192E2D),
        Color(0xFF526664), Color(0xFFD4DBD2), Color(0xFF71837E), Color(0xFF11655B),
        Color(0xFF09534B), Color(0xFFDAEEE6), Color.White, Color(0xFF9B3321)
    )),
    RIVIERA(R.string.riviera, Sheet(
        Color(0xFFF3F7FD), Color(0xFFFCFDFF), Color(0xFFE7EEF9), Color(0xFF1B2F49),
        Color(0xFF52627C), Color(0xFFCCD6E6), Color(0xFF748299), Color(0xFF3C528B),
        Color(0xFF263F74), Color(0xFFDFE8FA), Color.White, Color(0xFFA42A3A)
    )),
    AEGEAN(R.string.aegean, Sheet(
        Color(0xFFFAF7EF), Color(0xFFE4EDF1), Color(0xFFE0E6E7), Color(0xFF1E2B36),
        Color(0xFF4B5D6A), Color(0xFFC1CED7), Color(0xFF6B7F90), Color(0xFF25578A),
        Color(0xFFA43F33), Color(0xFFDCEAF5), Color(0xFFFAF7EF), Color(0xFFA42A3A)
    ))
}

internal enum class Night(val label: Int, val sheet: Sheet) {
    VESPRO(R.string.vespro, Sheet(
        Color(0xFF211D27), Color(0xFF302933), Color(0xFF19151D), Color(0xFFF5E9DD),
        Color(0xFFC6B9BB), Color(0xFF4A424E), Color(0xFF998D9B), Color(0xFFFFAE87),
        Color(0xFFFFC5AC), Color(0xFF4C3131), Color(0xFF371B12), Color(0xFFFF9C9C)
    )),
    FONDALE(R.string.fondale, Sheet(
        Color(0xFF0F2026), Color(0xFF192F35), Color(0xFF0A181D), Color(0xFFE0F2EE),
        Color(0xFFA0BBB9), Color(0xFF324950), Color(0xFF779993), Color(0xFF79D6BD),
        Color(0xFFA2EBCD), Color(0xFF19413E), Color(0xFF062D27), Color(0xFFFFA897)
    )),
    AEGEAN(R.string.aegean, Sheet(
        Color(0xFF132D42), Color(0xFF1C3A53), Color(0xFF132D42), Color(0xFFFAF1E0),
        Color(0xFFB7C9D6), Color(0xFF3B566B), Color(0xFF859DAE), Color(0xFF9AC7E8),
        Color(0xFFF2A38E), Color(0xFF234C70), Color(0xFF15334C), Color(0xFFFFA897)
    ))
}

internal enum class Mode(val label: Int) {
    SYSTEM(R.string.system_mode), LIGHT(R.string.light_mode), DARK(R.string.dark_mode), OLED(R.string.oled_mode)
}

internal data class Appearance(
    val day: Day = Day.EDICOLA,
    val night: Night = Night.VESPRO,
    val mode: Mode = Mode.SYSTEM,
    val serif: Boolean = false,
    val size: Int = 17,
    val compact: Boolean = false,
    val narrow: Boolean = false
) {
    fun aegeanPair() = copy(day = Day.AEGEAN, night = Night.AEGEAN, mode = Mode.SYSTEM)

    fun dark(system: Boolean) = when (mode) {
        Mode.SYSTEM -> system
        Mode.LIGHT -> false
        Mode.DARK, Mode.OLED -> true
    }

    fun colors(system: Boolean): ColorScheme {
        val dark = dark(system)
        val sheet = if (dark) night.sheet else day.sheet
        val base = if (dark) darkColorScheme() else lightColorScheme()
        val background = if (mode == Mode.OLED) Color.Black else sheet.paper
        val colors = with(sheet) {
            base.copy(
                primary = accent, onPrimary = onAccent, primaryContainer = soft, onPrimaryContainer = ink,
                secondary = strong, onSecondary = onAccent, secondaryContainer = soft, onSecondaryContainer = ink,
                tertiary = strong, onTertiary = onAccent, tertiaryContainer = soft, onTertiaryContainer = ink,
                background = background, onBackground = ink, surface = background, onSurface = ink,
                surfaceVariant = sunken, onSurfaceVariant = muted, surfaceTint = Color.Transparent,
                surfaceBright = raised, surfaceDim = sunken, surfaceContainer = raised,
                surfaceContainerHigh = raised, surfaceContainerHighest = soft,
                surfaceContainerLow = raised, surfaceContainerLowest = background,
                outline = field, outlineVariant = rule, error = danger,
                inverseSurface = ink, inverseOnSurface = paper, inversePrimary = soft
            )
        }
        val aegean = if (dark) night == Night.AEGEAN else day == Day.AEGEAN
        return if (!aegean) colors else colors.aegeanDetails(dark)
    }

    fun typography(): Typography {
        val defaults = Typography()
        val face = if (serif) FontFamily.Serif else FontFamily.SansSerif
        return defaults.copy(
            bodyLarge = defaults.bodyLarge.copy(fontFamily = face, fontSize = size.sp,
                lineHeight = (size * 1.58).sp),
            headlineMedium = defaults.headlineMedium.copy(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold),
            headlineLarge = defaults.headlineLarge.copy(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold,
                fontSize = (size + 15).sp, lineHeight = (size + 21).sp),
            headlineSmall = defaults.headlineSmall.copy(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold,
                fontSize = (size + 5).sp, lineHeight = (size + 11).sp),
            titleLarge = defaults.titleLarge.copy(fontFamily = FontFamily.Serif, fontWeight = FontWeight.SemiBold, fontSize = (size + 2).sp,
                lineHeight = (size + 9).sp)
        )
    }
}

internal val LocalAppearance = compositionLocalOf { Appearance() }
private val LocalSetAppearance = compositionLocalOf<(Appearance) -> Unit> { {} }

@Composable
internal fun ComponentActivity.ReaderTheme(content: @Composable () -> Unit) {
    val prefs = remember { getSharedPreferences("appearance", Context.MODE_PRIVATE) }
    var settings by remember {
        mutableStateOf(Appearance(
            day = Day.entries.find { it.name == prefs.getString("day", null) } ?: Day.EDICOLA,
            night = Night.entries.find { it.name == prefs.getString("night", null) } ?: Night.VESPRO,
            mode = Mode.entries.find { it.name == prefs.getString("mode", null) } ?: Mode.SYSTEM,
            serif = prefs.getBoolean("serif", false),
            size = prefs.getInt("size", 17).coerceIn(15, 23),
            compact = prefs.getBoolean("compact", false),
            narrow = prefs.getBoolean("narrow", false)
        ))
    }
    val system = isSystemInDarkTheme()
    val scheme = remember(settings, system) { settings.colors(system) }
    val typography = remember(settings) { settings.typography() }
    SideEffect {
        val controls = WindowCompat.getInsetsController(window, window.decorView)
        controls.isAppearanceLightStatusBars = !settings.dark(system)
        controls.isAppearanceLightNavigationBars = !settings.dark(system)
    }
    val update: (Appearance) -> Unit = { value ->
        settings = value
        prefs.edit().putString("day", value.day.name).putString("night", value.night.name).putString("mode", value.mode.name)
            .putBoolean("serif", value.serif).putInt("size", value.size)
            .putBoolean("compact", value.compact).putBoolean("narrow", value.narrow).apply()
    }
    CompositionLocalProvider(LocalAppearance provides settings, LocalSetAppearance provides update) {
        MaterialTheme(colorScheme = scheme, typography = typography, content = content)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun AppearanceButton() {
    var open by remember { mutableStateOf(false) }
    val appearance = LocalAppearance.current
    val change = LocalSetAppearance.current
    TextButton(onClick = { open = true }) { Text(tr(R.string.appearance)) }
    if (!open) return
    AlertDialog(
        onDismissRequest = { open = false },
        title = { Text(tr(R.string.appearance)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(tr(R.string.tagline), style = MaterialTheme.typography.headlineSmall)
                Text(tr(R.string.display_mode), Modifier.semantics { heading() })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Mode.entries.forEach { mode ->
                        FilterChip(mode == appearance.mode, { change(appearance.copy(mode = mode)) },
                            { Text(tr(mode.label)) })
                    }
                }
                Text(tr(R.string.day_color), Modifier.semantics { heading() })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Day.entries.forEach { choice ->
                        PaletteChip(choice.label, choice.sheet, choice == appearance.day) {
                            change(appearance.copy(day = choice))
                        }
                    }
                }
                Text(tr(R.string.night_color), Modifier.semantics { heading() })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Night.entries.forEach { choice ->
                        PaletteChip(choice.label, choice.sheet, choice == appearance.night) {
                            change(appearance.copy(night = choice))
                        }
                    }
                }
                TextButton(onClick = { change(appearance.aegeanPair()) }) {
                    Text(tr(R.string.aegean_pair))
                }
                val sizeLabel = tr(R.string.reading_size, appearance.size)
                Text(sizeLabel, Modifier.semantics { heading() })
                Slider(appearance.size.toFloat(), { change(appearance.copy(size = it.toInt())) },
                    modifier = Modifier.semantics { contentDescription = sizeLabel },
                    valueRange = 15f..23f, steps = 7)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(appearance.serif, { change(appearance.copy(serif = true)) },
                        { Text(tr(R.string.serif), fontFamily = FontFamily.Serif) })
                    FilterChip(!appearance.serif, { change(appearance.copy(serif = false)) },
                        { Text(tr(R.string.sans), fontFamily = FontFamily.SansSerif) })
                    FilterChip(appearance.compact, { change(appearance.copy(compact = !appearance.compact)) },
                        { Text(tr(R.string.compact)) })
                    FilterChip(appearance.narrow, { change(appearance.copy(narrow = !appearance.narrow)) },
                        { Text(tr(R.string.narrow)) })
                }
            }
        },
        confirmButton = { TextButton({ open = false }) { Text(tr(R.string.close)) } },
        dismissButton = { TextButton({ change(Appearance()) }) { Text(tr(R.string.defaults)) } }
    )
}

@Composable
private fun PaletteChip(label: Int, sheet: Sheet, checked: Boolean, select: () -> Unit) {
    FilterChip(
        selected = checked,
        onClick = select,
        label = { Text(tr(label)) },
        leadingIcon = {
            Box(Modifier.size(20.dp).background(sheet.paper, CircleShape)
                .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape)
                .padding(5.dp).background(sheet.accent, CircleShape))
        }
    )
}

// Aegean shares its blue and terracotta pair with Quinio. Other pairs
// use the tonal accents of their own sheets.
private fun ColorScheme.aegeanDetails(dark: Boolean): ColorScheme {
    fun tint(day: Long, night: Long) = Color(if (dark) night else day)
    return copy(
        onPrimaryContainer = tint(0xFF14334F, 0xFFD9EEFF),
        onSecondary = tint(0xFFFAF7EF, 0xFF492219),
        secondaryContainer = tint(0xFFF9E0D9, 0xFF63362A),
        onSecondaryContainer = tint(0xFF6D291F, 0xFFFFDCD1),
        tertiary = onSurfaceVariant,
        onTertiary = tint(0xFFFFFFFF, 0xFF263B49),
        tertiaryContainer = tint(0xFFDCE7ED, 0xFF2C485A),
        onTertiaryContainer = tint(0xFF233441, 0xFFDBE9F0),
        surfaceVariant = tint(0xFFD9E4EC, 0xFF304B60),
        surfaceTint = primary,
        surfaceBright = tint(0xFFFFFBF4, 0xFF294861),
        surfaceContainerLowest = tint(0xFFFFFCF6, 0xFF0F2537),
        surfaceContainerLow = tint(0xFFF1F2ED, 0xFF17344B),
        surfaceContainerHigh = tint(0xFFDFE8ED, 0xFF23435D),
        surfaceContainerHighest = tint(0xFFD9E4EC, 0xFF304B60),
        inverseSurface = tint(0xFF173650, 0xFFFAF1E0),
        inverseOnSurface = tint(0xFFFAF7EF, 0xFF1E2B36),
        inversePrimary = tint(0xFF9AC7E8, 0xFF25578A)
    )
}
