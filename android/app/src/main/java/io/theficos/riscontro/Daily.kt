package io.theficos.riscontro

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlin.math.ceil

private val space = Regex("\\s+")

// Estimate only the text available inside Riscontro. Linked newspaper pages
// have unknown length and are never downloaded to calculate this estimate.
internal fun Story.seconds(): Int {
    val words = sequenceOf(title, summary) + claims.asSequence().map { it.text } +
        sources.asSequence().flatMap { sequenceOf(it.title, it.text) }
    val count = words.filter(String::isNotBlank).distinct().sumOf { it.trim().split(space).size }
    return maxOf(25, 10 + ceil(count / 3.5).toInt())
}

internal fun Profile.lastReading(today: LocalDate, zone: ZoneId): LocalDate {
    val last = read.values.maxOfOrNull { it.at } ?: return today.minusDays(6)
    return Instant.ofEpochMilli(last).atZone(zone).toLocalDate().coerceAtMost(today)
}

internal fun Snapshot.digest(
    minutes: Int, now: Long, since: LocalDate? = null
): List<Story> {
    val stories = ranked(now).filter { story ->
        val read = profile.read[story.id]
        when {
            read != null -> read.version != story.version
            since == null -> true
            else -> story.date >= since.toString()
        }
    }
    val chosen = mutableListOf<Story>()
    val covered = mutableSetOf<String>()
    var available = minutes * 60
    fun fits(story: Story) = story.id !in covered && story.timeline.none { id -> chosen.any { it.id == id } } &&
        story.seconds() <= available
    fun add(story: Story?) {
        if (story == null) return
        chosen.add(story)
        covered.add(story.id)
        covered.addAll(story.timeline)
        available -= story.seconds()
    }
    for (country in (profile.pins + "WORLD").distinct()) {
        add(stories.firstOrNull { it.country == country && fits(it) })
    }
    add(stories.firstOrNull { it.followed(profile) && fits(it) })
    add(stories.firstOrNull { it.country !in profile.pins && (profile.paused || it.interestKey() !in interest) && fits(it) })
    for (story in stories) {
        if (available < 25) break
        if (fits(story)) add(story)
    }
    return chosen
}
