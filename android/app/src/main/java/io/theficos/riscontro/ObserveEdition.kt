package io.theficos.riscontro

import android.os.SystemClock
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.flow.collect

@Composable
internal fun ObserveEdition(list: LazyListState, exposures: Exposure) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(lifecycle, list, exposures) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            try {
                snapshotFlow {
                    val layout = list.layoutInfo
                    val visible = layout.visibleItemsInfo.mapNotNull { item ->
                        val start = maxOf(item.offset, layout.viewportStartOffset)
                        val end = minOf(item.offset + item.size, layout.viewportEndOffset)
                        if (item.size > 0 && end - start >= item.size * 0.65) item.key as? String else null
                    }.toSet()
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
