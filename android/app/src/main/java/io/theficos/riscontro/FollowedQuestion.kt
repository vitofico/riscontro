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
