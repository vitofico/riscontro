package io.theficos.riscontro

import kotlinx.serialization.Serializable

@Serializable data class FollowedQuestion(val id:String, val event:String?, val kind:String) {
    fun matches(story:Story) = id == story.id || id in story.aliases || (event != null && event == story.episode?.key)
}

internal val questionLabels = mapOf("price" to "qPrice", "start" to "qStart", "scope" to "qScope", "outcome" to "qOutcome")

internal data class Resolution(val story:Story?, val report:Source? = null, val quote:String? = null)

// Resolve from the visible edition, so removed reports cannot leave a stale quote.
internal fun FollowedQuestion.resolve(events:List<Story>): Resolution {
    val root = events.find { it.id == id } ?: events.find { id in it.aliases }
    val key = root?.episode?.key ?: event
    // A delayed reprint must not outrank a later decision or correction.
    val steps = events.filter { it === root || (key != null && it.episode?.key == key) }
        .groupBy { it.episode?.step }.values.sortedByDescending { step -> step.minOf { it.developmentTime() } }
    for (step in steps) {
        if (step.any { it.insight?.check?.status in listOf("correction","conflict") }) break
        for (story in step) {
            val hint = story.insight?.answers?.find { it.kind == kind && it.quote.isNotBlank() } ?: continue
            val source = step.asSequence().flatMap { it.sources }.find {
                it.id == hint.source && !it.social && !it.context_only && !it.local_only && hint.quote in it.text
            } ?: continue
            return Resolution(story, source, hint.quote)
        }
    }
    return Resolution(root ?: steps.firstOrNull()?.firstOrNull())
}

internal fun Snapshot.withQuestion(q:FollowedQuestion, enabled:Boolean):Snapshot {
    val next = if (!enabled) questions - q
        else if (questions.size < 40 && q.kind in questionLabels && q !in questions) questions + q
        else return this
    return copy(questions = next)
}

internal fun Story.quietText(): String {
    val text = insight?.edition?.detail?.takeIf { it.isNotBlank() } ?: insight?.brief?.summary ?: summary.trim().takeIf {
        it.isNotBlank() && summary_kind != "metadata" && summary_kind != "related"
    } ?: sources.find { !it.social && !it.context_only && it.text.isNotBlank() }?.text?.trim().orEmpty()
    return text.takeUnless { it == title.trim() }.orEmpty()
}

internal data class QuietPart(val steps:List<Story>, val members:List<Story>)
internal data class QuietPlan(val changes:Boolean, val parts:List<QuietPart>) {
    val minutes: Int get() {
        val words = parts.sumOf { part -> part.steps.sumOf { story ->
            12 + (story.title + " " + story.quietText()).trim().split(Regex("\\s+")).size
        } }
        return maxOf(1, (words + 179) / 180)
    }
}

internal fun quietPlan(rows:List<Story>, groups:Map<String,Coverage>, profile:Profile, single:Boolean = false): QuietPlan {
    val changed = mutableListOf<QuietPart>()
    val fresh = mutableListOf<QuietPart>()
    val seen = hashSetOf<String>()
    for (row in rows) {
        val group = groups[row.episode?.key]
        if (group != null && !seen.add(row.episode!!.key)) continue
        val previous = row.lastCursor(profile)
        val members = group?.members ?: listOf(row)
        val updates = group?.updates ?: if (previous != null && previous.version != row.readingVersion) listOf(row) else emptyList()
        if (!single && !profile.paused && updates.isNotEmpty())
            changed.add(QuietPart(updates.reversed(), members))
        else if (fresh.size < 5 && (single || profile.paused || !(group?.caughtUp ?: (previous != null))))
            fresh.add(QuietPart(group?.developments?.takeIf { it.isNotEmpty() }?.reversed() ?: listOf(row), members))
    }
    return if (changed.isNotEmpty()) QuietPlan(true,changed) else QuietPlan(false,fresh)
}

// An edition refresh must never let a finished page overwrite newer evidence
// or remove a saved position in a longer article.
internal fun QuietPart.completion(snapshot:Snapshot):List<Edit> {
    if (snapshot.profile.paused) return emptyList()
    val current = snapshot.edition?.events.orEmpty().associateBy { it.id }
    return members.filter {
        current[it.id]?.readingVersion == it.readingVersion &&
            snapshot.unfinished(it)?.article == null &&
            it.lastCursor(snapshot.profile)?.version != it.readingVersion
    }.map { Edit("read", it.id, cursor = it.cursor()) }
}
