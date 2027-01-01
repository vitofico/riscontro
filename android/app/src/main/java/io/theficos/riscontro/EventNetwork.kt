package io.theficos.riscontro

import kotlinx.serialization.encodeToString
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

internal data class ReportCitation(val story: Story, val source: Source)
internal data class EventEdge(
    val key: String, val target: EventRoot, val here: ReportCitation, val there: ReportCitation,
    val topic: String, val explanation: String, val kind: String = "", val reason: String = ""
)

internal fun Source.visibleReport() = id.isNotBlank() && title.isNotBlank() && outlet.isNotBlank() &&
    !social && !context_only && !local_only

internal fun EventRoot.reports() = (listOf(lead) + members).flatMap { story ->
    story.sources.filter { it.visibleReport() }.map { ReportCitation(story,it) }
}.distinctBy { it.source.id }

// Only an unambiguous single-source card can supply a legacy citation.
private fun Story.cited(id: String): ReportCitation? {
    val source = if (id.isEmpty()) sources.singleOrNull() else sources.find { it.id == id }
    if (source == null || !source.visibleReport() || source.clipped_title || source.retrospective || source.update_only) return null
    return ReportCitation(this,source)
}

private val reasons = setOf("budget","decree","membership","truce","visit","walkout","policy","reversal","coverage")
private val inverse = mapOf("follow-up" to setOf("background"), "background" to setOf("follow-up","reaction"),
    "reaction" to setOf("background"), "related" to setOf("related"))

internal fun eventNetwork(roots: List<EventRoot>, paths: List<EditionPath>): Map<String,List<EventEdge>> {
    val owners = mutableMapOf<String,EventRoot>()
    val stories = mutableMapOf<String,Story>()
    val network = roots.associate { it.key to mutableListOf<EventEdge>() }
    val seen = mutableSetOf<String>()
    for (root in roots) for (story in root.members) {
        owners[story.id] = root
        stories[story.id] = story
    }
    fun connect(a: Story, b: Story, left: String, right: String, topic: String, explanation: String,
                kind: String = "", reverse: String = "", reason: String = "") {
        val first = owners[a.id] ?: return
        val second = owners[b.id] ?: return
        if (first === second || left.isEmpty() != right.isEmpty()) return
        val here = a.cited(left) ?: return
        val there = b.cited(right) ?: return
        if (here.source.id == there.source.id) return
        val url = here.source.url.toHttpUrlOrNull()
        if (url != null && url == there.source.url.toHttpUrlOrNull()) return
        val key = json.encodeToString(listOf(minOf(first.key,second.key),maxOf(first.key,second.key),topic,reason))
        if (!seen.add(key)) return
        network.getValue(first.key).add(EventEdge(key,second,here,there,topic,explanation,kind,reason))
        network.getValue(second.key).add(EventEdge(key,first,there,here,topic,explanation,reverse,reason))
    }
    for (path in paths) for (p in listOfNotNull(path,path.continuation)) {
        connect(p.a,p.b,p.fromSource,p.toSource,p.topic,p.explanation)
    }
    for (a in stories.values) for (link in a.links) {
        val b = stories[link.id] ?: continue
        val kinds = inverse[link.kind] ?: continue
        if (link.reason !in reasons || b.id !in a.timeline || a.id !in b.timeline) continue
        val back = b.links.find { it.id == a.id && it.reason == link.reason && it.kind in kinds } ?: continue
        connect(a,b,link.source,back.source,"","",link.kind,back.kind,link.reason)
    }
    return network
}
