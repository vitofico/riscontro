package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class TopicMapTest {
    private fun row(id: String, topic: String, vararg tags: String) =
        Story(id, 1, id, "2026-12-30", topic, "IT", emptyList(), tags = tags.toList())

    @Test fun additionalStoryRequiresAnIntactPathAllTheWayFromToday() {
        val (a,b,c) = listOf("a","b","c").map { row(it,"News") }
        val next = EditorialConnection("b","c","Trade","Different import rules")
        val item = EditorialItem("a",listOf("a"),EditorialConnection("a","b","Trade","Duties on two products"),next)
        val plan = EditorialEdition(a.date,listOf(item))
        val stories = listOf(c,b,a)
        val index = TopicIndex(stories,"",plan)
        assertEquals(mapOf("a" to 1),index.positions)
        assertEquals(listOf(a,b,c),index.select(MapSelection()).rows)
        assertEquals(1,index.select(MapSelection()).pages)
        assertEquals(listOf(a,b,c),index.select(editionPaths(stories,plan).last().selection()).rows)
        assertEquals(listOf(a,c),Edition(stories,Budget(0,0,0),editorial=plan).topicLinks(b).map { it.second })
        assertTrue(editionPaths(listOf(b,c),plan).isEmpty())
        assertTrue(editionPaths(listOf(a,c),plan).isEmpty())
        assertEquals(1,editionPaths(listOf(a,b,c.copy(date="2026-12-29")),plan).size)
        assertEquals(1,editionPaths(listOf(a,b,c.copy(timeline=listOf("b"))),plan).size)
        for (invalid in listOf(next.copy(to="a"),next.copy(from="a"))) {
            assertEquals(1,editionPaths(stories,plan.copy(items=listOf(item.copy(continuation=invalid)))).size)
        }
    }

    @Test fun editionOpensOneVisiblePathAndRetainsTheBroaderMap() {
        val (a,b,c,d) = listOf("a","b","c","d").map { row(it,"News") }
        val plan = EditorialEdition(a.date, listOf(EditorialItem("a",listOf("a")), EditorialItem("b",listOf("b")),
            EditorialItem("c",listOf("c"),EditorialConnection("c","d","Trade","Duties on two products"))),
            listOf(EditorialConnection("a","b","Housing","Two rent limits")))
        val index = TopicIndex(listOf(d,c,b,a),"",plan)
        val start = index.select(MapSelection())
        assertEquals(EDITION_TOPIC, start.topic)
        assertEquals(listOf(a,b), start.rows)
        val reordered = TopicIndex(listOf(d,c,b,a),"",plan.copy(items = listOf(plan.items[0],plan.items[2],plan.items[1])))
        assertEquals(mapOf("a" to 1, "b" to 2, "c" to 3), reordered.positions)
        assertTrue(start.nodes.isEmpty())
        assertEquals("Housing", start.path?.topic)
        assertEquals(2, start.pages)
        assertEquals(listOf(c,d), index.select(index.pathSelection(1)).rows)
        assertEquals(4, index.select(MapSelection("")).rows.size)
        assertEquals("Trade", TopicIndex(listOf(a,c,d),"",plan).select(MapSelection()).path?.topic)
        assertFalse(TopicIndex(listOf(a,b.copy(timeline=listOf("a")),c),"",plan).connected)
        val ep = Episode("one","step",1)
        assertFalse(TopicIndex(listOf(a.copy(episode=ep),b.copy(episode=ep)),"",plan).connected)
        val old = TopicIndex(listOf(a,b.copy(date="2026-12-29")),"2026-12-29",plan)
        assertEquals(listOf("b"), old.select(MapSelection(EDITION_TOPIC,"Housing")).rows.map { it.id })
    }

    @Test fun sameLabelsNeverJoinDisjointPairsAndBridgeEntrySurvivesReordering() {
        val stories = listOf("a","b","c","d","e").map { row(it,"Energy") }
        val edges = listOf(
            EditorialConnection("a","b","Energy","Power generation"),
            EditorialConnection("c","d","Energy","Grid projects"),
            EditorialConnection("b","e","Energy","Household bills")
        )
        val plan = EditorialEdition(stories.first().date, stories.map { EditorialItem(it.id,listOf(it.id)) }, edges)
        val index = TopicIndex(stories,"",plan)
        assertEquals(listOf("a","b"), index.select(MapSelection()).rows.map { it.id })
        val second = index.select(index.pathSelection(1))
        assertEquals(listOf("b","e"), second.rows.map { it.id })
        assertEquals("Household bills", second.path?.explanation)
        assertEquals(3, second.pages)
        assertEquals(1, second.page)
        val bridge = PairedLeads(stories.reversed(),plan).partner(stories[3])!!
        val selection = bridge.selection()
        assertEquals(listOf("c","d"), index.select(selection).rows.map { it.id })
        assertEquals("Grid projects", index.select(index.pathSelection(-1)).path?.explanation)
        assertEquals(0, index.select(index.pathSelection(3)).page)
        val refreshed = TopicIndex(stories,"",plan.copy(connections = edges.reversed()))
        assertEquals("Grid projects", refreshed.select(selection).path?.explanation)
        val missing = TopicIndex(stories.filterNot { it.id == "d" },"",plan)
        assertEquals(listOf("a","b"), missing.select(selection).rows.map { it.id })
        assertEquals(2, missing.select(selection).pages)
    }

    @Test fun repeatedEndpointsRetainDifferentTopicsButNotMirrorsOrStaleDates() {
        val a = row("a","News")
        val b = row("b","News")
        val plan = EditorialEdition(a.date, listOf("a","b").map { EditorialItem(it,listOf(it)) }, listOf(
            EditorialConnection("a","b","Transport","Bus routes"),
            EditorialConnection("b","a","Transport","The same route"),
            EditorialConnection("a","b","Weather","Winter storms")
        ))
        val index = TopicIndex(listOf(a,b),"",plan)
        assertEquals(2, index.select(MapSelection()).pages)
        assertEquals("Winter storms", index.select(index.pathSelection(1)).path?.explanation)
        val stale = TopicIndex(listOf(a,b.copy(date = "2026-12-29")),"",plan)
        assertFalse(stale.connected)
        assertTrue(stale.select(stale.pathSelection(1)).rows.isEmpty())
    }

    @Test fun cachedLabelsAloneLeaveTheEditionAndArchiveIntact() {
        val rows = listOf("a","b","c","d","e").map { row(it, "Trade") }
        val legacy = json.decodeFromString<EditorialConnection>("""{"from":"a","to":"c","topic":"Trade"}""")
        val plan = EditorialEdition(rows.first().date, listOf(
            EditorialItem("a", listOf("a")),
            EditorialItem("b", listOf("b"), EditorialConnection("b","d","Trade","  "),
                EditorialConnection("d","e","Trade","Both measures cover imports.")),
            EditorialItem("c", listOf("c"))
        ), listOf(legacy))
        assertTrue(editionPaths(rows, plan).isEmpty())
        val index = TopicIndex(rows, "", plan)
        assertEquals(mapOf("a" to 1, "b" to 2, "c" to 3), index.positions)
        assertEquals(5, index.select(MapSelection("")).rows.size)
    }

    @Test fun optionalPathsCannotPromoteMembersAndOldConnectionsDecodeWithoutExplanation() {
        val legacy = json.decodeFromString<EditorialConnection>("""{"from":"a","to":"b","topic":"Transit"}""")
        assertEquals("", legacy.explanation)
        val stories = listOf("a","b","c").map { row(it, "Transit") }
        val plan = EditorialEdition(stories.first().date, listOf(
            EditorialItem("a", listOf("a","b"), legacy.copy(explanation = "Two tram routes")),
            EditorialItem("c", listOf("c"), EditorialConnection("c", "missing", "Transit", "Two tram routes"))
        ))
        val map = TopicIndex(stories,"",plan).select(MapSelection())
        assertNull(map.path)
        assertTrue(map.rows.isEmpty())
        assertTrue(map.nodes.isEmpty())
    }

    @Test fun unconnectedEditionsAvoidRepeatingTodayAndKeepTheArchive() {
        val a = row("a","News").copy(insight = Insight("other", FactCheck("",""), edition = EditionReading(section = "Trade")))
        val b = row("b","World")
        val c = row("c","World")
        val old = row("old","Economy","Markets").copy(date = "2026-12-29")
        val plan = EditorialEdition(a.date, listOf("a","b","hidden","c").map { EditorialItem(it,listOf(it)) })
        val index = TopicIndex(listOf(old,c,b,a),"",plan)
        val start = index.select(MapSelection())
        assertFalse(index.connected)
        assertEquals(EDITION_TOPIC, start.topic)
        assertTrue(start.nodes.isEmpty())
        assertNull(start.path)
        assertEquals(listOf("a","b","c"),index.positions.keys.toList())
        assertTrue(start.rows.isEmpty())
        assertTrue(index.select(MapSelection(EDITION_TOPIC,"World")).rows.isEmpty())
        assertEquals(listOf(old), index.select(MapSelection("Markets")).rows)
        assertEquals(listOf(old), TopicIndex(listOf(a,old),old.date,plan).select(MapSelection()).rows)
        assertEquals("Economy", TopicIndex(listOf(old),"",plan).select(MapSelection()).topic)
    }

    @Test fun onlyCoTaggedStoriesEstablishConnectionsOncePerEvent() {
        val group = Episode("grid", "1", 1)
        val index = TopicIndex(listOf(
            row("a", "Energy", "Energy", "Economy", "Economy").copy(episode = group),
            row("b", "Economy", "Energy").copy(episode = group),
            row("c", "Culture").copy(episode = group),
            row("d", "Energy", "Transport")), "")
        val map = index.select(MapSelection())
        assertEquals("Energy", map.topic)
        assertEquals(listOf("Economy" to 1, "Transport" to 1), map.nodes.map { it.key to it.count })
        assertEquals(listOf("a"), index.select(MapSelection("Economy", "Energy")).rows.map { it.id })
        assertTrue(index.select(MapSelection("Culture")).nodes.isEmpty())
    }

    @Test fun dayTranslationPagingAndStaleSelections() {
        val latest = row("latest", "Energia", "Economia").copy(date = "2026-12-31", topic_key = "Energy",
            tag_keys = listOf("Economy"))
        val events = listOf(latest, row("old", "Energia", "A", "B", "C", "D", "E"))
        val index = TopicIndex(events, latest.date)
        assertEquals("Energia", index.labels["Energy"])
        assertEquals(listOf(latest), index.select(MapSelection("Energy","Economy")).rows)
        val old = TopicIndex(events, "2026-12-30")
        assertEquals(listOf("E"), old.select(MapSelection("Energia", page = 1)).nodes.map { it.key })
        val shared = old.select(MapSelection("Energia", "E", page = 1))
        assertEquals(listOf("E", "D"), shared.nodes.map { it.key })
        assertEquals(1, shared.rows.size)
        assertEquals("", old.select(MapSelection("Energy","Economy")).from)
        assertEquals("Science", TopicIndex(listOf(row("a","Science")), "").select(MapSelection()).nodes.single().label)
        assertTrue(TopicIndex(emptyList(), "").select(MapSelection()).rows.isEmpty())
    }

    @Test fun compareOnlyPublishedMembersWithTwoDistinctVisibleHeadlines() {
        val one = Source("aa","Daily","en","First title","2026-12-30",url="https://example.org/a")
        val two = one.copy(id="bb",outlet="Post",title="Second title",url="https://example.org/b")
        val a = row("a","News").copy(sources=listOf(one))
        val late = a.copy(sources=listOf(one.copy(published_at="2026-12-30T23:15:00Z")))
        assertEquals("2026-12-31",late.archiveDay(java.time.ZoneId.of("Europe/Rome")))
        assertEquals("2026-12-30",late.archiveDay(java.time.ZoneId.of("UTC")))
        val b = row("b","News").copy(sources=listOf(two))
        val c = b.copy(id="c")
        val plan = EditorialEdition(a.date,listOf(EditorialItem("a",listOf("a","b"))))
        val index = TopicIndex(listOf(c,b,a),"",plan)
        assertEquals(one to two,index.comparisons["a"])
        assertEquals(listOf(a),index.select(MapSelection()).rows)
        assertTrue(TopicIndex(listOf(c,a),"",plan).comparisons.isEmpty())
        for (excluded in listOf(two.copy(outlet="DAILY"),two.copy(title="first TITLE"),two.copy(lang="it"),
            two.copy(social=true),two.copy(local_only=true),two.copy(context_only=true),two.copy(update_only=true),
            two.copy(retrospective=true),two.copy(clipped_title=true),two.copy(url=""))) {
            assertTrue(TopicIndex(listOf(a,b.copy(sources=listOf(excluded))),"",plan).comparisons.isEmpty())
        }
        val archive = TopicIndex(listOf(a,b.copy(date="2026-12-29"),c),"").select(MapSelection(""))
        assertEquals(listOf(a.date,a.date,"2026-12-29"),archive.rows.map { it.date })
    }
}
