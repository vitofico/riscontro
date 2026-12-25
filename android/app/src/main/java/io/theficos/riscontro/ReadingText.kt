package io.theficos.riscontro

import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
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
import androidx.compose.ui.text.input.getSelectedText
import androidx.compose.ui.unit.dp

// A summary can combine several reports. Never infer that its first outlet
// makes all selected words public.
internal val Story.canQuote get() = sources.isNotEmpty() && sources.all { it.aiEligible }

internal class PassageActions(val language: String, val draft: (String) -> Unit)

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ReadingText(
    text: AnnotatedString, actions: PassageActions?, modifier: Modifier = Modifier,
    style: TextStyle = MaterialTheme.typography.bodyLarge, original: Boolean = false
) {
    if (actions == null) {
        SelectionContainer { Text(text, modifier, style = style) }
        return
    }
    var value by remember(text) { mutableStateOf(TextFieldValue(text)) }
    var layout by remember(text) { mutableStateOf<TextLayoutResult?>(null) }
    val selection = value.getSelectedText().text.trim()
    val focus = LocalFocusManager.current
    val choices = if (selection.isEmpty()) emptyList() else buildList {
        add(tr(R.string.passage_explain) to tr(R.string.deep_explain))
        if (original) add(tr(R.string.passage_translate) to tr(R.string.translate_prompt, languageName(actions.language)))
        add(tr(R.string.passage_ask) to tr(R.string.ask_prompt))
    }
    fun use(prompt: String): Boolean {
        focus.clearFocus()
        value = TextFieldValue(text)
        actions.draft(quotePrompt(prompt, selection))
        return true
    }
    Column(Modifier.fillMaxWidth()
        .onFocusChanged { if (!it.hasFocus && !value.selection.collapsed) value = TextFieldValue(text) }
        .focusGroup()) {
        BasicTextField(value, { value = it }, modifier.fillMaxWidth().semantics {
            customActions = choices.map { (name, prompt) -> CustomAccessibilityAction(name) { use(prompt) } }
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
