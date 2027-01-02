package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

internal fun FactCheck.labelId(): Int = when (status) {
    "documented" -> R.string.verify_documented
    "conflict" -> R.string.verify_conflict
    "correction" -> R.string.verify_correction
    "scored" -> when (level) {
        1 -> R.string.verify_one
        2 -> R.string.verify_two
        3 -> R.string.verify_three
        4 -> R.string.verify_four
        else -> R.string.verify_unknown
    }
    else -> R.string.verify_unknown
}

internal fun localTime(raw: String, locale: Locale, zone: ZoneId): String? = runCatching {
    OffsetDateTime.parse(raw).atZoneSameInstant(zone)
        .format(DateTimeFormatter.ofLocalizedDateTime(FormatStyle.MEDIUM, FormatStyle.SHORT).withLocale(locale))
}.getOrNull()

internal fun FactCheck.visibleComparison(s: Source): String? =
    comparison_passage.takeIf { text ->
        revision == 2 && status == "unknown" && proofs.isEmpty() && text.isNotBlank() &&
            s.id.isNotBlank() && s.id == difference.ifEmpty { comparison } && s.id != excerpt?.source &&
            s.aiEligible && !s.context_only && !s.retrospective && s.text == text && text.trim() != s.title.trim() &&
            s.url.toHttpUrlOrNull()?.let { it.isHttps && it.username.isEmpty() && it.password.isEmpty() } == true
    }

internal fun FactCheck.visibleExcerpt(sources: Sequence<Source>): Source? {
    val ref = excerpt ?: return null
    val supporting = status == "scored" && proofs.singleOrNull()?.let {
        it.source == ref.source && it.passage.isNotBlank() && ref.passage.contains(it.passage)
    } == true
    if (revision != 2 || !(supporting || status == "unknown" && proofs.isEmpty()) ||
        ref.source.isBlank() || ref.passage.isBlank()) return null
    return sources.firstOrNull { s ->
        s.id == ref.source && s.aiEligible && !s.context_only && !s.retrospective &&
            (if (supporting || ref.reason.isNotBlank()) s.text == ref.passage else s.text.startsWith(ref.passage)) && ref.passage.trim() != s.title.trim() &&
            s.url.toHttpUrlOrNull()?.let { it.isHttps && it.username.isEmpty() && it.password.isEmpty() } == true
    }
}

internal fun FactCheck.displayScore(missing: Boolean) = level?.takeUnless { missing }?.takeIf {
    if (revision == 2) it in 1..5 && (status == "scored" || status == "documented")
    else status == "scored" && it in 1..4
}

internal fun FactCheck.visibleDifference(events: List<Story>?): Source? {
    if (revision != 2 || status != "unknown" || difference.isBlank()) return null
    return events?.asSequence()?.flatMap { it.sources }?.firstOrNull {
        it.id == difference && it.aiEligible && !it.context_only && !it.retrospective &&
            it.url.toHttpUrlOrNull()?.let { url -> url.isHttps && url.username.isEmpty() && url.password.isEmpty() } == true
    }
}

internal fun FactCheck.gapId(contrast: Source?, visible: Source?): Int {
    if (revision != 2 || status != "unknown") return R.string.desk_unrated
    if (contrast != null) return R.string.desk_difference
    return when (gap) {
        "partial" -> R.string.desk_gap_partial
        "missing" -> if (visible != null && !excerpt?.reason.isNullOrBlank()) R.string.desk_gap_partial else R.string.desk_gap_missing
        "clipped" -> R.string.desk_gap_clipped
        "qualification" -> R.string.desk_gap_qualification
        "figure" -> R.string.desk_gap_figure
        "review" -> R.string.desk_gap_review
        else -> R.string.desk_unrated
    }
}

internal fun Source.hasOriginalLink() = aiEligible && !context_only &&
    url.toHttpUrlOrNull()?.let { it.username.isEmpty() && it.password.isEmpty() } == true

internal fun Source.hasExcerpt() = text.isNotBlank() && text.trim() != title.trim()

@Composable
internal fun VerificationLine(check: FactCheck, references: Map<String, Source>, impact: String? = null, headline: String? = null,
    events: List<Story>? = null, shownText: String? = null, scoped: Boolean = false,
    expandedOnly: Boolean = false, onExpanded: (Boolean) -> Unit = {}, facts: (@Composable () -> Unit)? = null) {
    var open by remember(check) { mutableStateOf(false) }
    val feed = check.revision == 2
    val excerpt = remember(check, references, events) {
        check.visibleExcerpt(events?.asSequence()?.flatMap { it.sources } ?: references.values.asSequence())
    }
    val external = feed && check.status == "scored" && check.excerpt != null
    val missing = external && excerpt == null
    val contrast = remember(check,events) { check.visibleDifference(events) }
    val gap = tr(check.gapId(contrast, excerpt))
    val score = check.displayScore(missing)
    val warning = check.status == "conflict" || check.status == "correction"
    val style = MaterialTheme.typography.bodyMedium
    Column {
        if (!expandedOnly) FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            TextButton({ open = !open; onExpanded(open) }, Modifier.expandedState(open), contentPadding = PaddingValues(0.dp)) {
                if (facts != null) {
                    Column(Modifier.weight(1f)) { facts() }
                    Spacer(Modifier.width(8.dp))
                    val reliability = tr(R.string.desk_reliability)
                    val label = when {
                        warning -> tr(check.labelId())
                        score != null -> "$reliability $score/5"
                        else -> gap
                    }
                    Text(label, Modifier.widthIn(max = 132.dp).semantics {
                        if (score == null) contentDescription = "$reliability · $label"
                    }, style = MaterialTheme.typography.labelMedium,
                        color = if (warning) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant)
                } else if (feed) {
                    Text(tr(R.string.desk_reliability))
                    Spacer(Modifier.width(8.dp))
                    Surface(shape = MaterialTheme.shapes.small,
                        color = if (score == null) MaterialTheme.colorScheme.surfaceVariant else MaterialTheme.colorScheme.primary) {
                        Text(if (warning) tr(check.labelId()) else score?.let { "$it/5" } ?: gap,
                            Modifier.padding(horizontal = 8.dp, vertical = 3.dp), style = MaterialTheme.typography.labelLarge)
                    }
                } else Text(tr(check.labelId()) + (score?.let { " · $it/4" } ?: ""))
                Spacer(Modifier.width(6.dp))
                DisclosureMark(open)
            }
            if (impact != null) Text(impact, Modifier.align(Alignment.CenterVertically),
                style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (check.status == "documented") {
                check.proofs.firstOrNull { it.basis == "document" }?.let { references[it.source] }
                    ?.takeIf { it.aiEligible }?.let { OriginalLink(it, byline = true) }
            }
        }
        if (check.detail.isNotBlank()) Text(tr(R.string.verify_detail) + " · " + check.detail, style = style)
        if (expandedOnly || open) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (!expandedOnly && feed && score == null && facts != null)
                Text(tr(R.string.desk_reliability), style = MaterialTheme.typography.labelMedium)
            if (scoped && score != null) Text(tr(R.string.desk_gap_scope), style = MaterialTheme.typography.titleSmall)
            if (check.fact != headline) Text(check.fact, style = MaterialTheme.typography.titleMedium)
            if (feed && facts == null && warning) Text(tr(check.labelId()))
            if (feed && score == 2) Text(tr(R.string.desk_separate), style = style)
            else if (score != null) Text(tr(when (if (feed && score > 2) score - 1 else score) {
                1 -> R.string.verify_why1
                2 -> R.string.verify_why2
                3 -> R.string.verify_why3
                else -> R.string.verify_why4
            }), style = style)
            val reason = if (contrast != null) tr(R.string.desk_difference_note) else check.excerpt?.reason?.takeIf { excerpt != null && it.isNotBlank() } ?: check.reason
            if (missing) Text(tr(R.string.verify_missing), style = style)
            else if (check.status == "unknown" && reason.isNotBlank()) Text(reason, style = style)
            else Text(tr(when (check.status) {
                "documented" -> R.string.verify_limits
                "unknown" -> R.string.verify_missing
                else -> R.string.verify_why
            }), style = style)
            if (!external && excerpt != null && check.excerpt != null) {
                Text(tr(R.string.desk_excerpt), style = MaterialTheme.typography.labelMedium)
                if (shownText?.trim()?.startsWith(check.excerpt.passage.trim()) != true) Text(check.excerpt.passage, style = style)
                OriginalLink(excerpt, byline = true)
            }
            if (feed && check.status == "unknown" && (contrast != null || check.comparison.isNotEmpty() && check.comparison != excerpt?.id)) {
                (contrast ?: references[check.comparison])?.takeIf { it.aiEligible && !it.context_only && !it.retrospective }?.let {
                    val passage = check.visibleComparison(it)
                    val heading = if (passage == null) tr(R.string.desk_compare_title)
                        else tr(R.string.desk_compare) + " · " + it.lang.uppercase()
                    Text(heading, style = MaterialTheme.typography.labelMedium)
                    Text(passage ?: it.title, style = style)
                    OriginalLink(it, byline = true)
                }
            }
            for (proof in check.proofs) {
                val source = (if (external) excerpt?.takeIf { it.id == proof.source } else references[proof.source])?.takeIf { it.aiEligible } ?: continue
                val basis = proofLabel(proof.basis)
                if (source.url.isBlank()) Text(source.outlet)
                else if (proof.basis != "document" || check.status != "documented") OriginalLink(source, byline = true)
                val language = LocalReaderResources.current.configuration.locales[0].language
                val note = when {
                    proof.translated -> " · " + tr(R.string.verify_translated)
                    source.lang.isNotBlank() && source.lang != language -> " · " + source.lang.uppercase()
                    else -> ""
                }
                Text(tr(basis) + note, style = MaterialTheme.typography.labelMedium)
                Text(proof.passage, style = style)
            }
            if (feed && check.checked_at.isNotBlank()) Text(tr(R.string.desk_through) + " " + displayDay(check.checked_at), style = MaterialTheme.typography.labelSmall)
            val locale = LocalReaderResources.current.configuration.locales[0]
            localTime(check.checked_at, locale, ZoneId.systemDefault())?.let { Text(it, style = MaterialTheme.typography.labelSmall) }
        }
    }
}

internal fun proofLabel(basis: String) = when (basis) {
    "document" -> R.string.verify_document
    "records" -> R.string.verify_records
    "imagery" -> R.string.verify_imagery
    "video" -> R.string.verify_video
    "witness" -> R.string.verify_witness
    "correction" -> R.string.verify_correction
    "opposed" -> R.string.verify_opposed
    else -> R.string.verify_report
}
