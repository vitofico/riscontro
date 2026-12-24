package io.theficos.riscontro

import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

@Composable
internal fun Detail(reader: Reader, screen: Screen, story: Story, open: (String) -> Unit) {
    val snapshot = screen.snapshot
    val profile = snapshot.profile
    val edition = snapshot.edition ?: return
    val archived = story.id in snapshot.archived.map { it.id }
    val saved = story.saved(profile)
    val followed = story.threadFollowed(profile)
    val related = edition.events.filter { it.id in story.timeline }.sortedBy { it.date }
    val evidence = (listOf(story) + related).flatMap { it.sources }.distinctBy { it.id }
    var question by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    val needsToken = edition.route != null && !edition.managed
    val answers = screen.answer?.takeIf { it.first == story.id }?.second
    LaunchedEffect(story.id, story.version) {
        if (!profile.paused) reader.edit(Edit("read", story.id, cursor = story.cursor()))
    }
    LifecycleResumeEffect(story.id, profile.paused) {
        val start = SystemClock.elapsedRealtime()
        onPauseOrDispose {
            if (!profile.paused) reader.dwell(snapshot.session?.id, story.interestKey(),
                ((SystemClock.elapsedRealtime() - start) / 1000).coerceAtMost(if (story.headlineOnly) 10L else 90L))
        }
    }
    val measure = if (LocalAppearance.current.narrow) 510.dp else 710.dp
    LazyColumn(Modifier.widthIn(max = measure).fillMaxWidth(), contentPadding = PaddingValues(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        item {
            Text(story.country + " · " + story.localDay(), color = MaterialTheme.colorScheme.primary)
            Text(story.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.headlineLarge)
            if (edition.live) {
                EvidenceLabel(story)
                Text((story.tags + story.places).distinct().joinToString(" · "), style = MaterialTheme.typography.labelLarge)
            }
            if (story.summary.isNotBlank()) Text(story.summary, Modifier.padding(top = 12.dp))
        }
        item {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(saved, { if (saved) reader.edit(*(story.aliases + story.id).map { Edit("saved", it, false) }.toTypedArray()) else reader.edit(Edit("saved", story.id, true)) },
                    { Text(tr(if (saved) R.string.unsave else R.string.save)) })
                FilterChip(followed, {
                    if (followed) reader.edit(*(story.thread + story.id).map { Edit("following", it, false) }.toTypedArray())
                    else reader.edit(Edit("following", story.id, true))
                }, { Text(tr(if (followed) R.string.unfollow else R.string.follow)) })
            }
        }
        if (story.id in profile.following) item {
            val confirmation = profile.rules[story.id]?.confirm == true
            FilterChip(confirmation, { reader.edit(Edit("confirmation", story.id, !confirmation)) },
                { Text(tr(R.string.wait_for_second)) })
            profile.rules[story.id]?.until?.let { Text(tr(R.string.follow_until, it)) }
        }
        story.match(profile)?.let { term -> item {
            Text(tr(R.string.matches_watch, term), style = MaterialTheme.typography.labelLarge)
        } }
        items(story.claims) { ClaimCard(it, evidence) }
        if (archived) item { Text(tr(R.string.archive)) }
        if (!archived && (!edition.live || edition.route != null)) {
            item {
                if (needsToken) Secret(token, { token = it }, R.string.token)
                if (edition.route != null) {
                    OutlinedTextField(question, { question = it.take(1000) }, Modifier.fillMaxWidth(),
                        label = { Text(tr(R.string.ask)) })
                }
                Button({
                    reader.generate(story, question, token)
                    token = ""
                }, enabled = !screen.busy && (!needsToken || token.isNotBlank())) {
                    Text(tr(when {
                        question.isNotBlank() -> R.string.send
                        edition.live && story.originCount < 2 -> R.string.read_source
                        else -> R.string.compare
                    }))
                }
            }
        }
        if (answers != null) {
            if (answers.isEmpty()) item { Text(tr(R.string.insufficient)) }
            items(answers) { ClaimCard(it, evidence) }
        }
        if (related.isNotEmpty()) item { Heading(R.string.timeline) }
        items(related) { other ->
            val relation = when (story.links.find { it.id == other.id }?.kind) {
                "background" -> R.string.background_story
                "follow-up" -> R.string.follow_story
                "reaction" -> R.string.reaction_story
                else -> R.string.timeline
            }
            OutlinedButton({ open(other.id) }, Modifier.fillMaxWidth()) {
                Text(tr(relation) + " · " + other.localDay() + " · " + other.title)
            }
        }
        item { Heading(R.string.sources) }
        items(story.sources) { source ->
            val context = LocalContext.current
            val url = source.url.toHttpUrlOrNull()?.takeIf {
                it.username.isEmpty() && it.password.isEmpty()
            }
            Column {
                Text(source.outlet + " · " + source.lang.uppercase(), fontWeight = FontWeight.Bold)
                if (source.byline.isNotBlank()) Text(source.byline)
                if (source.primary) Text(tr(R.string.institution), color = MaterialTheme.colorScheme.secondary)
                Text(source.title, style = MaterialTheme.typography.titleLarge)
                if (source.text.isNotBlank()) Text(source.text)
                if (url != null) TextButton({
                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url.toString()))
                        .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                }) { Text(tr(R.string.original)) }
            }
        }
    }
}

@Composable
private fun Heading(label: Int) {
    HorizontalDivider()
    Text(tr(label), Modifier.padding(top = 14.dp).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
}

@Composable
internal fun ClaimCard(claim: Claim, sources: List<Source>) {
    val label = when (claim.kind) {
        "agreement" -> R.string.agreement
        "disputed" -> R.string.disputed
        "emphasis" -> R.string.emphasis
        "uncertain" -> R.string.uncertain
        "correction" -> R.string.correction
        "answer" -> R.string.answer
        else -> R.string.overview
    }
    var expanded by remember(claim) { mutableStateOf(false) }
    val evidence = sources.filter { it.id in claim.sources }
    val description = tr(if (expanded) R.string.expanded else R.string.collapsed)
    ElevatedCard({ expanded = !expanded }, Modifier.fillMaxWidth().semantics { stateDescription = description }) {
        Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(tr(label), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            Text(claim.text)
            val institution = tr(R.string.institution)
            Text(evidence.joinToString(" · ") { if (it.primary) "${it.outlet} ($institution)" else it.outlet }, color = MaterialTheme.colorScheme.secondary)
            if (expanded) evidence.forEach {
                HorizontalDivider()
                if (it.primary) Text(institution)
                Text(it.outlet + " · " + it.title, fontWeight = FontWeight.Medium)
                Text(it.text)
            }
        }
    }
}

@Composable
internal fun EvidenceLabel(story: Story) {
    val labels = mutableListOf<String>()
    story.genre.takeIf { it.isNotBlank() }?.let { labels.add(it) }
    if (story.headlineOnly) labels.add(tr(R.string.headline_only))
    labels.add(tr(R.string.news_origins, story.originCount))
    labels.addAll(story.sources.map { it.lang.uppercase() }.distinct())
    Text(labels.joinToString(" · "), style = MaterialTheme.typography.labelMedium,
        color = MaterialTheme.colorScheme.secondary)
}
