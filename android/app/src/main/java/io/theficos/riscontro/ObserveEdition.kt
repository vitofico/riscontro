package io.theficos.riscontro

import android.os.SystemClock
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.collect

// Rows are keyed by event, while skips are learned per story.
@Composable
internal fun ObserveEdition(list: LazyListState, exposures: Exposure, stories: Map<String, String>) {
    val ids by rememberUpdatedState(stories)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val window = androidx.compose.ui.platform.LocalWindowInfo.current
    LaunchedEffect(lifecycle, list, exposures, window.isWindowFocused) {
        if (!window.isWindowFocused) {
            exposures.reset()
            return@LaunchedEffect
        }
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            try {
                snapshotFlow {
                    val layout = list.layoutInfo
                    val visible = layout.visibleItemsInfo.mapNotNullTo(mutableSetOf()) { item ->
                        val id = ids[item.key] ?: return@mapNotNullTo null
                        val start = maxOf(item.offset, layout.viewportStartOffset)
                        val end = minOf(item.offset + item.size, layout.viewportEndOffset)
                        if (exposures.qualifies(id, end - start, item.size)) id else null
                    }
                    visible to list.isScrollInProgress
                }.collect { (ids, scrolling) ->
                    exposures.observe(ids, SystemClock.elapsedRealtime(), scrolling)
                }
            } finally {
                exposures.reset()
            }
        }
    }
}
