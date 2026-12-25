package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplorationTest {
    @Test fun wordCountAndCitationNumbersFollowOnlyReadableParagraphs() {
        val first = Source("a", "One", "it", "First", "2026-12-24")
        val sources = mapOf("a" to first, "b" to first.copy(id = "b", outlet = "Two"))
        val claims = listOf(
            Claim("overview", "Le strade riaprono.", listOf("b", "b")),
            Claim("context", "Una fonte manca", listOf("a", "missing")),
            Claim("context", "Parco  e\nsentieri.", listOf("a", "b")),
            Claim("context", "Non verificabile", emptyList())
        )
        assertEquals(6, articleWordCount(claims, sources))
        assertEquals(listOf("b", "a"), claims.citationOrder(sources))
        val response = Answer("id", 1, "it", "Approfondisci · 2 min", claims, article = true)
        val followUp = Answer("id", 1, "it", "Quando?", claims, previous = response.turns())
        assertTrue(followUp.turns().first().article)
        assertFalse(followUp.turns().last().article)
    }

    @Test fun rejectedTextNeverBecomesConversationHistory() {
        val fallback = Turn("Read", emptyList(), fallback = true)
        assertNull(readingOptions(null, listOf(fallback)))
        val valid = Turn("Who?", listOf(Claim("overview", "A source", listOf("r"))))
        assertEquals(readingOptions(null, listOf(valid)), readingOptions(null, listOf(valid, fallback)))
    }

    @Test fun onlyEntirelyPublicStoriesCanSupplyQuestionQuotes() {
        val report = Source("r", "Daily", "it", "Parco", "2026-03-01")
        val story = Story("id", 1, report.title, report.date, "Nature", "IT", listOf(report))
        assertTrue(story.canQuote)
        assertFalse(story.copy(sources = emptyList()).canQuote)
        for (excluded in listOf(report.copy(local_only = true), report.copy(social = true))) {
            assertFalse(story.copy(sources = listOf(excluded)).canQuote)
            assertFalse(story.copy(sources = listOf(report, excluded)).canQuote)
        }
    }

    @Test fun anglesFiltersAndCitationOrder() {
        val a = Source("a", "One", "it", "First", "2026-12-24", url = "https://example.org/a")
        val b = a.copy(id = "b", outlet = "Two", url = "javascript:alert(1)")
        val claims = listOf(Claim("overview", "2026", listOf("b", "a")), Claim("emphasis", "Parco", listOf("a")))
        assertEquals(listOf(0), matchingParagraphs(claims, "", "figures", emptySet(), "b"))
        assertEquals(listOf(1), matchingParagraphs(claims, "PARCO", "marked", setOf(1), "a"))
        assertTrue(matchingParagraphs(claims, "", "single", emptySet(), "b").isEmpty())
        val export = citedText(claims, mapOf("a" to a, "b" to b))
        assertTrue(export.startsWith("2026 [1] [2]"))
        assertTrue(export.contains("Parco [2]"))
        assertFalse(export.contains("javascript"))
        val selected = readingOptions(ArticleRequest("news","flash",sources=listOf("b")), emptyList())!!
        assertEquals("b",selected.getValue("article").jsonObject.getValue("sources").jsonArray.single().jsonPrimitive.content)
        val angles = listOf("general", "timeline", "people", "numbers", "impact", "causes", "evidence",
            "voices", "next", "glossary", "geography", "costs", "method", "rules", "updates")
        for (angle in angles) {
            val payload = readingOptions(ArticleRequest("news","short",angle), emptyList())!!
            assertEquals(angle.takeUnless { it == "general" }, payload.getValue("article").jsonObject["angle"]?.jsonPrimitive?.content)
        }
    }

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
