package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class VerificationTest {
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
}
