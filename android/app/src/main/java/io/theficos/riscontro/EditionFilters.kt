package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp

internal enum class EditionSort(val label: Int) {
    DEFAULT(R.string.refine_default),
    NEWEST(R.string.refine_newest),
    SHORTEST(R.string.refine_shortest)
}

internal data class Refinements(
    val unread: Boolean = false,
    val saved: Boolean = false,
    val followed: Boolean = false,
    val topic: String = "",
    val language: String = "",
    val sort: EditionSort = EditionSort.DEFAULT,
    val multiple: Boolean = false
) {
    val count get() = listOf(multiple, unread, saved, followed, topic.isNotEmpty(),
        language.isNotEmpty(), sort != EditionSort.DEFAULT).count { it }

    companion object {
        val saver = listSaver<Refinements, Any>(
            save = { listOf(it.unread, it.saved, it.followed, it.topic, it.language, it.sort.name, it.multiple) },
            restore = { Refinements(it[0] as Boolean, it[1] as Boolean, it[2] as Boolean,
                it[3] as String, it[4] as String, EditionSort.valueOf(it[5] as String), it.getOrNull(6) == true) }
        )
    }
}

private val marketSectors = setOf("Stocks and bonds", "Companies", "Macroeconomics", "Commodities", "Currencies and crypto", "Personal finance", "Fixed income", "Equities", "Digital assets", "Foreign exchange")

internal fun topicLabels(stories: List<Story>) = buildMap {
    for (story in stories) {
        put(story.readingTopic(), story.topic)
        if (story.readingTopic() == "Markets") story.tag_keys.forEachIndexed { index, key ->
            if (key in marketSectors || key == "Economy") put(key, story.tags.getOrNull(index) ?: key)
        }
    }
}

internal fun refineEdition(base: List<Story>, profile: Profile, filters: Refinements, unfinished: (Story) -> Boolean = { false }): List<Story> {
    if (filters.count == 0) return base
    val matches = base.filter { story ->
        (!filters.multiple || story.originCount >= 2) &&
            (!filters.unread || story.lastCursor(profile)?.version != story.readingVersion || unfinished(story)) &&
            (!filters.saved || story.saved(profile)) &&
            (!filters.followed || story.threadFollowed(profile)) &&
            (filters.topic.isEmpty() || story.readingTopic() == filters.topic ||
                (story.readingTopic() == "Markets" && (filters.topic in marketSectors || filters.topic == "Economy")
                    && filters.topic in story.tag_keys)) &&
            (filters.language.isEmpty() || story.sources.any { !it.social && it.lang == filters.language })
    }
    return when (filters.sort) {
        EditionSort.DEFAULT -> matches
        EditionSort.NEWEST -> matches.map { it to it.publicationMillis() }.sortedByDescending { it.second }.map { it.first }
        EditionSort.SHORTEST -> matches.map { it to it.cardSeconds() }.sortedBy { it.second }.map { it.first }
    }
}

@Composable
private fun EditionPicker(label: String, choices: List<String>, current: String,
    display: (String) -> String = { it }, select: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    val all = tr(R.string.refine_all)
    Box {
        OutlinedButton({ open = true }, Modifier.expandedState(open)) {
            Text(label + " · " + display(current).ifEmpty { all })
            DisclosureMark(open)
        }
        DropdownMenu(open, { open = false }) {
            choices.forEach { option ->
                DropdownMenuItem(text = { Text(display(option).ifEmpty { all }) },
                    modifier = Modifier.semantics { selected = current == option },
                    onClick = { select(option); open = false })
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun EditionFilters(base: List<Story>, count: Int, filters: Refinements,
    status: @Composable (Boolean) -> Unit = {}, change: (Refinements) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    val active = filters.count
    val topics = remember(base) { topicLabels(base) }
    fun label(key: String) = topics[key] ?: key
    status(open)
    TextButton({ open = !open }, Modifier.expandedState(open).fillMaxWidth(),
        contentPadding = PaddingValues(horizontal = 4.dp)) {
        Text(tr(R.string.refine_edition), Modifier.weight(1f))
        val result = tr(R.string.refine_results) + " · " + count
        val spoken = if (count == 0 && base.isNotEmpty() && active > 0)
            tr(if (filters.multiple && base.none { it.originCount >= 2 }) R.string.multi_none else R.string.refine_empty)
            else result
        Text(result, Modifier.semantics { liveRegion = LiveRegionMode.Polite; contentDescription = spoken },
            color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
        Spacer(Modifier.width(6.dp))
        DisclosureMark(open)
    }
    if (active > 0) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val summary = if (open) active.toString() else listOfNotNull(
                tr(R.string.multi_only).takeIf { filters.multiple },
                tr(R.string.refine_unread).takeIf { filters.unread },
                tr(R.string.refine_saved).takeIf { filters.saved },
                tr(R.string.refine_followed).takeIf { filters.followed },
                label(filters.topic).takeIf { it.isNotBlank() },
                filters.language.uppercase().takeIf { it.isNotEmpty() },
                tr(filters.sort.label).takeIf { filters.sort != EditionSort.DEFAULT }
            ).joinToString(" · ")
            Text(tr(R.string.refine_active) + " · " + summary, Modifier.padding(vertical = 12.dp))
            TextButton({ change(Refinements()) }) {
                Text(tr(if (active == 1 && filters.multiple) R.string.all_stories else R.string.refine_reset))
            }
        }
        if (count == 0 && base.isNotEmpty()) {
            Text(tr(if (filters.multiple && base.none { it.originCount >= 2 }) R.string.multi_none else R.string.refine_empty))
        }
    }
    if (!open) return
    val languages = remember(base, filters.language) {
        (base.flatMap { it.sources }.filterNot { it.social }.map { it.lang } + filters.language + "").distinct().sorted()
    }
    val orders = EditionSort.entries.map { tr(it.label) }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(filters.multiple, { change(filters.copy(multiple = !filters.multiple)) },
            { Text(tr(R.string.multi_only)) })
        FilterChip(filters.unread, { change(filters.copy(unread = !filters.unread)) },
            { Text(tr(R.string.refine_unread)) })
        FilterChip(filters.saved, { change(filters.copy(saved = !filters.saved)) },
            { Text(tr(R.string.refine_saved)) })
        FilterChip(filters.followed, { change(filters.copy(followed = !filters.followed)) },
            { Text(tr(R.string.refine_followed)) })
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val selected = if (filters.topic in marketSectors) "Markets" else filters.topic
        EditionPicker(tr(R.string.refine_topic), ((topics.keys - marketSectors) + selected + "").sortedBy(::label),
            selected, ::label) { change(filters.copy(topic = it)) }
        if (selected == "Markets") {
            val sectors = (topics.keys + filters.topic).intersect(marketSectors)
            EditionPicker(label("Markets"), listOf("") + sectors.sortedBy(::label),
                filters.topic.takeIf { it in sectors }.orEmpty(), ::label) {
                change(filters.copy(topic = it.ifBlank { "Markets" }))
            }
        }
        EditionPicker(tr(R.string.refine_language), languages, filters.language, { it.uppercase() }) { value ->
            change(filters.copy(language = value))
        }
        EditionPicker(tr(R.string.refine_sort), orders, orders[filters.sort.ordinal]) {
            change(filters.copy(sort = EditionSort.entries[orders.indexOf(it)]))
        }
    }
}

@Composable
internal fun StoryDateline(story: Story) {
    val locale = LocalReaderResources.current.configuration.locales[0]
    val section = listOf(localCountry(story.country), story.topic).filter(String::isNotBlank).distinct()
    val colors = MaterialTheme.colorScheme
    val date = story.reportDate()
    Text(buildAnnotatedString {
        if (section.isNotEmpty()) {
            withStyle(SpanStyle(color = colors.primary, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)) {
                append(section.joinToString("  /  ").uppercase(locale))
            }
            if (date.isNotBlank()) append("   ·   ")
        }
        append(date)
    }, style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
}

@Composable
internal fun CardStatus(story: Story, profile: Profile, unfinished: Boolean = false) {
    val read = story.lastCursor(profile)
    val minutes = remember(story) { (story.cardSeconds() + 59) / 60 }
    val signal = remember(story) { story.signal() }
    val colors = MaterialTheme.colorScheme
    val evidence = tr(signal)
    val warning = signal == R.string.signal_conflict || signal == R.string.signal_correction
    val estimate = if (story.headlineOnly && story.summary.isBlank()) tr(R.string.headline_only)
        else tr(R.string.read_estimate, minutes)
    val status = listOfNotNull(
        if (story.saved(profile)) tr(R.string.refine_saved) else null,
        if (story.threadFollowed(profile)) tr(R.string.refine_followed) else null,
        when {
            unfinished -> tr(R.string.resume_story)
            read != null && read.version != story.readingVersion -> tr(R.string.refine_updated)
            else -> null
        }
    )
    Text(buildAnnotatedString {
        story.sources.firstOrNull()?.outlet?.takeIf(String::isNotBlank)?.let {
            withStyle(SpanStyle(color = colors.onSurface, fontWeight = FontWeight.SemiBold)) { append(it) }
            append(" · ")
        }
        withStyle(SpanStyle(color = if (warning) colors.error else colors.onSurfaceVariant)) { append(evidence) }
        append(" · $estimate")
        if (status.isNotEmpty()) {
            withStyle(SpanStyle(color = colors.primary)) { append(" · " + status.joinToString(" · ")) }
        }
    }, style = MaterialTheme.typography.labelMedium, color = colors.onSurfaceVariant)
}

@Composable
internal fun Story.reportDate(): String {
    val reports = sources.filter { !it.social && it.date == date }
    val day = displayDay(localDay())
    return when {
        reports.isEmpty() -> day
        reports.all { it.retrospective } -> {
            val incident = reports.map { it.occurrence_date }.filter { it.isNotBlank() }.distinct().singleOrNull()
            (incident?.let { displayDay(it) + " · " } ?: "") + tr(R.string.retrospective) + " · " + day
        }
        reports.all { it.update_only || it.retrospective } -> tr(R.string.update_only) + " · " + day
        else -> day
    }
}
