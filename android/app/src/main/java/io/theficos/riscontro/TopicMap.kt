package io.theficos.riscontro

import androidx.compose.runtime.saveable.listSaver
import kotlinx.serialization.encodeToString
import java.time.Instant
import java.time.ZoneId

internal data class MapSelection(
    val topic: String? = null, val from: String = "", val day: String = "", val page: Int = 0, val edge: String = "",
    val trail: List<String> = emptyList(), val inspect: String = "", val archive: Boolean = false, val evidenceOpen: Boolean = false
) {
    companion object {
        val saver = listSaver<MapSelection, Any>(
            save = { listOf(it.topic.orEmpty(), it.from, it.day, it.page, it.topic == null, it.edge, it.inspect, it.archive, it.evidenceOpen) + it.trail },
            restore = { MapSelection(if (it[4] == true) null else it[0] as String, it[1] as String, it[2] as String,
                it[3] as Int, it.getOrNull(5) as? String ?: "", it.drop(8).filterIsInstance<String>(),
                it.getOrNull(6) as? String ?: "", it.getOrNull(7) == true, it.getOrNull(8) == true) }
        )
    }
}

internal data class TopicNode(val key: String, val label: String, val count: Int)
internal data class TopicMap(val topic: String, val from: String, val rows: List<Story>, val total: Int,
    val nodes: List<TopicNode>, val page: Int, val pages: Int, val path: EditionPath? = null)

internal const val EVENT_TOPIC = "@events"
internal data class EventRoot(val key: String, val lead: Story, val members: List<Story>)
internal const val EDITION_TOPIC = "@edition"

internal data class EditionPath(val a: Story, val b: Story, val topic: String, val explanation: String,
    val continuation: EditionPath? = null, val fromSource: String = "", val toSource: String = "") {
    // The cover can display the endpoints in reverse reading order.
    val key = json.encodeToString(listOf(minOf(a.id, b.id), maxOf(a.id, b.id), topic))
    fun contains(id: String) = a.id == id || b.id == id
    fun selection(day: String = "") = MapSelection(EDITION_TOPIC, day = day, edge = key)
}

private fun editionTrails(stories: List<Story>, plan: EditorialEdition?): List<EditionPath> {
    if (plan == null) return emptyList()
    val visible = stories.associateBy { it.id }
    val leads = plan.items.map { it.lead }.toSet()
    val members = plan.items.flatMap { it.members }.toSet()
    val direct = plan.connections.filter { it.from in leads && it.to in leads }
    fun outside(id: String) = id !in leads && id !in members
    fun resolve(edge: EditorialConnection): EditionPath? {
        // Old cached editions have labels but no evidence for a connection.
        // Keep the reports available without turning a tag into a path.
        if (edge.explanation.isBlank()) return null
        val a = visible[edge.from] ?: return null
        val b = visible[edge.to] ?: return null
        if (!plan.day.isNullOrBlank() && (a.date != plan.day || b.date != plan.day)) return null
        if (a.id.isBlank() || b.id.isBlank() || a.id == b.id || edge.topic.isBlank() || b.id in a.timeline || a.id in b.timeline ||
            a.episode != null && a.episode.key == b.episode?.key) return null
        return EditionPath(a, b, edge.topic.trim(), edge.explanation.trim(),
            fromSource = edge.from_source, toSource = edge.to_source)
    }
    val paths = direct.mapNotNullTo(mutableListOf(), ::resolve)
    for (item in plan.items) {
        val first = item.related?.takeIf { it.from == item.lead && outside(it.to) }?.let(::resolve) ?: continue
        // Only an explicit continuation can extend the line on screen.
        val next = item.continuation?.takeIf {
            it.from == first.b.id && it.topic == first.topic && outside(it.to)
        }?.let(::resolve)
        paths.add(first.copy(continuation = next))
    }
    return paths.distinctBy { it.key }
}

// Readers link only to immediate neighbors. Never skip the middle event.
internal fun editionPaths(stories: List<Story>, plan: EditorialEdition?) =
    editionTrails(stories,plan).flatMap { listOfNotNull(it, it.continuation) }

// Keep distinct paths separate even when their topics match.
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
    val visible = if (links.isEmpty()) selected else buildList<Story> {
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

// Only compare original headlines from different outlets in the published
// group. No episode, translation or shared tag can add a report here.
private fun headlinePair(story: Story, members: List<String>, visible: Map<String, Story>): Pair<Source, Source>? {
    fun usable(s: Source) = !s.social && !s.local_only && !s.context_only && !s.retrospective &&
        !s.update_only && !s.clipped_title && s.lang.isNotBlank() && s.outlet.isNotBlank() &&
        s.title.isNotBlank() && s.url.isNotBlank()
    val first = story.sources.firstOrNull(::usable) ?: return null
    val second = (listOf(story.id) + members).distinct().asSequence()
        .flatMap { visible[it]?.sources.orEmpty() }
        .firstOrNull { usable(it) && it.id != first.id && it.lang == first.lang &&
            !it.outlet.trim().equals(first.outlet.trim(), ignoreCase = true) &&
            !it.title.trim().equals(first.title.trim(), ignoreCase = true) } ?: return null
    return first to second
}

// Match the adjacent local time, including publications either side of midnight.
internal fun Story.archiveDay(zone: ZoneId = ZoneId.systemDefault()): String {
    val time = developmentTime()
    return if (time == Long.MIN_VALUE) date else Instant.ofEpochMilli(time).atZone(zone).toLocalDate().toString()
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
    private val paths = if (daily) orderedPaths(editionTrails(entries.map { it.story }, plan)) else emptyList()
    val connected = paths.isNotEmpty()
    fun pathSelection(page: Int) = if (connected) paths[Math.floorMod(page, paths.size)].selection(day)
        else MapSelection(EDITION_TOPIC, day = day)
    // Keep numbers tied to the published reading order as stories are read.
    private val visible = entries.filter { it.story.date == editionDay }.associate { it.story.id to it.story }
    private val order = plan?.let {
        PairedLeads(it.items.mapNotNull { item -> visible[item.lead] }.distinctBy { story -> story.id }, it).visible
    }.orEmpty()
    val hasEdition = daily && order.isNotEmpty()
    val comparisons = if (connected) emptyMap() else plan?.items.orEmpty().mapNotNull { item ->
        val lead = visible[item.lead] ?: return@mapNotNull null
        headlinePair(lead, item.members, visible)?.let { lead.id to it }
    }.toMap()
    val positions = order.mapIndexed { i,story -> story.id to i+1 }.toMap()
    // A topic match is never event membership. Use only visible entries,
    // with an explicit episode taking precedence over editorial grouping.
    private val grouped = run {
        val owners = mutableMapOf<String,String>()
        for (lead in order) {
            val key = lead.episode?.key?.takeIf { it.isNotBlank() }?.let { "e:$it" } ?: "s:${lead.id}"
            plan?.items?.firstOrNull { it.lead == lead.id }?.members?.forEach { owners[it] = key }
        }
        entries.filter { it.story.sources.any { s -> s.visibleReport() } }.groupBy {
            if (it.story.episode?.key.isNullOrBlank()) owners[it.story.id] ?: it.event else it.event
        }.map { (key, rows) ->
            val members = rows.map { it.story }
            val lead = members.firstOrNull { it.id in positions } ?: members.lastOrNull { it.episode?.rank == 2 } ?: members.first()
            EventRoot(key, lead, members)
        }.sortedBy { root ->
            val multiple = root.members.size > 1 || root.lead.sources.count { it.visibleReport() } > 1
            positions[root.lead.id] ?: (order.size + if (multiple) 1 else 2)
        }
    }
    val network = eventNetwork(grouped, paths)
    val roots = grouped.sortedByDescending { network.getValue(it.key).isNotEmpty() }
    // Link a card only when the cited report belongs to this exact story.
    val byStory by lazy {
        buildMap<String, List<EventEdge>> {
            for (links in network.values) putAll(links.filter { it.kind.isNotBlank() }.groupBy { it.here.story.id })
        }
    }

    fun timeline(story: Story, link: EventEdge): MapSelection {
        val root = roots.first { it.members.any { member -> member.id == story.id } }
        return MapSelection(EVENT_TOPIC, edge = root.key, inspect = link.key)
    }

    fun connection(pair: EditionPath, origin: String): MapSelection? {
        val root = roots.find { it.members.any { story -> story.id == origin } } ?: return null
        val edge = network.getValue(root.key).find {
            it.topic == pair.topic && it.here.story.id == origin && pair.contains(it.there.story.id)
        } ?: return null
        return MapSelection(EVENT_TOPIC, edge = root.key, inspect = edge.key, evidenceOpen = true)
    }

    val start = run {
        val linked = mutableMapOf<String, MutableSet<String>>()
        for (entry in entries) if (entry.keys.size > 1) for (key in entry.keys)
            linked.getOrPut(key) { mutableSetOf() }.add(entry.event)
        linked.keys.sorted().maxByOrNull { linked.getValue(it).size }.orEmpty()
    }

    // Only the same report can establish an edge. Then count each event once.
    fun select(selection: MapSelection): TopicMap {
        if (selection.topic == EVENT_TOPIC && roots.isNotEmpty()) {
            val page = roots.indexOfFirst { it.key == selection.edge }.coerceAtLeast(0)
            val members = roots[page].members
            return TopicMap(EVENT_TOPIC, "", members, members.size, emptyList(), page, roots.size)
        }
        if (hasEdition && (selection.topic == null || selection.topic == EDITION_TOPIC)) {
            if (!connected) {
                val rows = order.filter { it.id in comparisons }
                return TopicMap(EDITION_TOPIC, "", rows, rows.size, emptyList(), 0, 1)
            }
            val page = paths.indexOfFirst { it.key == selection.edge ||
                (it.continuation != null && it.continuation.key == selection.edge) }.coerceAtLeast(0)
            val path = paths[page]
            val rows = listOfNotNull(path.a,path.b,path.continuation?.b)
            return TopicMap(EDITION_TOPIC, "", rows, rows.size, emptyList(), page, paths.size, path)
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
        val rows = (peers[from] ?: all).values.toList()
        return TopicMap(topic, from, rows, all.size, visible, page, pages)
    }
}
