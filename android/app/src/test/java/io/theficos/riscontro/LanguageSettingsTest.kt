package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class LanguageSettingsTest {
    @Test fun devicePreferencesTakeFirstSupportedLanguageAndFallBackToEnglish() {
        assertEquals("en", systemLanguage(emptyList()))
        assertEquals("en", systemLanguage(listOf("ja", "pt")))
        assertEquals("fr", systemLanguage(listOf("ja", "fr-CA", "it")))
        assertEquals("de", systemLanguage(listOf("de", "fr")))
        assertEquals(setOf("fr", "en", "es", "de", "it"), languages.toSet())
    }

    @Test fun explicitChoiceAndSystemModeRoundTripWithoutDroppingOtherPendingEdits() {
        val sys = Snapshot().withSystemLanguage("de")
        val edited = sys.edit(Edit("language", "fr")).edit(Edit("saved", "news", true))
        assertEquals(false, edited.followSystem)
        assertEquals("fr", edited.profile.language)
        val restored = json.decodeFromString<Snapshot>(json.encodeToString(Snapshot.serializer(), edited))
        val current = restored.withSystemLanguage("it")
        assertEquals(true, current.followSystem)
        assertEquals("it", current.profile.language)
        assertEquals(listOf(Edit("saved", "news", true)), current.edits)
        assertNull(json.decodeFromString<Snapshot>("{}").followSystem)
    }

    @Test fun localizedHeadlineUsesSpokenDisplayLanguageWithoutReplacingEvidence() {
        val original = Source("r", "Daily", "es", "Título", "2026-03-07", text = "Texto original")
        val story = Story("id", 1, "Titel", original.date, "Wirtschaft", "ES",
            listOf(original.copy(social = true), original), display_lang = "de")
        assertEquals("de", narration(listOf(story), "fr").single().language)
        assertEquals("es", story.copy(display_lang = null).readingLanguage("fr", true))
        assertEquals(original, story.originalExcerpt())
        assertNull(story.copy(summary = "Zusammenfassung").originalExcerpt())
        val overview = story.copy(claims = listOf(Claim("overview", "Résumé", listOf("r"))))
        assertTrue(narration(listOf(overview), "fr").single().text.startsWith("Résumé généré"))
        assertTrue(narration(listOf(overview), "de").single().text.startsWith("KI-generierte"))
    }

    @Test fun settingsAllowOnlyValidWholeNumbers() {
        assertTrue(validSettingNumber("0", 100))
        assertTrue(validSettingNumber("1000", 1000))
        listOf("", " ", "-1", "+1", "1.5", "101", "1e2", "999999999999").forEach {
            assertFalse(validSettingNumber(it, 100))
        }
    }

    @Test fun chosenLanguageKeepsThePhoneRegion() {
        val device = listOf("it-IT", "en-GB", "de-CH").map(java.util.Locale::forLanguageTag)
        assertEquals("en-GB", regionalLocale("en", device).toLanguageTag())
        assertEquals("de-CH", regionalLocale("de", device).toLanguageTag())
        assertEquals("fr", regionalLocale("fr", device).toLanguageTag())
    }
}
