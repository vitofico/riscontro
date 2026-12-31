package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class TopicMapTest {
    private fun row(id: String, topic: String, vararg tags: String) =
        Story(id, 1, id, "2026-12-30", topic, "IT", emptyList(), tags = tags.toList())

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
