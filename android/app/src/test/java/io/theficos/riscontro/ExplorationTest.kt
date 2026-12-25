package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplorationTest {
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
