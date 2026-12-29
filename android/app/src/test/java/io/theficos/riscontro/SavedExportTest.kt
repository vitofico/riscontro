package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class SavedExportTest {
    private val source = Source("r", "El País", "es", "Report", "2026-01-01")
    private val a = Story("a", 2, "Más casas", source.date, "Housing", "ES", listOf(source), aliases = listOf("old"))
    private val b = a.copy(id = "b", aliases = emptyList(), title = "Other")
    private val user = Session("https://example.test", "mock", "id", "user", 100)
    private val snapshot = Snapshot(session = user, profile = Profile(saved = listOf("old", "b")),
        edition = Edition(listOf(a), Budget(0, 0, 0)), archived = listOf(b), exportedVersions = mapOf("old" to 1, "b" to 2))

    @Test fun staleSelectionAndLanguageAreRechecked() {
        val request = ExportRequest(user, mapOf("a" to 2, "b" to 2), "es")
        assertEquals(setOf("b"), snapshot.copy(archived = listOf(b.copy(version = 3))).staleExports(request))
        assertNull(snapshot.copy(editionLanguage = "it").resolveExport(request))
        assertNull(snapshot.copy(profile = snapshot.profile.copy(language = "it")).resolveExport(request))
    }

    @Test fun suggestedNameCarriesTheDay() =
        assertEquals("riscontro-2026-03-07.html", exportName(java.time.LocalDate.of(2026, 3, 7)))

    @Test fun finalizationFailureDoesNotReachRecording() {
        val output = object : java.io.ByteArrayOutputStream() {
            override fun close() { throw java.io.IOException("storage full") }
        }
        var state = snapshot
        assertThrows(java.io.IOException::class.java) {
            writeExport(output, "example")
            state = snapshot.copy(exportedVersions = snapshot.recordExport(listOf(a)))
        }
        assertEquals(snapshot, state)
    }

    @Test fun selectionAndHistory() {
        assertEquals(listOf(a), exportMatches(listOf(b, a), "pais mas"))
        assertTrue(a.needsExport(snapshot.exportedVersions))
        val history = snapshot.recordExport(listOf(a))
        assertEquals(mapOf("old" to 2, "b" to 2), history)
        assertFalse(a.needsExport(history))
        assertFalse(b.needsExport(history))
    }

    @Test fun onlyExportUnchangedSavesForSameSessionInSelectedOrder() {
        val request = ExportRequest(user, linkedMapOf("b" to 2, "a" to 2), "es")
        assertEquals(listOf(b, a), snapshot.resolveExport(request))
        assertNull(snapshot.copy(session = user.copy(id = "another")).resolveExport(request))
        assertNull(snapshot.copy(profile = Profile()).resolveExport(request))
        assertNull(snapshot.copy(archived = listOf(b.copy(version = 3))).resolveExport(request))
        assertNull(snapshot.resolveExport(ExportRequest(user, emptyMap(), "es")))
    }
}
