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

internal const val EDITION_TOPIC = "@edition"

internal data class EditionPath(val a: Story, val b: Story, val topic: String)

internal fun editionPaths(stories: List<Story>, plan: EditorialEdition?): List<EditionPath> {
    if (plan == null) return emptyList()
    val visible = stories.associateBy { it.id }
    val leads = plan.items.map { it.lead }.toSet()
    val direct = plan.connections.filter { it.from in leads && it.to in leads }
    val optional = plan.items.mapNotNull { item ->
        item.related?.takeIf { it.from == item.lead && it.to !in leads }
    }
    return (direct + optional).mapNotNull { edge ->
        val a = visible[edge.from] ?: return@mapNotNull null
        val b = visible[edge.to] ?: return@mapNotNull null
        if (a.id == b.id || edge.topic.isBlank() || b.id in a.timeline || a.id in b.timeline ||
            a.episode != null && a.episode.key == b.episode?.key) return@mapNotNull null
        EditionPath(a, b, edge.topic)
    }
}

internal class PairedLeads(selected: List<Story>, editorial: EditorialEdition?, remainingIds: Set<String>? = null) {
    // Pair only visible leads in the same completion group. A related
    // article outside Today can be opened from the story, never promoted.
    private val links = editionPaths(selected, editorial)
    private val partners = mutableMapOf<String, EditionPath>()
    val visible = buildList<Story> {
        val pending = selected.toMutableList()
        while (pending.isNotEmpty()) {
            val first = pending.removeAt(0)
            add(first)
            val index = pending.indexOfFirst { other ->
                (remainingIds?.contains(first.id) == remainingIds?.contains(other.id)) &&
                    links.any { (a,b,_) -> a == first && b == other || b == first && a == other }
            }
            if (index < 0) continue
            val last = pending.removeAt(index)
            val link = links.first { (a,b,_) -> a == first && b == last || b == first && a == last }
            val pair = EditionPath(first,last,link.topic)
            partners[first.id] = pair
            partners[last.id] = pair
            add(last)
        }
    }

    fun partner(story: Story) = partners[story.id]
}

internal class TopicIndex(stories: List<Story>, requestedDay: String, plan: EditorialEdition? = null) {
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
    private val paths = editionPaths(entries.map { it.story }, plan).groupBy { it.topic }.mapValues { (_, edges) ->
        edges.flatMap { listOf(it.a, it.b) }.distinctBy { it.id }
    }
    val connected = paths.isNotEmpty()
    // Keep numbers tied to the published reading order as stories are read.
    private val order = plan?.let {
        val visible = entries.associate { it.story.id to it.story }
        PairedLeads(it.items.mapNotNull { item -> visible[item.lead] }.distinctBy { story -> story.id }, it).visible
    }.orEmpty()
    // Section filters keep an unconnected edition local to its visible
    // leads. Never turn a shared section into an editorial path.
    private val groups = if (connected || plan == null || (day.isNotBlank() && day != plan.day)) paths else {
        order.filter { it.date == plan.day }
            .groupBy { it.insight?.edition?.section.orEmpty().trim().ifEmpty { it.topic.trim() } }
            .filterKeys { it.isNotBlank() }
    }
    val hasEdition = groups.isNotEmpty()
    val editionDay = plan?.day
    val positions = order.mapIndexed { i,story -> story.id to i+1 }.toMap()
    private val start = run {
        val linked = mutableMapOf<String, MutableSet<String>>()
        for (entry in entries) if (entry.keys.size > 1) for (key in entry.keys)
            linked.getOrPut(key) { mutableSetOf() }.add(entry.event)
        linked.keys.sorted().maxByOrNull { linked.getValue(it).size }.orEmpty()
    }

    // Only the same report can establish an edge. Then count each event once.
    fun select(selection: MapSelection): TopicMap {
        if (hasEdition && (selection.topic == null || selection.topic == EDITION_TOPIC)) {
            val pages = (groups.size + 3) / 4
            val page = selection.page % pages
            val nodes = groups.entries.drop(page * 4).take(4).map { (key, rows) -> TopicNode(key, key, rows.size) }
            val from = nodes.find { it.key == selection.from }?.key ?: nodes.first().key
            val rows = groups.getValue(from)
            return TopicMap(EDITION_TOPIC, from, rows, rows.size, nodes, page, pages)
        }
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
