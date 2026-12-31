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

@Composable
internal fun VerificationLine(check: FactCheck, references: Map<String, Source>, impact: String? = null,
    facts: (@Composable () -> Unit)? = null) {
    var open by remember(check) { mutableStateOf(false) }
    val feed = check.revision == 2
    val score = check.level?.takeIf { if (feed) it in 1..5 && (check.status == "scored" || check.status == "documented") else check.status == "scored" && it in 1..4 }
    val warning = check.status == "conflict" || check.status == "correction"
    val style = MaterialTheme.typography.bodyMedium
    Column {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            TextButton({ open = !open }, Modifier.expandedState(open), contentPadding = PaddingValues(0.dp)) {
                if (facts != null) {
                    Column(Modifier.weight(1f)) { facts() }
                    Spacer(Modifier.width(8.dp))
                    val reliability = tr(R.string.desk_reliability)
                    val label = when {
                        warning -> tr(check.labelId())
                        score != null -> "$reliability $score/5"
                        else -> tr(R.string.desk_unrated)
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
                        Text(score?.let { "$it/5" } ?: tr(R.string.desk_unrated),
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
        if (open) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (facts != null && score == null) Text(tr(R.string.desk_reliability) +
                if (warning) " · " + tr(R.string.desk_unrated) else "", style = MaterialTheme.typography.labelMedium)
            Text(check.fact, style = MaterialTheme.typography.titleMedium)
            if (feed && facts == null && warning) Text(tr(check.labelId()))
            if (feed && score == 2) Text(tr(R.string.desk_separate), style = style)
            else if (score != null) Text(tr(when (if (feed && score > 2) score - 1 else score) {
                1 -> R.string.verify_why1
                2 -> R.string.verify_why2
                3 -> R.string.verify_why3
                else -> R.string.verify_why4
            }), style = style)
            Text(tr(when (check.status) {
                "documented" -> R.string.verify_limits
                "unknown" -> R.string.verify_missing
                else -> R.string.verify_why
            }), style = style)
            for (proof in check.proofs) {
                val source = references[proof.source]?.takeIf { it.aiEligible } ?: continue
                val basis = proofLabel(proof.basis)
                if (source.url.isBlank()) Text(source.outlet)
                else if (proof.basis != "document" || check.status != "documented") OriginalLink(source, byline = true)
                Text(tr(basis) + if (proof.translated) " · " + tr(R.string.verify_translated) else "",
                    style = MaterialTheme.typography.labelMedium)
                Text(proof.passage, style = style)
            }
            if (feed) Text(tr(R.string.desk_through) + " " + displayDay(check.checked_at), style = MaterialTheme.typography.labelSmall)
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
