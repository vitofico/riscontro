package io.theficos.riscontro

import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ExplorationTest {
    @Test fun previewIsTransientAndLatePollsCannotOverrideTheFinalAnswer() {
        val id = java.util.UUID.randomUUID()
        val draft = Answer("s", 1, "it", "Read", listOf(Claim("answer", "First", listOf("a"))),
            article = true, coverage = "single")
        val final = Answer("s", 1, "it", "Read", listOf(Claim("answer", "More", listOf("a","b"))),
            article = true, coverage = "limited")
        val waiting = Screen(previewId = id)
        assertSame(waiting, waiting.showPreview(java.util.UUID.randomUUID(),draft))
        val early = waiting.showPreview(id,draft)
        assertNull(early.answer)
        val ready = early.finishReading(final)
        assertSame(draft, ready.visibleAnswer)
        assertSame(final, ready.answer)
        val opened = ready.copy(preview = null)
        assertSame(final, opened.showPreview(id,draft).visibleAnswer)
        assertNull(early.finishReading(draft).preview)
        assertNull(waiting.finishReading(final).showPreview(id,draft).preview)
    }

    @Test fun quickIsOnlySentForUnrestrictedWebFlash() {
        val flash = ArticleRequest("brief","flash",quick = true)
        assertEquals(JsonPrimitive(true), readingOptions(flash,emptyList(),true)?.get("quick"))
        assertNull(readingOptions(flash,emptyList(),false)?.get("quick"))
        for (other in listOf(ArticleRequest("brief","flash", sources=listOf("a"), quick=true),
            ArticleRequest("news","short",quick=true), ArticleRequest("brief","flash"))) {
            assertNull(readingOptions(other,emptyList(),true)?.get("quick"))
        }
    }

    @Test fun onlyExplicitlyCheckedPublicResearchContinuesOnce() = kotlinx.coroutines.runBlocking {
        val lookup = StoryResearch()
        val source = Source("a", "One", "it", "Avviso", "2026-12-24")
        val story = Story("research-public", 1, "Avviso", "2026-12-24", "Local", "IT", listOf(source))
        val checked = checkNotNull(decodeResearch(json.encodeToString(Story.serializer(), story)))
        val legacy = checkNotNull(decodeResearch(JsonObject(json.encodeToJsonElement(story).jsonObject - "insufficient").toString()))
        val calls = mutableListOf<String>()
        val read: suspend (Story) -> Unit = {
            calls.add(it.id)
            lookup.load(true) { error("Repeated tap") }
        }
        lookup.load(true, read) { checked }
        assertEquals(checked, lookup.result)
        for (result in listOf(legacy, checked.copy(insufficient = true), checked.copy(id = "primary"),
                checked.copy(sources = listOf(source, source.copy(local_only = true))),
                checked.copy(sources = listOf(source.copy(social = true))), null)) {
            lookup.load(true, read) { result }
        }
        lookup.load(false, read) { checked }
        lookup.load(true) { checked }
        assertEquals(listOf("research-public"), calls)
        assertFalse(lookup.loading)
    }

    @Test fun failedSearchNamesTheReason() = kotlinx.coroutines.runBlocking {
        val lookup = StoryResearch()
        for ((failure, message) in listOf(
            Failure(429, "rate_limited") to R.string.too_many_attempts,
            Failure(401, "session") to R.string.expired,
            java.net.UnknownHostException() to R.string.offline,
            Failure(503, "unavailable") to R.string.discover_failed,
            IllegalStateException() to R.string.discover_failed
        )) {
            lookup.load(false) { throw failure }
            assertEquals(message, lookup.message)
            assertFalse(lookup.loading)
        }
    }

    @Test fun automaticReadingRequiresSameReaderVersionAndCredit() {
        val source = Source("a", "One", "it", "Avviso", "2026-12-24", local_only = true)
        val original = Story("personal", 1, "Avviso", "2026-12-24", "Local", "IT", listOf(source))
        val edition = Edition(listOf(original), Budget(0, 1, 0), route = "low", live = true, managed = true)
        val requested = Snapshot(session = Session("https://example.org", "", "a", "", Long.MAX_VALUE),
            edition = edition, editionLanguage = "it", profile = Profile(language = "it"))
        assertTrue(requested.canReadPublic(original, requested))
        for (other in listOf(edition.copy(budget = Budget(1,1,0)), edition.copy(managed = false),
                edition.copy(events = listOf(original.copy(version = 2))), edition.copy(route = null))) {
            assertFalse(requested.copy(edition = other).canReadPublic(original, requested))
        }
        assertFalse(requested.copy(session = null).canReadPublic(original, requested))
        assertFalse(requested.copy(editionLanguage = "es").canReadPublic(original, requested))
    }

    @Test fun retainsEveryVerifiedPassageFromOneSourceInOrder() {
        val report = Source("a", "One", "it", "Avviso", "2026-12-24",
            text = "Il ponte è chiuso oggi. Riapre domani.")
        val first = EvidencePassage("a", "Il ponte è chiuso oggi.")
        val second = EvidencePassage("a", "Riapre domani.")
        val claim = Claim("context", "Chiusura di un giorno.", listOf("a"),
            listOf(first, EvidencePassage("a", "Riapre tra un mese."), second))
        assertEquals(listOf(first, second), claim.excerptsFor(report))
    }

    @Test fun contextualPassagesNeedAnExactPublicSourceAndNeverEnterHistory() {
        val result = Json.decodeFromString<Synthesis>("""{
            "claims": [], "budget":{"spent":1,"limit":5,"automatic":0}, "coverage":"single",
            "sections":[{"kind":"impact","title":"Perché conta","claims":[
                {"kind":"context","text":"Accesso chiuso.","sources":["a"],
                "passages":[{"source":"a","text":"ponte chiuso"}]}]}]}""")
        val claim = result.sections.single().claims.single()
        val source = Source("a", "One", "it", "Avviso", "2026-12-24", text = "Il ponte chiuso oggi")
        assertEquals("ponte chiuso", claim.excerptsFor(source).single().text)
        assertEquals(emptyList<EvidencePassage>(), claim.excerptsFor(source.copy(id = "b")))
        assertEquals(emptyList<EvidencePassage>(), claim.excerptsFor(source.copy(local_only = true)))
        assertEquals(emptyList<EvidencePassage>(), claim.excerptsFor(source.copy(social = true)))
        assertEquals(emptyList<EvidencePassage>(), claim.excerptsFor(source.copy(text = "Il ponte riapre oggi")))
        val turn = Answer("id", 1, "it", "Approfondisci", emptyList(), sections = result.sections,
            coverage = result.coverage, insufficient = true).turns()
        assertEquals("single", turn.single().coverage)
        assertEquals("Perché conta", turn.single().sections.single().title)
        assertNull(readingOptions(null, turn))
    }

    @Test fun citationNumbersFollowOnlyReadableParagraphs() {
        val first = Source("a", "One", "it", "First", "2026-12-24")
        val sources = mapOf("a" to first, "b" to first.copy(id = "b", outlet = "Two"))
        val claims = listOf(
            Claim("overview", "Le strade riaprono.", listOf("b", "b")),
            Claim("context", "Una fonte manca", listOf("a", "missing")),
            Claim("context", "Parco  e\nsentieri.", listOf("a", "b")),
            Claim("context", "Non verificabile", emptyList())
        )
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
