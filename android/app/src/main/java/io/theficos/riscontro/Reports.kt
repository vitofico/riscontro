package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.ZoneId

internal fun Source.reportDay(zone: ZoneId = ZoneId.systemDefault()): String =
    runCatching { Instant.parse(published_at).atZone(zone).toLocalDate().toString() }.getOrDefault(date)

internal fun Source.reportTime(): Instant? = if (update_only) null else
    runCatching { Instant.parse(published_at) }.getOrNull()
        ?: runCatching { LocalDate.parse(date).atStartOfDay().toInstant(ZoneOffset.UTC) }.getOrNull()

internal data class ReportFilter(
    val query: String = "",
    val language: String = "",
    val only: Boolean = false,
    val newest: Boolean = false
) {
    fun matching(reports: List<Source>): List<Source> {
        val terms = words(query).split(" ").filter(String::isNotEmpty)
        val matches = reports.filter {
            !it.social && (language.isEmpty() || it.lang == language) &&
                (!only || it.text.isNotBlank()) &&
                (terms.isEmpty() || words(it.outlet + " " + it.title).let { text -> terms.all { term -> term in text } })
        }
        return if (newest) matches.sortedByDescending { it.reportTime() } else matches
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReportTools(
    reports: List<Source>, matched: Int, filter: ReportFilter, update: (ReportFilter) -> Unit
) {
    var expanded by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth()) {
        TextButton({ expanded = !expanded }, Modifier.expandedState(expanded).fillMaxWidth(), contentPadding = PaddingValues(0.dp)) {
            Text(tr(R.string.reports_filters) + " · $matched / ${reports.size}",
                Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite })
            DisclosureMark(expanded)
        }
        if (expanded) {
            SearchField(filter.query, R.string.reports_query) { update(filter.copy(query = it)) }
            val languages = reports.map { it.lang }.filter(String::isNotBlank).distinct().sorted()
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (languages.size > 1) {
                    FilterChip(filter.language.isEmpty(), { update(filter.copy(language = "")) },
                        { Text(tr(R.string.reports_all)) })
                    languages.forEach { lang ->
                        FilterChip(filter.language == lang, { update(filter.copy(language = lang)) },
                            { Text(lang.uppercase()) })
                    }
                }
                FilterChip(filter.only, { update(filter.copy(only = !filter.only)) },
                    { Text(tr(R.string.reports_only)) })
                FilterChip(filter.newest, { update(filter.copy(newest = !filter.newest)) },
                    { Text(tr(R.string.reports_newest)) })
            }
        }
        if (matched == 0) Text(tr(R.string.reports_empty))
        if (filter != ReportFilter()) TextButton({ update(ReportFilter()) }) { Text(tr(R.string.reports_reset)) }
    }
}

@Composable
internal fun ReportCredit(source: Source, number: Int) {
    val labels = listOfNotNull(
        number.toString(), source.outlet,
        source.lang.uppercase(),
        displayDay(source.reportDay()),
        if (source.social) tr(R.string.reports_social) else null,
        if (source.primary) tr(R.string.institution) else null,
        if (source.local_only) tr(R.string.excluded_from_ai) else null
    )
    Text(labels.filter(String::isNotBlank).joinToString(" · "), style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant)
}
