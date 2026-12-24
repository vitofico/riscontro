package io.theficos.riscontro

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.*
import org.junit.Test

class AppearanceTest {
    @Test fun modeFollowsDeviceAndExplicitPreferencesWin() {
        val base = Appearance()
        assertEquals(Day.EDICOLA.sheet.paper, base.colors(false).surface)
        assertEquals(Night.VESPRO.sheet.paper, base.colors(true).surface)
        val alternate = base.copy(day = Day.RIVIERA, night = Night.FONDALE)
        assertEquals(Day.RIVIERA.sheet.paper, alternate.copy(mode = Mode.LIGHT).colors(true).surface)
        assertEquals(Night.FONDALE.sheet.paper, alternate.copy(mode = Mode.DARK).colors(false).surface)
        assertEquals(Color.Black, alternate.copy(mode = Mode.OLED).colors(false).surface)
    }

    @Test fun aegeanIncludesBothTerracottaAccents() {
        val both = Appearance(mode = Mode.OLED, size = 21, compact = true).aegeanPair()
        assertEquals(Mode.SYSTEM, both.mode)
        assertEquals(21, both.size)
        assertTrue(both.compact)
        assertEquals(Color(0xFFFAF7EF), both.colors(false).surface)
        assertEquals(Color(0xFF132D42), both.colors(true).surface)
        assertEquals(Color(0xFFA43F33), both.colors(false).secondary)
        assertEquals(Color(0xFFF2A38E), both.colors(true).secondary)
    }

    @Test fun coreTextContrast() {
        fun ratio(a: Color, b: Color): Float {
            val x = a.luminance()
            val y = b.luminance()
            return (maxOf(x, y) + 0.05f) / (minOf(x, y) + 0.05f)
        }
        for (day in Day.entries) for (night in Night.entries) for (mode in Mode.entries) {
            val colors = Appearance(day, night, mode).colors(false)
            with(colors) {
                for (text in listOf(onSurface, primary, secondary, onSurfaceVariant)) {
                    assertTrue("$day $night $mode $text", ratio(text, surface) >= 4.5f)
                }
                assertTrue(ratio(onPrimary, primary) >= 4.5f)
                assertTrue(ratio(onSecondaryContainer, secondaryContainer) >= 4.5f)
            }
        }
    }
}
