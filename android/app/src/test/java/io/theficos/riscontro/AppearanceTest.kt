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

    @Test fun textPresetsMatchReadingFieldsOnly() {
        val start = Appearance(day = Day.RIVIERA, night = Night.AEGEAN, mode = Mode.OLED)
        for (preset in TextPreset.entries) {
            val changed = start.withTextOf(preset.settings)
            assertEquals(preset, changed.preset())
            assertNull(changed.copy(size = 23).preset())
            assertEquals(start, changed.withTextOf(Appearance()))
            assertEquals(preset.settings, Appearance().withTextOf(changed))
        }
    }

    @Test fun boundedHistoryCanBranchRevertAndRestart() {
        val first = AppearanceSession(Appearance())
        val second = first.edit(first.start.aegeanPair())
        val undone = second.undo()
        assertEquals(first, first.undo())
        assertEquals(second, second.redo())
        assertEquals(first.start, undone.current)
        assertEquals(undone, undone.edit(first.start))
        assertEquals(second, undone.redo())
        val third = undone.edit(TextPreset.SCAN.settings)
        assertTrue(third.future.isEmpty())
        assertEquals(third.current, third.edit(third.start).undo().current)
        assertTrue(AppearanceSession(third.current).past.isEmpty())
        var state = first
        repeat(80) { state = state.edit(if (it % 2 == 0) second.current else first.current) }
        assertEquals(32, state.past.size)
        assertEquals(first.start, state.start)
    }
}
