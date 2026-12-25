package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class ReportsTest {
    private val source = Source("original", "Diario", "es", "El nuevo parque", "2026-03-21", text = "Extracto")
    private val reports = listOf(
        source.copy(id = "unknown", date = "", lang = "de"),
        source,
        source.copy(id = "new", text = " ", published_at = "2026-03-21T13:00:00Z"),
        source.copy(id = "post", social = true)
    )

    @Test fun sortPreservesSourceIdentityAndKeepsPostsSeparate() {
        assertEquals(listOf("new", "original", "unknown"),
            ReportFilter(newest = true).matching(reports).map { it.id })
        assertEquals(reports.take(3), ReportFilter().matching(reports))
    }

    @Test fun combineLanguageTextAndExtracts() {
        for (query in listOf(" DIARIO ", "PARQUE")) {
            assertEquals(listOf(source), ReportFilter(query, "es", only = true).matching(reports))
        }
        assertTrue(ReportFilter("unknown").matching(reports).isEmpty())
    }
}
