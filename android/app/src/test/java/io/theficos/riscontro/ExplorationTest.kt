package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplorationTest {
    @Test fun postsAndWireCopiesNeverRaiseTheEvidenceLevel() {
        val a=Source("a","A","it","Eclissi","2026-12-24",origin="Agence")
        val b=a.copy(id="b",outlet="B")
        val leads=listOf(a.copy(id="p",social=true,origin="Social"),a.copy(id="d",primary=true,origin="Agency"))
        val story=Story("s",1,"Eclissi","2026-12-24","Natura","IT",listOf(a,b)+leads)
        assertEquals(R.string.signal_single,story.signal())
        val independent=story.copy(sources=listOf(a,b.copy(origin="Desk B")))
        assertEquals(R.string.signal_multiple,independent.signal())
        val agreement=Claim("agreement","Fact",listOf("a","b"))
        assertEquals(R.string.signal_agreement,independent.copy(claims=listOf(agreement)).signal())
        assertEquals(R.string.signal_conflict,independent.copy(claims=listOf(agreement,agreement.copy(kind="disputed"))).signal())
    }

    @Test fun preferencesAreByTopicBoundedAndPaused() {
        val story = Story("id",1,"A","2026-01-01","Tech","IT",emptyList())
        val plain = ArticleRequest("plain","flash")
        val tech = ArticleRequest("technical","long")
        var state=Snapshot()
        for (request in listOf(tech,plain,tech)) state=state.learnStyle(story,request)
        assertEquals("technical",state.learnedStyle(story)?.style)
        assertNull(state.learnedStyle(story.copy(topic="Nature")))
        state=state.learnStyle(story,plain)
        assertEquals("flash",state.learnedStyle(story)?.depth)
        val paused=state.copy(profile=Profile(paused=true))
        assertSame(paused,paused.learnStyle(story,tech))
        assertNull(paused.learnedStyle(story))
        repeat(6) { state=state.learnStyle(story,plain) }
        assertEquals(5,state.readingChoices.getValue("Tech").size)
        assertEquals(true, readingOptions(null,emptyList(),true)!!["web"]!!.jsonPrimitive.boolean)
    }

    @Test fun onlyRecentTextIsSentAndArticlesStartFresh() {
        val turns = (1..5).map { Turn("Question $it", listOf(Claim("answer", "🌿".repeat(500), listOf("private-id")))) }
        val payload = readingOptions(null, turns)!!
        val history = payload.getValue("history").jsonArray
        assertEquals(3, history.size)
        assertEquals("Question 3", history.first().jsonObject["question"]!!.jsonPrimitive.content)
        assertEquals("🌿".repeat(440), history.last().jsonObject["answer"]!!.jsonPrimitive.content)
        assertFalse(payload.toString().contains("private-id"))
        assertNull(readingOptions(null, emptyList()))
        val article = readingOptions(ArticleRequest("technical", "long"), turns)!!
        assertFalse(article.containsKey("history"))
        assertEquals("long", article["article"]!!.jsonObject["depth"]!!.jsonPrimitive.content)
    }
}
