package io.theficos.riscontro

// Keep learning local to this reader. Country-specific signals let interest
// in Italian politics coexist with different preferences for Spanish news.
internal fun Story.interestKey(): String {
    val subject = when (val label = topic_key.ifBlank { topic }) {
        "Politica", "Política", "Politics" -> "politics"
        "Mercati", "Mercados", "Markets", "Marchés", "Märkte" -> "markets"
        "Economia", "Economía", "Economy" -> "economy"
        "Ambiente", "Medio ambiente", "Environment" -> "environment"
        "Esteri", "Internacional", "World" -> "world"
        "Attualità", "Actualidad", "News" -> "news"
        else -> label
    }
    return if (confidence == "low") "unknown:$subject" else "$country:$subject"
}

// A skipped story needs sustained visibility, then a scroll away, then an
// explicit choice of another article. Never persist raw impression history.
internal class Exposure {
    private val visible = mutableMapOf<String, Long>()
    private val passed = linkedSetOf<String>()
    private val used = mutableSetOf<String>()

    fun qualifies(id: String, pixels: Int, size: Int) =
        size > 0 && pixels >= size * (if (id in visible) 0.60 else 0.65)

    fun observe(ids: Set<String>, now: Long, scrolling: Boolean) {
        val iterator = visible.entries.iterator()
        while (iterator.hasNext()) {
            val (id,start) = iterator.next()
            if (id in ids) continue
            iterator.remove()
            if (scrolling && now - start >= 2500 && id !in used) passed.add(id)
        }
        for (id in ids) {
            visible.putIfAbsent(id, now)
            passed.remove(id)
        }
        while (passed.size > 12) passed.remove(passed.first())
    }

    fun opened(id: String): Set<String> {
        used.add(id)
        val skipped = passed.filterNot { it in used }.takeLast(6).toSet()
        used.addAll(skipped)
        reset()
        return skipped
    }

    fun reset() {
        visible.clear()
        passed.clear()
    }
}

internal fun Snapshot.learnFromSkips(ids: Set<String>, now: Long): Snapshot {
    if (profile.paused || profile.chronological || ids.isEmpty()) return this
    val keys = edition?.events.orEmpty().filter {
        it.id in ids && it.lastCursor(profile) == null && !it.saved(profile) && !it.followed(profile)
    }.map { it.interestKey() }.distinct()
    if (keys.isEmpty()) return this
    val changes = keys.associateWith { key ->
        Interest(((interest[key]?.value(now) ?: 0.0) - 0.08).coerceAtLeast(-1.0), now)
    }
    val recent = (interest + changes).entries.sortedByDescending { it.value.time }.take(100)
    return copy(interest = recent.associate { it.key to it.value })
}
