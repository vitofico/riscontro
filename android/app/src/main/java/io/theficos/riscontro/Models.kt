package io.theficos.riscontro

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import kotlin.math.pow

internal val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
internal val languages = listOf("it", "es", "en")

@Serializable data class Session(
    val origin: String, val cookie: String, val id: String, val name: String, val expires: Long
)
@Serializable data class Pending(val origin: String, val verifier: String, val issued: Long)
@Serializable data class Source(
    val id: String, val outlet: String, val lang: String, val title: String, val date: String,
    val url: String = "", val text: String = "", val origin: String = "", val primary: Boolean = false
)
@Serializable data class Claim(val kind: String, val text: String, val sources: List<String>)
@Serializable data class Story(
    val id: String, val version: Int, val title: String, val date: String, val topic: String,
    val country: String, val sources: List<Source>, val summary: String = "",
    val timeline: List<String> = emptyList(), val claims: List<Claim> = emptyList()
) {
    internal val passages by lazy { searchable() }
    fun threadFollowed(profile: Profile) = id in profile.following || timeline.any { it in profile.following }
    fun followed(profile: Profile) = threadFollowed(profile) || match(profile) != null
    fun update(profile: Profile): Boolean {
        if (!followed(profile)) return false
        profile.read[id]?.let { return it.version != version }
        return timeline.none { (profile.read[it]?.date ?: "") >= date }
    }
    fun cursor() = Cursor(System.currentTimeMillis(), version, date, sources.take(32).map { it.id })
}
@Serializable data class Budget(val spent: Int, val limit: Int, val automatic: Int)
@Serializable data class Selection(val outlets: List<String>, val muted: List<String>)
@Serializable data class Usage(val cacheHits: Long)
@Serializable data class Edition(
    val events: List<Story>, val budget: Budget, val defaultCountries: List<String> = emptyList(),
    val sources: Selection? = null, val usage: Usage? = null,
    val route: String? = null, val live: Boolean = false, val managed: Boolean = false
)
@Serializable data class Across(val events: List<Story>, val claims: List<Claim>, val budget: Budget)
@Serializable data class Synthesis(val claims: List<Claim>, val budget: Budget)
@Serializable data class Cursor(val at: Long, val version: Int, val date: String, val ids: List<String>)
@Serializable data class Profile(
    val language: String = "", val saved: List<String> = emptyList(),
    val following: List<String> = emptyList(), val read: Map<String, Cursor> = emptyMap(),
    val pins: List<String> = emptyList(), val initialized: Boolean = false,
    val chronological: Boolean = false, val paused: Boolean = false,
    val watch: List<String> = emptyList()
) {
    internal val terms by lazy {
        watch.mapNotNull { name ->
            words(name).takeIf { it.isNotBlank() }?.let { name to " $it " }
        }
    }
}
@Serializable data class Revision(val revision: Long, val profile: JsonObject? = null)
@Serializable data class Snapshot(
    val session: Session? = null, val pending: Pending? = null,
    val edition: Edition? = null, val editionLanguage: String = "",
    val profile: Profile = Profile(), val edits: List<Edit> = emptyList(),
    val interest: Map<String, Interest> = emptyMap(), val notifications: Boolean = false,
    val archived: List<Story> = emptyList(),
    val quiet: QuietHours = QuietHours(), val editionTag: String? = null,
    val announced: Set<String> = emptySet(), val lastRefresh: Long = 0
) {
    fun archivedFor(next: Edition, preferences: Profile): List<Story> {
        val current = next.events.mapTo(hashSetOf()) { it.id }
        val muted = next.sources?.muted.orEmpty()
        return (edition?.events.orEmpty() + archived)
            .asSequence()
            .filter { it.id in preferences.saved && it.id !in current && it.sources.none { s -> s.outlet in muted } }
            .distinctBy { it.id }
            .take(100)
            .toList()
    }
    fun updates() = edition?.events.orEmpty().filter { it.update(profile) }.map { it.id + ":" + it.version }.toSet()
    fun edit(action: Edit) = copy(
        edits = edits.filterNot { it.field == action.field && it.key == action.key } + action,
        profile = action.applyTo(profile)
    )
}

// Persist intentions instead of toggles. Replaying a write after a lost response must be safe.
@Serializable data class Edit(
    val field: String, val key: String = "", val enabled: Boolean = false,
    val cursor: Cursor? = null, val values: List<String> = emptyList()
) {
    private fun replace(list: List<String>) = if (enabled) (list + key).distinct() else list - key
    fun applyTo(p: Profile): Profile = when (field) {
        "saved" -> p.copy(saved = replace(p.saved))
        "following" -> p.copy(following = replace(p.following))
        "language" -> p.copy(language = key)
        "paused" -> p.copy(paused = enabled)
        "watch" -> {
            val existing = p.watch.filterNot { words(it) == words(key) }
            when {
                !enabled -> p.copy(watch = existing)
                !validWatch(key) || existing.size >= 30 -> p
                else -> p.copy(watch = existing + key)
            }
        }
        "pins" -> p.copy(pins = values, initialized = true)
        "read" -> if (cursor != null && cursor.at > (p.read[key]?.at ?: -1L))
            p.copy(read = p.read + (key to cursor)) else p
        else -> p
    }
}

internal fun merge(remote: Revision, edits: List<Edit>, fallback: String): Profile {
    val profile = remote.profile?.let { json.decodeFromJsonElement<Profile>(it) } ?: Profile()
    return edits.fold(profile) { p, edit -> edit.applyTo(p) }.let {
        if (it.language in languages) it else it.copy(language = fallback)
    }
}

// Preserve settings added by other clients and trim oldest cursors first.
internal fun payload(remote: Revision, profile: Profile): Revision {
    val recent = profile.read.entries.sortedByDescending { it.value.at }.take(500)
    var limit = recent.size
    while (true) {
        val fields = json.encodeToJsonElement(profile.copy(
            read = recent.take(limit).associate { it.key to it.value }
        )).jsonObject
        val p = JsonObject(remote.profile.orEmpty() + fields)
        if (json.encodeToString(p).toByteArray().size <= 96 * 1024) return Revision(remote.revision, p)
        require(limit > 0)
        limit = limit * 3 / 4
    }
}

@Serializable data class Interest(val score: Double, val time: Long) {
    fun value(now: Long) = score * 0.5.pow((now - time).coerceAtLeast(0) / (21.0 * 86400000))
}

internal fun Snapshot.ranked(now: Long): List<Story> {
    val events = edition?.events.orEmpty()
    if (profile.chronological) return events.sortedByDescending { it.date }
    val scores = events.associate { it.id to (
        (if (it.update(profile)) 10.0 else 0.0) +
            (if (it.country in profile.pins) 2.0 else 0.0) +
            (if (profile.paused) 0.0 else interest[it.interestKey()]?.value(now) ?: 0.0)
    ) }
    val pool = events.sortedByDescending { scores[it.id] }.toMutableList()
    return buildList {
        while (pool.isNotEmpty()) {
            val discovery = if (size % 5 == 4) pool.indexOfFirst {
                it.country !in profile.pins && (it.country == "WORLD" || profile.paused || it.interestKey() !in interest)
            } else -1
            add(pool.removeAt(discovery.coerceAtLeast(0)))
        }
    }
}
