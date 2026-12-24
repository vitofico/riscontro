package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class ComparisonTest {
    private val lead = Claim("overview", "A sales ban", listOf("a", "b"))
    private val agreement = Claim("agreement", "Both describe a ban", listOf("b", "a"))

    @Test fun keepsSharedEvidenceAccessibleWithoutRepeatingHeadings() {
        val first = Claim("emphasis", "Privacy", listOf("b"))
        val second = Claim("emphasis", "Timing", listOf("a"))
        val sections = comparisonSections(listOf(lead, first, agreement, second))
        assertEquals(listOf("overview", "emphasis", "agreement"), sections.map { it.kind })
        assertEquals(listOf(first, second), sections[1].claims)
        assertTrue(sections.last().folded)
        assertEquals(agreement, sections.last().claims.single())
    }

    @Test fun neverFoldsConflictsAdditionalEvidenceOrMultipleFacts() {
        for (kind in listOf("correction", "uncertain", "disputed", "emphasis"))
            assertFalse(comparisonSections(listOf(lead, agreement.copy(kind = kind))).last().folded)
        assertFalse(comparisonSections(listOf(lead, agreement.copy(sources = listOf("b","c")))).last().folded)
        assertFalse(comparisonSections(listOf(lead, agreement, agreement.copy(text = "Another fact"))).last().folded)
        assertFalse(comparisonSections(listOf(agreement)).single().folded)
    }
}
