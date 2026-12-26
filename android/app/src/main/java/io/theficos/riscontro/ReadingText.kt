package io.theficos.riscontro

import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.dp

// A summary can combine several reports. Never infer that its first outlet
// makes all selected words public.
internal val Story.canQuote get() = sources.isNotEmpty() && sources.all { it.aiEligible }

internal class Citation(val marker: String, val open: () -> Unit)

internal class PassageActions(val language: String, val draft: (String) -> Unit)

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReadingText(
    text: AnnotatedString, actions: PassageActions?, modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.bodyLarge, original: Boolean = false,
    citation: Citation? = null
) {
    val marked = if (citation == null) text else buildAnnotatedString {
        append(text)
        withStyle(SpanStyle(color = MaterialTheme.colorScheme.secondary, fontSize = 0.8.em,
            baselineShift = BaselineShift.Superscript)) { append("\u00a0" + citation.marker) }
    }
    var layout by remember(marked) { mutableStateOf<TextLayoutResult?>(null) }
    val references = if (citation == null) emptyList() else listOf(
        CustomAccessibilityAction(tr(R.string.article_citations) + " " + citation.marker) { citation.open(); true }
    )
    // Read-only fields support text selection but do not dispatch inline links.
    // Intercept only taps on a reference. Leave scrolling and long presses to Compose.
    val link = if (citation == null) modifier else modifier.pointerInput(marked, citation) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val result = layout ?: return@awaitEachGesture
            val radius = 24.dp.toPx()
            if ((text.length + 1 until marked.length).none {
                // Keep the entire 48 dp target inside the paragraph at line edges.
                val center = result.getBoundingBox(it).center
                val x = center.x.coerceIn(radius, maxOf(radius, size.width - radius))
                val y = center.y.coerceIn(radius, maxOf(radius, size.height - radius))
                kotlin.math.abs(x - down.position.x) <= radius && kotlin.math.abs(y - down.position.y) <= radius
            })
                return@awaitEachGesture
            val up = waitForUpOrCancellation(PointerEventPass.Initial)
            if (up != null && up.uptimeMillis - down.uptimeMillis < viewConfiguration.longPressTimeoutMillis &&
                (up.position - down.position).getDistance() <= viewConfiguration.touchSlop) citation.open()
        }
    }.fillMaxWidth().heightIn(min = 48.dp)
    if (actions == null) {
        SelectionContainer {
            Text(marked, link.semantics { customActions = references }, style = style, onTextLayout = { layout = it })
        }
        return
    }
    var value by remember(marked) { mutableStateOf(TextFieldValue(marked)) }
    // Never put bibliographic numbers in an explanation or question draft.
    val selection = text.text.substring(value.selection.min.coerceAtMost(text.length),
        value.selection.max.coerceAtMost(text.length)).trim()
    val focus = LocalFocusManager.current
    val choices = if (selection.isEmpty()) emptyList() else buildList {
        add(tr(R.string.passage_explain) to tr(R.string.deep_explain))
        if (original) add(tr(R.string.passage_translate) to tr(R.string.translate_prompt, languageName(actions.language)))
        add(tr(R.string.passage_ask) to tr(R.string.ask_prompt))
    }
    fun use(prompt: String): Boolean {
        focus.clearFocus()
        value = TextFieldValue(marked)
        actions.draft(quotePrompt(prompt, selection))
        return true
    }
    Column(Modifier.fillMaxWidth()
        .onFocusChanged { if (!it.hasFocus && !value.selection.collapsed) value = TextFieldValue(marked) }
        .focusGroup()) {
        BasicTextField(value, { value = it }, link.fillMaxWidth().semantics {
            customActions = references + choices.map { (name, prompt) -> CustomAccessibilityAction(name) { use(prompt) } }
        }, readOnly = true, textStyle = style.copy(color = LocalContentColor.current), onTextLayout = { layout = it })
        if (choices.isNotEmpty()) {
            // In a long paragraph place the tools just below the selection,
            // not after the last line several screens away.
            Surface(Modifier.offset {
                val result = layout ?: return@offset IntOffset.Zero
                val remaining = result.size.height - result.getCursorRect(value.selection.max).bottom.toInt()
                IntOffset(0, if (remaining > 100.dp.roundToPx()) 12.dp.roundToPx() - remaining else 0)
            }, color = MaterialTheme.colorScheme.surfaceContainer, shape = MaterialTheme.shapes.medium,
                shadowElevation = 3.dp) {
                FlowRow(Modifier.padding(horizontal = 4.dp)) {
                    for ((name, prompt) in choices) TextButton({ use(prompt) }) { Text(name) }
                }
            }
        }
    }
}
