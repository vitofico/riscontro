package io.theficos.riscontro

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun EditionList(
    list: LazyListState,
    title: String,
    busy: Boolean,
    refresh: () -> Job,
    exposure: Exposure? = null,
    stories: Map<String, String> = emptyMap(),
    modifier: Modifier = Modifier,
    content: LazyListScope.() -> Unit
) {
    val state = rememberPullToRefreshState()
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    val label = tr(R.string.refresh)
    // The pull indicator floats over the top cards. Avoid counting them
    // while the list is obscured, including during the return animation.
    if (exposure != null && !refreshing && state.distanceFraction == 0f)
        ObserveEdition(list, exposure, stories)

    fun requestRefresh(): Boolean {
        if (busy || refreshing) return false
        refreshing = true
        val job = refresh()
        scope.launch {
            try { job.join() } finally { refreshing = false }
        }
        return true
    }

    Box(modifier.fillMaxSize().pullToRefresh(
        isRefreshing = refreshing, state = state, enabled = !busy,
        onRefresh = { requestRefresh() }
    )) {
        LazyColumn(state = list, modifier = Modifier.fillMaxSize().semantics {
            paneTitle = title
            isTraversalGroup = true
            if (!busy && !refreshing) customActions = listOf(CustomAccessibilityAction(label, ::requestRefresh))
        }, content = content)
        PullToRefreshDefaults.Indicator(
            state = state, isRefreshing = refreshing, modifier = Modifier.align(Alignment.TopCenter)
        )
    }
}

// Keep the story keys and global indices stable when adding headers to the archive.
internal fun LazyListScope.editionStories(
    groups: Map<String,List<Story>>,
    key: (Story) -> String,
    row: @Composable (Int, Story) -> Unit
) {
    var offset = 0
    for ((day, stories) in groups) {
        if (day.isNotBlank()) stickyHeader(key = "archive-day-$day") { MapDay(day) }
        val start = offset
        itemsIndexed(stories, key = { _, story -> key(story) }) { index, story ->
            row(start + index, story)
        }
        offset += stories.size
    }
}
