package io.theficos.riscontro

import androidx.compose.runtime.saveable.listSaver

internal data class MapSelection(val topic: String? = null, val from: String = "", val day: String = "", val page: Int = 0) {
    companion object {
        val saver = listSaver<MapSelection, Any>(
            save = { listOf(it.topic.orEmpty(), it.from, it.day, it.page, it.topic == null) },
            restore = { MapSelection(if (it[4] == true) null else it[0] as String, it[1] as String, it[2] as String, it[3] as Int) }
        )
    }
}

internal data class TopicNode(val key: String, val label: String, val count: Int)
internal data class TopicMap(val topic: String, val from: String, val rows: List<Story>, val total: Int,
    val nodes: List<TopicNode>, val page: Int, val pages: Int)

internal class TopicIndex(stories: List<Story>, requestedDay: String) {
    val days = stories.map { it.date }.filter(String::isNotBlank).distinct().sortedDescending()
    val day = requestedDay.takeIf { it in days }.orEmpty()
    val labels = mutableMapOf<String, String>()
    private data class Entry(val story: Story, val keys: Set<String>, val time: Long, val event: String)
    private val entries = stories.filter { day.isBlank() || it.date == day }.map { story ->
        val keys = mutableSetOf<String>()
        fun add(id: String?, value: String?) {
            val key = id.orEmpty().trim().ifEmpty { value.orEmpty().trim() }
            if (key.isEmpty()) return
            keys.add(key)
            if (key !in labels || !value.isNullOrBlank()) labels[key] = value.orEmpty().trim().ifEmpty { key }
        }
        add(story.topic_key, story.topic)
        repeat(maxOf(story.tag_keys.size, story.tags.size)) { add(story.tag_keys.getOrNull(it), story.tags.getOrNull(it)) }
        val event = story.episode?.key?.takeIf(String::isNotEmpty)?.let { "e:$it" } ?: "s:${story.id}"
        Entry(story, keys, story.developmentTime(), event)
    }.sortedWith(compareByDescending<Entry> { it.time }.thenBy { it.story.id })
    private val start = run {
        val linked = mutableMapOf<String, MutableSet<String>>()
        for (entry in entries) if (entry.keys.size > 1) for (key in entry.keys)
            linked.getOrPut(key) { mutableSetOf() }.add(entry.event)
        linked.keys.sorted().maxByOrNull { linked.getValue(it).size }.orEmpty()
    }

    // Only the same report can establish an edge. Then count each event once.
    fun select(selection: MapSelection): TopicMap {
        val topic = selection.topic?.takeIf { it.isEmpty() || it in labels } ?: start
        val all = mutableMapOf<String, Story>()
        val peers = mutableMapOf<String, MutableMap<String, Story>>()
        for (entry in entries) {
            if (topic.isNotEmpty() && topic !in entry.keys) continue
            all.putIfAbsent(entry.event, entry.story)
            for (key in entry.keys) if (key != topic)
                peers.getOrPut(key) { mutableMapOf() }.putIfAbsent(entry.event, entry.story)
        }
        val from = selection.from.takeIf { topic.isNotEmpty() && it in peers }.orEmpty()
        val nodes = peers.map { (key, rows) -> TopicNode(key, labels.getValue(key), rows.size) }
            .sortedWith(compareByDescending<TopicNode> { it.count }.thenBy { it.key })
        // Keep the way back in the same position while paging through other topics.
        val (back, others) = nodes.partition { it.key == from }
        val size = 4 - back.size
        val pages = maxOf(1, (others.size + size - 1) / size)
        val page = selection.page % pages
        val visible = back + others.drop(page * size).take(size)
        return TopicMap(topic, from, (peers[from] ?: all).values.toList(), all.size, visible, page, pages)
    }
}
