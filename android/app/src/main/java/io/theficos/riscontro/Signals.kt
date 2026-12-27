package io.theficos.riscontro

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics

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
internal fun EvidenceSignal(story: Story) {
    val level = remember(story) { story.signal() }
    val color = when (level) {
        R.string.signal_conflict, R.string.signal_correction -> MaterialTheme.colorScheme.error
        R.string.signal_agreement, R.string.signal_multiple -> MaterialTheme.colorScheme.primary
        else -> MaterialTheme.colorScheme.secondary
    }
    val label = tr(R.string.signal_level) + " · " + tr(level)
    var expanded by remember { mutableStateOf(false) }
    TextButton({ expanded = !expanded }, Modifier.fillMaxWidth().expandedState(expanded),
        contentPadding = PaddingValues(0.dp)) {
        Text(label, Modifier.weight(1f), color=color)
        DisclosureMark(expanded)
    }
    if (expanded) {
        Text(tr(R.string.news_origins,story.originCount) + " · " + tr(R.string.signal_reports) + " " +
            story.sources.count { !it.social }, style=MaterialTheme.typography.labelLarge)
        val context = (listOf(story.genre) + story.tags + story.places + story.sources.map { it.lang.uppercase() })
            .filter(String::isNotBlank).distinct()
        if (context.isNotEmpty()) Text(context.joinToString(" · "), style = MaterialTheme.typography.labelLarge)
        Text(tr(R.string.signal_help), style=MaterialTheme.typography.bodyMedium)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SocialDesk(posts: List<Source>, stories: Map<String, Story>, explore: @Composable (Source) -> Unit,
    dismiss: () -> Unit, open: (Story) -> Unit) {
    var searching by remember { mutableStateOf("") }
    var lookup by remember { mutableStateOf("") }
    var filters by remember { mutableStateOf(LeadFilters()) }
    var expanded by remember { mutableStateOf(false) }
    fun update(next: LeadFilters) {
        filters = next
        searching = ""
        lookup = ""
    }
    val results = remember(filters, posts, stories) { filters.results(posts, stories) }
    val list = rememberLazyListState()
    LaunchedEffect(filters) { list.scrollToItem(0) }
    ModalBottomSheet(onDismissRequest=dismiss, sheetState=rememberModalBottomSheetState(skipPartiallyExpanded=true)) {
        Column(Modifier.fillMaxWidth().padding(horizontal=16.dp)) {
            Text(tr(R.string.signal_leads),style=MaterialTheme.typography.titleLarge)
            LazyColumn(Modifier.weight(1f, fill=false),state=list,contentPadding=PaddingValues(vertical=12.dp),
                verticalArrangement=Arrangement.spacedBy(12.dp)) {
                item {
                    SearchField(filters.query, R.string.signal_search) { update(filters.copy(query = it)) }
                    Row(Modifier.fillMaxWidth()) {
                        TextButton({ expanded = !expanded }, Modifier.weight(1f).expandedState(expanded)) {
                            Text(tr(R.string.lead_filters))
                            DisclosureMark(expanded)
                        }
                        TextButton({ update(LeadFilters()) }, Modifier.weight(1f), enabled = filters != LeadFilters()) {
                            Text(tr(R.string.lead_reset))
                        }
                    }
                    Text(tr(R.string.lead_count, results.size, posts.size),
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.labelLarge)
                }
                if (expanded) item { LeadOptions(posts, filters, ::update) }
                item { Text(tr(R.string.signal_notice),style=MaterialTheme.typography.bodySmall) }
                if (results.isEmpty()) item { Text(tr(R.string.signal_empty)) }
                items(results, key = { it.post.id }) { (post, links, others) ->
                    Card(Modifier.fillMaxWidth()) {
                        Column(Modifier.padding(14.dp)) {
                            Text(post.outlet+" · "+displayDay(post.date),style=MaterialTheme.typography.labelLarge,
                                color=MaterialTheme.colorScheme.primary)
                            Report(post,compact=true)
                            explore(post)
                            others.forEach { other ->
                                Text(other.outlet,style=MaterialTheme.typography.labelLarge)
                                Report(other,compact=true)
                            }
                            Text(tr(if (links.isEmpty()) R.string.signal_none else R.string.signal_related),
                                style=MaterialTheme.typography.labelMedium)
                            links.forEach { story ->
                                TextButton({ dismiss(); open(story) }) { Text(story.title+" →") }
                            }
                            TextButton({
                                searching = if (searching == post.id) "" else post.id
                                lookup = ""
                            }) { Text(tr(R.string.signal_find)) }
                            if (searching == post.id) {
                                SearchField(lookup, R.string.signal_find) { lookup = it }
                                val term = words(lookup)
                                if (term.length >= 3) {
                                    val matches = remember(term, stories) {
                                        stories.values.asSequence().filter { story ->
                                            term in words(story.title) || story.sources.any { term in words(it.title) }
                                        }.take(5).toList()
                                    }
                                    if (matches.isEmpty()) Text(tr(R.string.signal_none))
                                    matches.forEach { story ->
                                        TextButton({ dismiss(); open(story) }) { Text(story.title+" →") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            TextButton(dismiss) { Text(tr(R.string.close)) }
        }
    }
}

@Composable
private fun LeadOptions(posts: List<Source>, filters: LeadFilters, update: (LeadFilters) -> Unit) {
    val accounts = remember(posts) { posts.map { it.outlet }.filter { it.isNotBlank() }.distinct().sorted() }
    val feeds = remember(posts) { posts.map { it.lang }.filter { it.isNotBlank() }.distinct().sorted() }
    Column(Modifier.fillMaxWidth()) {
        SettingSwitch(tr(R.string.group_signals),filters.grouped,true) { update(filters.copy(grouped=it)) }
        LeadMenu(filters.account, listOf("" to tr(R.string.lead_account)) + accounts.map { it to it }) {
            update(filters.copy(account = it))
        }
        LeadMenu(filters.language, listOf("" to tr(R.string.lead_language)) + feeds.map { it to it.uppercase() }) {
            update(filters.copy(language = it))
        }
        LeadMenu(filters.links, listOf(
            LeadLinks.Any to tr(R.string.lead_related),
            LeadLinks.Linked to tr(R.string.lead_linked),
            LeadLinks.Unlinked to tr(R.string.lead_unlinked)
        )) { update(filters.copy(links = it)) }
        LeadMenu(filters.order, listOf(
            LeadOrder.Feed to tr(R.string.lead_order),
            LeadOrder.Newest to tr(R.string.lead_newest),
            LeadOrder.Oldest to tr(R.string.lead_oldest)
        )) { update(filters.copy(order = it)) }
    }
}

@Composable
private fun <T> LeadMenu(current: T, options: List<Pair<T, String>>, change: (T) -> Unit) {
    var show by remember { mutableStateOf(false) }
    Box {
        OutlinedButton({ show = true }, Modifier.fillMaxWidth().expandedState(show)) {
            // A refresh may remove the last matching account or feed language.
            Text(options.find { it.first == current }?.second ?: current.toString(), Modifier.weight(1f))
            DisclosureMark(show)
        }
        DropdownMenu(show, { show = false }) {
            options.forEach { (value, label) ->
                DropdownMenuItem({ Text(label) }, onClick = {
                    show = false
                    change(value)
                }, modifier = Modifier.semantics { selected = current == value })
            }
        }
    }
}
