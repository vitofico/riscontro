package io.theficos.riscontro

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import kotlin.math.pow

internal val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
internal val languages = listOf("it", "es", "en", "fr", "de")

@Serializable data class Session(
    val origin: String, val cookie: String, val id: String, val name: String, val expires: Long
) {
    override fun toString() = "Session(redacted)"
}
@Serializable data class Pending(val origin: String, val verifier: String, val issued: Long) {
    override fun toString() = "Pending(redacted)"
}
@Serializable data class Source(
    val id: String, val outlet: String, val lang: String, val title: String, val date: String,
    val url: String = "", val text: String = "", val origin: String = "", val primary: Boolean = false,
    val published_at: String = "", val updated_at: String = "", val format: String = "",
    val related: List<String> = emptyList(), val keywords: String = "",
    val byline: String = "", val social: Boolean = false, val local_only: Boolean = false,
    val lookup_terms: List<String> = emptyList(),
    val joint_agencies: List<String> = emptyList(), val update_only: Boolean = false, val retrospective: Boolean = false, val occurrence_date: String = "",
    val context_only: Boolean = false, val clipped_title: Boolean = false
) {
    val credit get() = joint_agencies.joinToString(" · ").ifBlank { origin }
    val aiEligible get() = !local_only && !social && (title.isNotBlank() || text.isNotBlank())
}
@Serializable data class ReadingItem(val id: String, val text: String, val headline: Boolean, val translated: Boolean, val translation_withheld: Boolean = false)
@Serializable data class StoryLink(val id: String, val kind: String, val reason: String, val source: String = "")
@Serializable data class EvidencePassage(val source: String, val text: String, val translation: String? = null, val translation_withheld: Boolean = false)
@Serializable data class Claim(val kind: String, val text: String, val sources: List<String>,
    val passages: List<EvidencePassage> = emptyList(), val verification: FactCheck? = null)
@Serializable data class FactCheck(val status: String, val fact: String, val level: Int? = null,
    val proofs: List<FactProof> = emptyList(), val detail: String = "", val checked_at: String = "", val revision: Int = 1,
    val reason: String = "", val comparison: String = "", val excerpt: CheckExcerpt? = null, val gap: String = "", val difference: String = "",
    val comparison_passage: String = "")
@Serializable data class CheckExcerpt(val source: String, val passage: String, val reason: String = "")
@Serializable data class FactProof(val source: String, val passage: String, val basis: String, val translated: Boolean = false)
@Serializable data class ReadingSection(val kind: String, val title: String, val claims: List<Claim>)
@Serializable data class FeedBrief(val summary: String, val sources: List<String>, val impact: String)
@Serializable data class QuestionAnswer(val kind: String, val source: String, val quote: String)
@Serializable data class Insight(val impact: String, val check: FactCheck, val brief: FeedBrief? = null,
    val answers: List<QuestionAnswer> = emptyList(), val edition: EditionReading? = null)
@Serializable data class EditionReading(val headline: String = "", val detail: String = "", val previous: String = "", val section: String = "")
internal val Story.editionHeadline get() = insight?.edition?.headline?.takeIf { it.isNotBlank() } ?: title
@Serializable data class Story(
    val id: String, val version: Int, val title: String, val date: String, val topic: String,
    val country: String, val sources: List<Source>, val summary: String = "",
    val history_gap: Boolean = false,
    val timeline: List<String> = emptyList(), val claims: List<Claim> = emptyList(),
    val tags: List<String> = emptyList(), val places: List<String> = emptyList(),
    val aliases: List<String> = emptyList(), val topic_key: String = "", val regions: List<String> = emptyList(),
    val confidence: String = "", val genre: String = "", val links: List<StoryLink> = emptyList(),
    val tag_keys: List<String> = emptyList(), val display_lang: String? = null, val summary_kind: String = "",
    val source_reading: List<ReadingItem> = emptyList(), val insufficient: Boolean = false, val coverage: String = "",
    val read_version: Int? = null,
    val episode: Episode? = null,
    val insight: Insight? = null,
    @kotlinx.serialization.Transient val researchChecked: Boolean = false
) {
    // Keep this conservative count aligned with web/src/data.ts. Multiple
    // outlets syndicating a wire report are still a single reporting origin.
    val readingVersion get() = read_version ?: version
    val revision get() = "$id:$readingVersion"
    val originCount: Int by lazy { countOrigins(sources) }
    val aiOriginCount: Int by lazy { countOrigins(sources.filter { it.aiEligible }) }
    val hasAiSource get() = sources.any { it.aiEligible }

    private fun countOrigins(reports: List<Source>): Int {
        val origins = mutableSetOf<String>()
        val outlets = mutableSetOf<String>()
        for (report in reports) {
            if (report.primary || report.social) continue
            val origin = report.origin.trim().lowercase()
            val outlet = report.outlet.trim().lowercase()
            if (origin.isBlank() || origin == "unknown" || outlet.isBlank() || outlet == "unknown") continue
            origins.add(origin)
            outlets.add(outlet)
        }
        return minOf(origins.size, outlets.size)
    }
    fun saved(profile: Profile) = id in profile.saved || aliases.any { it in profile.saved }
    fun lastCursor(profile: Profile): Cursor? {
        var latest = profile.read[id]
        for (alias in aliases) {
            val read = profile.read[alias] ?: continue
            if (latest == null || read.at > latest.at) latest = read
        }
        return latest
    }
    val headlineOnly get() = sources.isNotEmpty() && sources.all { it.text.isBlank() }
    val knownWorld get() = country == "WORLD" && (places.isNotEmpty() || confidence != "low")
    internal val passages by lazy { searchable() }
    val thread get() = aliases + timeline.filterNot { key -> links.any { it.id == key && it.kind == "related" } }
    fun followKey(profile: Profile) = id.takeIf { it in profile.following } ?: thread.firstOrNull { it in profile.following }
    fun threadFollowed(profile: Profile) = followKey(profile) != null
    fun followed(profile: Profile, today: String = java.time.LocalDate.now().toString(), prior: Cursor? = null): Boolean =
        match(profile) != null || (thread + id).any { key ->
            val rule = profile.rules[key]
            key in profile.following && (rule?.until == null || today <= rule.until) &&
                (rule?.confirm != true || (originCount >= 2 &&
                    (prior == null || countOrigins(sources.filter { it.id in prior.ids }) < 2)))
        }
    fun update(profile: Profile): Boolean {
        val last = lastCursor(profile)
        if (last?.version == readingVersion || !followed(profile, prior = last)) return false
        if (last != null || claims.any { it.kind == "correction" && it.sources.isNotEmpty() }) return true
        if (episode != null) return true
        return thread.none { key ->
            val cursor = profile.read[key] ?: return@none false
            cursor.date > localDay() || (cursor.date == localDay() && links.any { it.id == key && it.kind == "follow-up" })
        }
    }
    fun cursor() = Cursor(System.currentTimeMillis(), readingVersion, localDay(), sources.take(32).map { it.id })
}
@Serializable data class Budget(val spent: Int, val limit: Int, val automatic: Int) {
    // A limit of zero is a choice, not an allowance that renews tomorrow.
    val usedUp get() = limit > 0 && spent >= limit
}
@Serializable data class Selection(val outlets: List<String>, val muted: List<String>)
@Serializable data class Usage(val cacheHits: Long)
@Serializable data class EditorialItem(
    val lead: String, val members: List<String>, val related: EditorialConnection? = null,
    val continuation: EditorialConnection? = null
)
@Serializable data class EditorialConnection(val from: String, val to: String, val topic: String, val explanation: String = "",
    val from_source: String = "", val to_source: String = "")
@Serializable data class EditorialEdition(
    val day: String?, val items: List<EditorialItem>, val connections: List<EditorialConnection> = emptyList()
)
@Serializable data class Edition(
    val events: List<Story>, val budget: Budget, val defaultCountries: List<String> = emptyList(),
    val sources: Selection? = null, val usage: Usage? = null,
    val route: String? = null, val live: Boolean = false, val managed: Boolean = false,
    val social: List<Source> = emptyList(),
    val delta: EditionDelta? = null,
    val editorial: EditorialEdition? = null
)
@Serializable data class EditionDelta(val base: String, val previous: Int, val order: List<Int>)
@Serializable data class Across(val events: List<Story>, val claims: List<Claim>, val budget: Budget)
@Serializable internal data class ReadingProgress(val retrying: Boolean, val article: Synthesis? = null)
@Serializable data class Synthesis(val claims: List<Claim>, val budget: Budget, val background: List<Source> = emptyList(),
    val reading_fallback: Boolean = false, val source_reading: List<ReadingItem> = emptyList(),
    val sections: List<ReadingSection> = emptyList(), val coverage: String = "", val insufficient: Boolean = false,
    val version: Int? = null, val receipt: String? = null)
@Serializable data class Place(val at: Long, val version: Int, val paragraph: Int, val receipt: String? = null)
@Serializable data class Cursor(val at: Long, val version: Int, val date: String, val ids: List<String>)
@Serializable data class FollowRule(val until: String? = null, val confirm: Boolean = false)
@Serializable data class Profile(
    val language: String = "", val saved: List<String> = emptyList(),
    val following: List<String> = emptyList(), val read: Map<String, Cursor> = emptyMap(),
    val pins: List<String> = emptyList(), val initialized: Boolean = false,
    val chronological: Boolean = false, val paused: Boolean = false,
    val watch: List<String> = emptyList(),
    val watchRules: Map<String,WatchRule> = emptyMap(),
    val places: Map<String,Place> = emptyMap(), val retention: Int = 7, val clearAt: Long? = null,
    val rules: Map<String, FollowRule> = emptyMap()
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
    val checkpoints: Map<String, Checkpoint> = emptyMap(),
    val readingChoices: Map<String, List<String>> = emptyMap(),
    val interest: Map<String, Interest> = emptyMap(), val notifications: Boolean = false,
    val archived: List<Story> = emptyList(),
    val quiet: QuietHours = QuietHours(), val editionTag: String? = null,
    val announced: Set<String> = emptySet(), val lastRefresh: Long = 0,
    val followSystem: Boolean? = null, val multipleFirst: Boolean = false,
    val exportedVersions: Map<String, Int> = emptyMap(),
    val lastDownload: Long = 0, val correctionsOnly: Boolean = false,
    val questions: List<FollowedQuestion> = emptyList()
) {
    init { require(session == null || pending == null) }

    fun withLocalEdition(value: Edition) = copy(edition = value, editionTag = null)

    fun withoutEvidence() = copy(edition = null, editionTag = null, editionLanguage = "",
        archived = emptyList(), lastRefresh = 0)

    fun excluding(outlets: List<String>, confirmed: Boolean = true): Snapshot {
        val muted = outlets.toSet()
        fun visible(story: Story) = story.sources.none { it.outlet in muted }
        val filtered = edition?.copy(sources = if (confirmed) edition.sources?.copy(muted = outlets) else edition.sources,
            social = edition.social.filterNot { it.outlet in muted }, events = edition.events.filter(::visible),
            // Clear stale links while retaining the edition layout after an offline mute.
            editorial = edition.editorial?.let { EditorialEdition(it.day, emptyList()) })
        return copy(editionTag = null, edition = filtered, archived = archived.filter(::visible), lastRefresh = 0)
    }

    fun archivedFor(next: Edition, preferences: Profile): List<Story> {
        val current = next.events.mapTo(hashSetOf()) { it.id }
        next.events.forEach { current.addAll(it.aliases) }
        val muted = next.sources?.muted.orEmpty()
        return (edition?.events.orEmpty() + archived)
            .asSequence()
            .filter { it.saved(preferences) && it.id !in current && it.sources.none { s -> s.outlet in muted } }
            .distinctBy { it.id }
            .take(100)
            .toList()
    }
    fun updates() = edition?.events.orEmpty().filter { story ->
        story.update(profile) && (!correctionsOnly || story.claims.any { it.kind == "correction" && it.sources.isNotEmpty() })
    }.groupBy { it.episode?.key ?: it.id }.values.map { group ->
        group.maxBy { it.publicationMillis() }.revision
    }.toSet()
    fun edit(action: Edit): Snapshot {
        if (action.field == "pins") {
            val changes = (profile.pins + action.values).distinct().filter {
                (it in profile.pins) != (it in action.values)
            }
            return changes.fold(this) { next, country ->
                next.edit(Edit("pin", country, country in action.values))
            }
        }
        // Unfollowing clears rules. Keep that intent across a later refollow.
        val retained = edits.filterNot {
            action.field == "clearReading" && it.field in setOf("read", "unread", "place", "clearReading") ||
            it.key == action.key && (it.field == action.field || (action.field == "read" && it.field in setOf("place","unread")) ||
                (action.field == "following" && !action.enabled && it.field == "confirmation"))
        }
        val reset = action.field == "following" && action.enabled &&
            edits.any { it.key == action.key && it.field == "following" && (!it.enabled || it.resetRule) }
        return copy(
            checkpoints = when (action.field) {
                "read" -> checkpoints - action.key
                "clearReading" -> emptyMap()
                else -> checkpoints
            },
            interest = if (action.field == "clearReading") emptyMap() else interest,
            edits = retained + action.copy(resetRule = reset),
            followSystem = if (action.field == "language") false else followSystem,
            profile = action.applyTo(profile)
        )
    }
}

// Persist intentions instead of toggles. Replaying a write after a lost response must be safe.
@Serializable data class Edit(
    val field: String, val key: String = "", val enabled: Boolean = false,
    val cursor: Cursor? = null, val values: List<String> = emptyList(), val resetRule: Boolean = false,
    val watchRule: WatchRule? = null, val place: Place? = null
) {
    private fun replace(list: List<String>) = if (enabled) (list + key).distinct() else list - key
    fun applyTo(p: Profile): Profile = when (field) {
        "saved" -> p.copy(saved = replace(p.saved))
        "following" -> p.copy(following = replace(p.following), rules = if (enabled && !resetRule) p.rules else p.rules - key)
        "confirmation" -> {
            val rule = (p.rules[key] ?: FollowRule()).copy(confirm = enabled)
            when {
                key !in p.following -> p
                !enabled && rule.until == null -> p.copy(rules = p.rules - key)
                key !in p.rules && p.rules.size >= 500 -> p
                else -> p.copy(rules = p.rules + (key to rule))
            }
        }
        "language" -> p.copy(language = key)
        "chronological" -> p.copy(chronological = enabled)
        "paused" -> p.copy(paused = enabled)
        "watchRule" -> if (key in p.watch && watchRule != null) p.copy(watchRules = p.watchRules + (key to watchRule)) else p
        "watch" -> {
            val existing = p.watch.filterNot { words(it) == words(key) }
            when {
                !enabled -> p.copy(watch = existing, watchRules = p.watchRules.filterKeys { it in existing })
                !validWatch(key) || existing.size >= 30 -> p
                else -> p.copy(watch = existing + key)
            }
        }
        "pin" -> p.copy(pins = replace(p.pins), initialized = true)
        "pins" -> p.copy(pins = values, initialized = true)
        "clearReading" -> p.copy(read = emptyMap(), places = emptyMap(), clearAt = maxOf(key.toLong(), p.clearAt ?: 0L))
        "retention" -> p.copy(retention = key.toInt(), places = if (key == "0") emptyMap() else p.places)
        "place" -> if (place != null && p.retention > 0 && !p.paused &&
            place.at > maxOf(p.read[key]?.at ?: -1L, p.places[key]?.at ?: -1L, p.clearAt ?: -1L))
            p.copy(places = (p.places + (key to place)).entries.sortedByDescending { it.value.at }.take(100).associate { it.toPair() }) else p
        // An offline undo cannot erase a newer completion on another device.
        "unread" -> if (cursor != null && p.read[key] == cursor) p.copy(read = p.read - key) else p
        "read" -> if (cursor != null && cursor.at > maxOf(p.read[key]?.at ?: -1L, p.clearAt ?: -1L))
            p.copy(read = p.read + (key to cursor), places = if ((p.places[key]?.at ?: 0) <= cursor.at) p.places - key else p.places) else p
        else -> error("Unsupported profile edit")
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
            places = profile.places.filterValues { it.at > System.currentTimeMillis() - profile.retention * 86400000L },
            watchRules = profile.watchRules.filterKeys { it in profile.watch },
            rules = profile.rules.filterKeys { it in profile.following }.entries.take(500).associate { it.toPair() },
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

// Do not flash untranslated cards from an older offline edition at startup.
// Preserve saved originals in the archive and fetch a fresh edition.
internal fun Snapshot.withItalianCards(): Snapshot {
    val old = edition ?: return this
    if (!old.live || editionLanguage != "it") return this
    val visible = old.events.filter { it.readingLanguage("it", true) == "it" }.map { event ->
        val mixed = event.sources.any { s ->
            s.lang != "it" && s.text.isNotBlank() && event.summary.endsWith(s.text) &&
                (event.summary == s.text || event.summary.endsWith(" · " + s.lang.uppercase() + " — " + s.text))
        }
        if (mixed) event.copy(summary = "") else event
    }
    val leads = old.social.filter { it.lang == "it" }
    if (visible == old.events && leads == old.social) return this
    // Removing a mixed-language excerpt during restore must not discard the
    // whole daily edition. Keep only links to cards still available offline.
    val plan = old.editorial?.let { edition ->
        val ids = visible.mapTo(mutableSetOf()) { it.id }
        val items = edition.items.filter { it.lead in ids }.map { item ->
            val related = item.related?.takeIf { it.from == item.lead && it.to in ids }
            item.copy(members = item.members.filter { it in ids }, related = related,
                continuation = item.continuation?.takeIf { it.from == related?.to && it.to in ids })
        }
        val retained = items.map { it.lead }.toSet()
        edition.copy(items = items, connections = edition.connections.filter {
            it.from in retained && it.to in retained
        })
    }
    val filtered = old.copy(events = visible, social = leads, editorial = plan)
    return copy(edition = filtered, archived = archivedFor(filtered, profile), editionTag = null, lastRefresh = 0)
}

internal fun Snapshot.resolveStory(byId: Map<String, Story>, id: String): Story? =
    byId[id] ?: byId.values.find { id in it.aliases }
        ?: archived.find { it.id == id || id in it.aliases }

internal fun Snapshot.nextStory(byId: Map<String, Story>, order: List<String>, current: Story): Story? =
    order.asSequence().dropWhile { it != current.id && it !in current.aliases }
        .drop(1).mapNotNull { resolveStory(byId, it) }.firstOrNull { it.id != current.id }

internal fun Story.reportKey(): String {
    val first = sources.firstOrNull { !it.social } ?: return id
    if (first.origin.isBlank() || first.title.trim().length < 28 || claims.any { it.kind == "correction" }) return id
    return localDay() + "|" + first.origin.lowercase() + "|" + first.title.trim().lowercase()
}

internal fun Snapshot.priority(story: Story): Int {
    if (profile.paused) return 0
    val read = story.lastCursor(profile)
    if (read != null && read.version != story.readingVersion) return if (story.claims.any { claim ->
        claim.kind == "correction" && claim.sources.isNotEmpty() && claim.sources.all { id -> story.sources.any { it.id == id } }
    }) 4 else 2
    if (unfinished(story) != null) return 1
    return if (read == null) 0 else -1
}

internal fun Snapshot.ranked(now: Long): List<Story> {
    val events = edition?.events.orEmpty()
    if (profile.chronological) return events.newestFirst()
    val scores = events.associate { it.id to (
        (if (it.update(profile)) 10.0 else 0.0) +
            (if (it.country in profile.pins) 2.0 else 0.0) +
            (if (profile.paused) 0.0 else interest[it.interestKey()]?.value(now) ?: 0.0)
    ) }
    // A strong interest in yesterday's topic must never replace today's edition.
    val today = java.time.Instant.ofEpochMilli(now).atZone(java.time.ZoneId.systemDefault()).toLocalDate().toString()
    fun grouped(items: List<Story>): List<Story> {
        if (profile.paused || profile.read.isEmpty() && profile.places.isEmpty() && checkpoints.isEmpty()) return items
        return items.groupBy { it.reportKey() }.values.map { group -> group to group.maxOf { priority(it) } }
            .sortedByDescending { it.second }.flatMap { it.first }
    }
    val pool = events.sortedByDescending { scores[it.id] }.toMutableList()
    val current = if (edition?.live == true) pool.filter { it.localDay() == today } else emptyList()
    if (current.isNotEmpty()) {
        val fresh = current.mapTo(hashSetOf()) { it.id }
        return grouped(ordered(current, diversify = true)) + ordered(pool.filterNot { it.id in fresh })
    }
    return grouped(ordered(pool))
}

private val discoveryTopics = listOf(
    setOf("Technology", "Environment", "Science"),
    setOf("Culture", "Health", "Education", "Cybersecurity")
)

private fun Story.subject() = topic_key.ifBlank { topic }

private fun Snapshot.ordered(items: List<Story>, diversify: Boolean = false): List<Story> {
    val used = BooleanArray(items.size)
    var head = 0
    var discovery = 0
    return buildList(items.size) {
        while (size < items.size) {
            while (used[head]) head++
            var index = head
            // Preserve geographic discovery while mixing today's subjects.
            if (diversify && (size == 2 || size == 6 || size == 8)) {
                val recent = takeLast(9).map { it.subject() }
                val market = if (size == 6 && "Markets" !in recent)
                    (head until items.size).firstOrNull { i ->
                        !used[i] && items[i].subject() == "Markets" && items[i].sources.any { !it.social }
                    } else null
                index = market ?: discoveryTopics.firstNotNullOfOrNull { group ->
                    (head until items.size).firstOrNull { i ->
                        !used[i] && items[i].subject() in group && items[i].subject() !in recent &&
                            items[i].sources.any { !it.social }
                    }
                } ?: head
            }
            if (size % 5 == 4) {
                discovery = maxOf(head, discovery)
                while (discovery < items.size) {
                    val candidate = discovery++
                    val story = items[candidate]
                    if (!used[candidate] && story.country !in profile.pins && (story.knownWorld ||
                        (story.country != "WORLD" && (profile.paused || story.interestKey() !in interest)))) {
                        index = candidate
                        break
                    }
                }
            }
            used[index] = true
            add(items[index])
        }
    }
}

internal fun Snapshot.searchLocal(query: String): List<Story> {
    val terms = searchTerms(query)
    if (terms.isEmpty()) return emptyList()
    return (edition?.events.orEmpty() + archived).distinctBy { it.id }.filter { story ->
        val outlets by lazy { story.sources.map { words(it.outlet) } }
        terms.all { term -> story.passages.any { term in it } || outlets.any { term in it } }
    }
}

private val phrases = Regex("[\"“”„«»]([^\"“”„«»]+)[\"“”„«»]")

// Every word has to appear somewhere in the story. Quoted words stay together.
private fun searchTerms(query: String): List<String> =
    (phrases.findAll(query).map { words(it.groupValues[1]) } + words(query.replace(phrases, " ")).split(" "))
        .filter(String::isNotEmpty).toList()

// Saved stories keep their history after they leave the edition.
internal fun Snapshot.recentlyRead(): List<Story> =
    (edition?.events.orEmpty() + archived).distinctBy { it.id }.mapNotNull { story ->
        (unfinished(story)?.at ?: story.lastCursor(profile)?.at)?.let { it to story }
    }.sortedByDescending { it.first }.map { it.second }

internal fun systemLanguage(tags: List<String>): String =
    tags.asSequence().map { it.substringBefore('-').lowercase() }.firstOrNull { it in languages } ?: "en"

internal fun Snapshot.withSystemLanguage(language: String) = copy(
    followSystem = true, profile = profile.copy(language = language),
    edits = edits.filterNot { it.field == "language" }
)

internal fun Story.readingLanguage(editionLanguage: String, live: Boolean): String =
    display_lang?.takeIf { it in languages }
        ?: (if (live) sources.firstOrNull()?.lang?.takeIf { it.isNotBlank() } else null)
        ?: editionLanguage

internal fun Story.originalExcerpt(): Source? = if (summary.isNotBlank()) null else
    sources.firstOrNull { !it.social && it.text.isNotBlank() && it.outlet.isNotBlank() }

// Scope the preference to Today. It must not hide a saved article, change a
// digest budget or affect which alerts are delivered.
internal fun Snapshot.todayStories(now: Long): List<Story> {
    val stories = ranked(now)
    if (!multipleFirst) return stories
    if (profile.chronological) {
        return stories.sortedWith(compareByDescending<Story> { it.date }.thenByDescending { it.originCount >= 2 })
    }
    val today = java.time.Instant.ofEpochMilli(now).atZone(java.time.ZoneId.systemDefault()).toLocalDate().toString()
    val live = edition?.live == true
    // Stable sort preserves personalization within each group and keeps the
    // current live day ahead of older articles, including multi-source ones.
    return stories.map { story ->
        story to (if (live && story.localDay() != today) 2 else 0) + (if (story.originCount >= 2) 0 else 1)
    }.sortedBy { it.second }.map { it.first }
}
