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

internal fun Story.match(profile: Profile): String? {
    if (profile.watch.isEmpty()) return null
    return profile.terms.firstOrNull { (_, phrase) -> passages.any { phrase in it } }?.first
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
