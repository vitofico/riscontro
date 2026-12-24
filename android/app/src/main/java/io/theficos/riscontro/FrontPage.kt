package io.theficos.riscontro

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
internal fun EditionHeading(day: LocalDate, since: LocalDate?, minutes: Int?, onMinutes: (Int) -> Unit) {
    val locale = ReaderResources.current.configuration.locales[0]
    val date = DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL).withLocale(locale)
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
        HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.onSurface)
        Text(day.format(date), Modifier.padding(vertical = 8.dp).semantics { heading() },
            style = MaterialTheme.typography.titleLarge)
        if (minutes != null) {
            Text(if (since == null) tr(R.string.digest_help) else tr(R.string.catchup_help, since.format(date)),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (choice in listOf(5, 10, 20)) {
                    FilterChip(minutes == choice, { onMinutes(choice) }, { Text(tr(R.string.minutes, choice)) })
                }
            }
        }
        HorizontalDivider()
    }
}
