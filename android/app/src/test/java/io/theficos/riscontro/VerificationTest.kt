package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class VerificationTest {
    @Test fun shieldPreservesTheEvidenceGapWithoutPromotingUnavailableProof() {
        val check = FactCheck("unknown", "Claim", revision = 2, gap = "partial")
        assertEquals(R.string.desk_gap_partial, check.gapId(null, null))
        assertEquals(R.string.desk_gap_figure, check.copy(gap = "figure").gapId(null, null))
        assertEquals(R.string.desk_unrated, check.copy(gap = "").gapId(null, null))
        assertEquals(R.string.desk_unrated, check.copy(status = "scored").gapId(null, null))
        val report = Source("r", "Daily", "en", "Report", "2026-01-01", url = "https://example.org/r", text = "Excerpt")
        val missing = check.copy(gap = "missing", excerpt = CheckExcerpt("r", "Excerpt", "Same publisher"))
        assertEquals(R.string.desk_gap_missing, missing.gapId(null, null))
        assertEquals(R.string.desk_gap_partial, missing.gapId(null, missing.visibleExcerpt(sequenceOf(report))))
        assertEquals(R.string.desk_difference, check.gapId(report, null))
        assertFalse(report.copy(text = " Report ").hasExcerpt())
        assertFalse(report.copy(local_only = true).hasOriginalLink())
        assertFalse(report.copy(social = true).hasOriginalLink())
        assertFalse(report.copy(context_only = true).hasOriginalLink())
        assertFalse(report.copy(url = "").hasOriginalLink())
    }

    @Test fun documentHasNoScoreAndRemainsLinkedAfterCaching() {
        val raw="""{"kind":"overview","text":"Decisione","sources":["doc"],"verification":{"status":"documented","fact":"Decisione","proofs":[{"source":"doc","passage":"Atto","basis":"document"}],"revision":1}}"""
        val claim = json.decodeFromString<Claim>(raw)
        val saved = json.decodeFromString<Claim>(json.encodeToString(Claim.serializer(), claim))
        val check = requireNotNull(saved.verification)
        assertNull(check.level)
        assertEquals(R.string.verify_documented, check.labelId())
        assertEquals("doc",check.proofs.single().source)
        assertNull(json.decodeFromString<Claim>("""{"kind":"answer","text":"old","sources":[]}""").verification)
    }
    @Test fun invalidScoresAreNeverPresentedAsStrongEvidence() {
        assertEquals(R.string.verify_unknown,FactCheck("scored","fact",5).labelId())
        assertEquals(R.string.verify_three,FactCheck("scored","fact",3).labelId())
        assertEquals(R.string.verify_conflict,FactCheck("conflict","fact",4).labelId())
    }

    @Test fun checkTimeFollowsTheReader() {
        val shown = localTime("2026-12-29T07:15:00Z", java.util.Locale.ITALY, java.time.ZoneId.of("Europe/Rome"))!!
        assertTrue(shown, shown.contains("8:15") && shown.contains("29") && shown.contains("dic"))
        assertNull(localTime("2026-12-29", java.util.Locale.ITALY, java.time.ZoneId.of("Europe/Rome")))
        assertNull(localTime("", java.util.Locale.ITALY, java.time.ZoneId.of("Europe/Rome")))
    }
}
