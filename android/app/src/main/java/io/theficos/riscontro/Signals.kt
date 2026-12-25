package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

internal fun Story.signal(): Int = when {
    claims.any { it.kind == "disputed" } -> R.string.signal_conflict
    claims.any { it.kind == "correction" } -> R.string.signal_correction
    claims.any { it.kind == "uncertain" } -> R.string.signal_uncertain
    claims.any { claim -> claim.kind == "agreement" &&
        copy(sources = sources.filter { it.id in claim.sources }).originCount >= 2 } -> R.string.signal_agreement
    originCount >= 2 -> R.string.signal_multiple
    originCount == 1 -> R.string.signal_single
    sources.isNotEmpty() && sources.all { it.primary && !it.social } -> R.string.signal_direct
    else -> R.string.signal_unclear
}

@Composable
internal fun EvidenceSignal(story: Story, detail: Boolean) {
    val level = remember(story) { story.signal() }
    val color = when (level) {
        R.string.signal_conflict, R.string.signal_correction -> MaterialTheme.colorScheme.error
        R.string.signal_agreement, R.string.signal_multiple -> MaterialTheme.colorScheme.primary
        else -> MaterialTheme.colorScheme.secondary
    }
    val label = tr(R.string.signal_level) + " · " + tr(level)
    if (!detail) {
        Text(label, color=color, style=MaterialTheme.typography.labelLarge)
        return
    }
    var expanded by remember { mutableStateOf(false) }
    TextButton({ expanded = !expanded }, Modifier.fillMaxWidth().then(expandedState(expanded)),
        contentPadding = PaddingValues(0.dp)) {
        Text(label, Modifier.weight(1f), color=color)
        DisclosureMark(expanded)
    }
    if (expanded) {
        Text(tr(R.string.news_origins,story.originCount) + " · " + tr(R.string.signal_reports) + " " +
            story.sources.count { !it.social }, style=MaterialTheme.typography.labelLarge)
        Text(tr(R.string.signal_help), style=MaterialTheme.typography.bodyMedium)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SocialDesk(posts: List<Source>, stories: Map<String,Story>, explore: @Composable (Source) -> Unit = {}, open: (Story) -> Unit) {
    var visible by remember { mutableStateOf(false) }
    OutlinedButton({ visible = true }, Modifier.padding(horizontal=16.dp)) {
        Text(tr(R.string.signal_leads) + " · " + posts.size)
    }
    if (!visible) return
    var searching by remember { mutableStateOf("") }
    var lookup by remember { mutableStateOf("") }
    var query by remember { mutableStateOf("") }
    val results = remember(query,posts) {
        val terms = words(query).split(" ")
        posts.filter { post ->
            val text = words(post.outlet + " " + post.title)
            terms.all { it in text }
        }
    }
    val list = rememberLazyListState()
    LaunchedEffect(query) { list.scrollToItem(0) }
    ModalBottomSheet(onDismissRequest={ visible=false }, sheetState=rememberModalBottomSheetState(skipPartiallyExpanded=true)) {
        Column(Modifier.fillMaxWidth().padding(horizontal=16.dp)) {
            Text(tr(R.string.signal_leads),style=MaterialTheme.typography.titleLarge)
            OutlinedTextField(query,{query=it},Modifier.fillMaxWidth(),singleLine=true,
                label={Text(tr(R.string.signal_search))})
            LazyColumn(Modifier.weight(1f, fill=false),state=list,contentPadding=PaddingValues(vertical=12.dp),
                verticalArrangement=Arrangement.spacedBy(12.dp)) {
                item { Text(tr(R.string.signal_notice),style=MaterialTheme.typography.bodySmall) }
                if (results.isEmpty()) item { Text(tr(R.string.signal_empty)) }
                items(results,key={it.id}) { post ->
                    Card(Modifier.fillMaxWidth()) {
                        Column(Modifier.padding(14.dp)) {
                            Text(post.outlet+" · "+displayDay(post.date),style=MaterialTheme.typography.labelLarge,
                                color=MaterialTheme.colorScheme.primary)
                            Report(post,compact=true)
                            explore(post)
                            val links=post.related.mapNotNull(stories::get)
                            Text(tr(if (links.isEmpty()) R.string.signal_none else R.string.signal_related),
                                style=MaterialTheme.typography.labelMedium)
                            links.forEach { story ->
                                TextButton({ visible=false; open(story) }) { Text(story.title+" →") }
                            }
                            TextButton({
                                searching = if (searching == post.id) "" else post.id
                                lookup = ""
                            }) { Text(tr(R.string.signal_find)) }
                            if (searching == post.id) {
                                OutlinedTextField(lookup, { lookup = it }, Modifier.fillMaxWidth(),
                                    singleLine=true, label={ Text(tr(R.string.signal_find)) })
                                val term = words(lookup)
                                if (term.length >= 3) {
                                    val matches = remember(term, stories) {
                                        stories.values.asSequence().filter { story ->
                                            term in words(story.title) || story.sources.any { term in words(it.title) }
                                        }.take(5).toList()
                                    }
                                    if (matches.isEmpty()) Text(tr(R.string.signal_none))
                                    matches.forEach { story ->
                                        TextButton({ visible=false; open(story) }) { Text(story.title+" →") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            TextButton({ visible=false }) { Text(tr(R.string.close)) }
        }
    }
}
