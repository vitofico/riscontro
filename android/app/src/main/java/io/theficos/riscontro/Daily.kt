package io.theficos.riscontro

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import kotlin.math.ceil

// Only timestamps on the event day count. A delayed translation cannot
// make an old event new just because the user switched the lead language.
internal fun Story.localDay(zone: ZoneId = ZoneId.systemDefault()): String =
    sources.asSequence().filter { !it.update_only && it.date == date && it.published_at.isNotBlank() }
        .mapNotNull { runCatching { Instant.parse(it.published_at) }.getOrNull() }
        .maxOrNull()?.atZone(zone)?.toLocalDate()?.toString() ?: date

internal fun Story.publicationMillis() =
    sources.asSequence().filter { !it.update_only && it.date == date && it.published_at.isNotBlank() }
        .mapNotNull { runCatching { Instant.parse(it.published_at).toEpochMilli() }.getOrNull() }
        .maxOrNull() ?: runCatching {
            LocalDate.parse(date).atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli()
        }.getOrDefault(Long.MIN_VALUE)

// Match the graph and Today even when a wire or translation arrives later.
internal fun Story.developmentTime(): Long {
    val lead = sources.firstOrNull()
    if (lead != null && !lead.update_only && !lead.retrospective && lead.date == date && lead.published_at.isNotBlank()) {
        runCatching { Instant.parse(lead.published_at).toEpochMilli() }.getOrNull()?.let { return it }
    }
    return runCatching { LocalDate.parse(date).atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli() }
        .getOrDefault(Long.MIN_VALUE)
}

// Sort selectors run on every comparison, so parse each publication time once.
internal fun List<Story>.newestFirst() =
    map { it to it.publicationMillis() }.sortedByDescending { it.second }.map { it.first }

private val space = Regex("\\s+")

// Estimate only the text available inside Riscontro. Linked newspaper pages
// have unknown length and are never downloaded to calculate this estimate.
private fun Story.readableText() = sequenceOf(title, summary) + claims.asSequence().map { it.text } +
    sources.asSequence().flatMap { sequenceOf(it.title, it.text) }

// Same card estimate as web/src/desk.ts. Keep the existing conservative
// Android time budget for selecting a fixed-length digest.
internal fun Story.cardSeconds(): Int {
    val count = readableText().map { it.trim() }.filter(String::isNotEmpty).distinct().sumOf { it.split(space).size }
    return maxOf(6, 5 + ceil(count * 60.0 / 190).toInt())
}

internal fun Story.seconds(): Int {
    val count = readableText().filter(String::isNotBlank).distinct().sumOf { it.trim().split(space).size }
    return maxOf(25, 10 + ceil(count / 3.5).toInt())
}

internal fun Profile.briefingStart(today: LocalDate, zone: ZoneId): LocalDate? {
    if (paused) return null
    val last = read.values.maxOfOrNull { it.at } ?: return null
    return Instant.ofEpochMilli(last).atZone(zone).toLocalDate().coerceAtMost(today)
}

internal fun Snapshot.digest(
    minutes: Int, now: Long, since: LocalDate? = null
): List<Story> {
    val today = Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault()).toLocalDate().toString()
    val last = profile.read.values.maxOfOrNull { it.at }?.coerceAtMost(now)
    val steps = edition?.events.orEmpty().filter { it.episode != null && it.lastCursor(profile) != null }
        .groupBy { it.episode!!.key }.mapValues { (_, rows) -> rows.map { it.episode!!.step }.toSet() }
    val stories = ranked(now).filter { story ->
        if (since == null && edition?.live == true && story.localDay() != today) return@filter false
        val read = story.lastCursor(profile)
        when {
            unfinished(story) != null -> true
            read != null -> read.version != story.readingVersion
            story.episode != null && story.episode.key in steps ->
                story.episode.rank > 0 && story.episode.step !in steps.getValue(story.episode.key)
            since != null && last != null && edition?.live == true ->
                story.localDay() == today || story.publicationMillis() in last..now
            since == null -> true
            else -> story.localDay() in since.toString()..today || edition?.live != true && story.date >= since.toString()
        }
    }
    val reports = mutableSetOf<String>()
    val chosen = mutableListOf<Story>()
    val covered = mutableSetOf<String>()
    var available = minutes * 60
    fun fits(story: Story) = (story.episode == null || chosen.none { it.episode?.key == story.episode.key }) &&
        story.reportKey() !in reports && story.id !in covered && story.thread.none { id -> chosen.any { it.id == id } } &&
        story.seconds() <= available
    fun add(story: Story?) {
        if (story == null) return
        chosen.add(story)
        reports.add(story.reportKey())
        covered.add(story.id)
        covered.addAll(story.thread)
        available -= story.seconds()
    }
    add(stories.firstOrNull { priority(it) == 4 && fits(it) })
    add(stories.firstOrNull { priority(it) == 1 && fits(it) })
    for (country in (profile.pins + "WORLD").distinct()) {
        add(stories.firstOrNull { it.country == country && (country != "WORLD" || it.knownWorld) && fits(it) })
    }
    add(stories.firstOrNull { it.followed(profile) && fits(it) })
    add(stories.firstOrNull { it.country !in profile.pins && (profile.paused || it.interestKey() !in interest) && fits(it) })
    for (story in stories) {
        if (available < 25) break
        if (fits(story)) add(story)
    }
    return chosen
}
