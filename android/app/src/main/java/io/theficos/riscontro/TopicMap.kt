package io.theficos.riscontro

import androidx.compose.runtime.saveable.listSaver
import kotlinx.serialization.encodeToString

internal data class MapSelection(
    val topic: String? = null, val from: String = "", val day: String = "", val page: Int = 0, val edge: String = ""
) {
    companion object {
        val saver = listSaver<MapSelection, Any>(
            save = { listOf(it.topic.orEmpty(), it.from, it.day, it.page, it.topic == null, it.edge) },
            restore = { MapSelection(if (it[4] == true) null else it[0] as String, it[1] as String, it[2] as String,
                it[3] as Int, it.getOrNull(5) as? String ?: "") }
        )
    }
}

internal data class TopicNode(val key: String, val label: String, val count: Int)
internal data class TopicMap(val topic: String, val from: String, val rows: List<Story>, val total: Int,
    val nodes: List<TopicNode>, val page: Int, val pages: Int, val path: EditionPath? = null)

internal const val EDITION_TOPIC = "@edition"

internal data class EditionPath(val a: Story, val b: Story, val topic: String, val explanation: String) {
    // The cover can display the endpoints in reverse reading order.
    val key = json.encodeToString(listOf(minOf(a.id, b.id), maxOf(a.id, b.id), topic))
    fun contains(id: String) = a.id == id || b.id == id
    fun selection(day: String = "") = MapSelection(EDITION_TOPIC, day = day, edge = key)
}

internal fun editionPaths(stories: List<Story>, plan: EditorialEdition?): List<EditionPath> {
    if (plan == null) return emptyList()
    val visible = stories.associateBy { it.id }
    val leads = plan.items.map { it.lead }.toSet()
    val members = plan.items.flatMap { it.members }.toSet()
    val direct = plan.connections.filter { it.from in leads && it.to in leads }
    val optional = plan.items.mapNotNull { item ->
        item.related?.takeIf { it.from == item.lead && it.to !in leads && it.to !in members }
    }
    return (direct + optional).mapNotNull { edge ->
        val a = visible[edge.from] ?: return@mapNotNull null
        val b = visible[edge.to] ?: return@mapNotNull null
        if (!plan.day.isNullOrBlank() && (a.date != plan.day || b.date != plan.day)) return@mapNotNull null
        if (a.id.isBlank() || b.id.isBlank() || a.id == b.id || edge.topic.isBlank() || b.id in a.timeline || a.id in b.timeline ||
            a.episode != null && a.episode.key == b.episode?.key) return@mapNotNull null
        EditionPath(a, b, edge.topic.trim(), edge.explanation.trim())
    }.distinctBy { it.key }
}

// Prefer a continuation when one exists. A page is always a single published
// link, even when the next pair is disjoint or carries the same topic.
private fun orderedPaths(paths: List<EditionPath>): List<EditionPath> = buildList {
    val pending = paths.toMutableList()
    while (pending.isNotEmpty()) {
        val previous = lastOrNull()
        val next = if (previous == null) null else
            pending.firstOrNull { it.contains(previous.b.id) } ?: pending.firstOrNull { it.contains(previous.a.id) }
        val path = next ?: pending.first()
        add(path)
        pending.remove(path)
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
            val pair = link.copy(a = first, b = last)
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
    val editionDay = plan?.day
    private val daily = day.isBlank() || day == editionDay
    private val paths = if (daily) orderedPaths(editionPaths(entries.map { it.story }, plan)) else emptyList()
    val connected = paths.isNotEmpty()
    fun pathSelection(page: Int) = if (connected) paths[Math.floorMod(page, paths.size)].selection(day)
        else MapSelection(EDITION_TOPIC, day = day)
    // Keep numbers tied to the published reading order as stories are read.
    private val order = plan?.let {
        val visible = entries.filter { it.story.date == editionDay }.associate { it.story.id to it.story }
        PairedLeads(it.items.mapNotNull { item -> visible[item.lead] }.distinctBy { story -> story.id }, it).visible
    }.orEmpty()
    val hasEdition = daily && order.isNotEmpty()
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
            if (!connected) return TopicMap(EDITION_TOPIC, "", order, order.size, emptyList(), 0, 1)
            val page = paths.indexOfFirst { it.key == selection.edge }.coerceAtLeast(0)
            val path = paths[page]
            return TopicMap(EDITION_TOPIC, "", listOf(path.a, path.b), 2, emptyList(), page, paths.size, path)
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
