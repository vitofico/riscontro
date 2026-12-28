package io.theficos.riscontro

import java.text.Normalizer
import java.time.LocalDate
import java.util.Locale
import kotlinx.serialization.Serializable

private val marks = Regex("\\p{M}+")
private val breaks = Regex("[^\\p{L}\\p{N}]+")

internal fun words(text: String): String =
    Normalizer.normalize(text.lowercase(Locale.ROOT), Normalizer.Form.NFD)
        .replace(marks, "").replace(breaks, " ").trim()

internal fun validWatch(text: String): Boolean =
    text == text.trim() && text.codePointCount(0, text.length) in 2..64 &&
        text.none { it.isISOControl() || it in '\u202A'..'\u202E' || it in '\u2066'..'\u2069' } &&
        words(text).isNotBlank()

internal fun Story.searchable(): List<String> = sequenceOf(topic, title, summary, genre).plus(tags.asSequence()).plus(tag_keys.asSequence()).plus(places.asSequence()).plus(regions.asSequence())
    .plus(sources.asSequence().filterNot { it.social }.flatMap { sequenceOf(it.title, it.text) })
    .filter(String::isNotBlank).distinct().map { " ${words(it)} " }.toList()

@Serializable data class WatchRule(
    val accents: Boolean = false, val titles: Boolean = false, val aliases: List<String> = emptyList(),
    val country: String = "", val resume: String = ""
)
private val literalBreaks = Regex("[^\\p{L}\\p{M}\\p{N}]+")
private fun WatchRule.literal(text: String): String = if (accents)
    Normalizer.normalize(text.lowercase(Locale.ROOT), Normalizer.Form.NFC).replace(literalBreaks, " ").trim()
    else words(text)

internal fun Story.match(profile: Profile): String? {
    if (profile.watch.isEmpty()) return null
    return profile.terms.firstOrNull { (name, phrase) ->
        val rule = profile.watchRules[name] ?: return@firstOrNull passages.any { phrase in it }
        if (rule.country.isNotEmpty() && rule.country != country && rule.country !in places) return@firstOrNull false
        if (rule.resume.isNotEmpty() && rule.resume > LocalDate.now(java.time.ZoneOffset.UTC).toString()) return@firstOrNull false
        val terms = (rule.aliases + name).map { " " + rule.literal(it) + " " }
        if (!rule.accents && !rule.titles) return@firstOrNull passages.any { field -> terms.any { it in field } }
        val fields = sequenceOf(title) + sources.asSequence().filterNot { it.social }.map { it.title }
        val full = if (rule.titles) fields else fields + sequenceOf(summary,topic,genre) + tags + tag_keys + regions + places +
            sources.asSequence().filterNot { it.social }.map { it.text }
        full.any { field ->
            val literal = " " + rule.literal(field) + " "
            terms.any { it in literal }
        }
    }?.first
}

// Normalize story text off the main thread, before the edition reaches the UI.
internal fun Snapshot.warmTopics() = apply {
    if (profile.watch.isNotEmpty()) edition?.events?.forEach { it.passages }
}

internal fun Snapshot.week(today: LocalDate): List<Story> {
    val lower = today.minusDays(6).toString()
    val upper = today.toString()
    return edition?.events.orEmpty().filter { it.localDay() in lower..upper }
        .sortedByDescending { it.date }
}

@Serializable data class QuietHours(val enabled: Boolean = true, val start: Int = 22, val end: Int = 8) {
    fun contains(hour: Int) = enabled && when {
        start < end -> hour in start until end
        start > end -> hour >= start || hour < end
        else -> false
    }
}

internal fun QuietHours.delayUntilEnd(now: java.time.ZonedDateTime): Long? {
    if (!contains(now.hour)) return null
    val date = if (now.hour >= end) now.toLocalDate().plusDays(1) else now.toLocalDate()
    val resume = date.atTime(end,0).atZone(now.zone).withLaterOffsetAtOverlap()
    return java.time.Duration.between(now,resume).toMillis().coerceAtLeast(1L)
}
