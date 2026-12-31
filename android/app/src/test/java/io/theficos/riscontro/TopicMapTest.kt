package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class TopicMapTest {
    private fun row(id: String, topic: String, vararg tags: String) =
        Story(id, 1, id, "2026-12-30", topic, "IT", emptyList(), tags = tags.toList())

    @Test fun editionOpensOneVisiblePathAndRetainsTheBroaderMap() {
        val (a,b,c,d) = listOf("a","b","c","d").map { row(it,"News") }
        val plan = EditorialEdition(a.date, listOf(EditorialItem("a",listOf("a")), EditorialItem("b",listOf("b")),
            EditorialItem("c",listOf("c"),EditorialConnection("c","d","Trade"))),
            listOf(EditorialConnection("a","b","Housing")))
        val index = TopicIndex(listOf(d,c,b,a),"",plan)
        val start = index.select(MapSelection())
        assertEquals(EDITION_TOPIC, start.topic)
        assertEquals(listOf(a,b), start.rows)
        assertEquals(listOf("Housing","Trade"), start.nodes.map { it.key })
        assertEquals(listOf(c,d), index.select(MapSelection(EDITION_TOPIC,"Trade")).rows)
        assertEquals(4, index.select(MapSelection("")).rows.size)
        assertEquals("Trade", TopicIndex(listOf(a,c,d),"",plan).select(MapSelection()).from)
        assertFalse(TopicIndex(listOf(a,b.copy(timeline=listOf("a")),c),"",plan).hasEdition)
        val ep = Episode("one","step",1)
        assertFalse(TopicIndex(listOf(a.copy(episode=ep),b.copy(episode=ep)),"",plan).hasEdition)
        val old = TopicIndex(listOf(a,b.copy(date="2026-12-29")),"2026-12-29",plan)
        assertEquals(listOf("b"), old.select(MapSelection(EDITION_TOPIC,"Housing")).rows.map { it.id })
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
}
