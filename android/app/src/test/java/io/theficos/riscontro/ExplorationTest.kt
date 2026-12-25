package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplorationTest {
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
