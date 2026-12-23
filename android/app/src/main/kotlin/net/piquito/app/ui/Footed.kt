package net.piquito.app.ui

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.dp

/**
 * A page that scrolls over its action, which stays in sight at the bottom: under a list of six
 * models, Download was past a phone's lower edge (the S24, 1.2.0). With room to spare the action is
 * at the window's bottom where fill is, a phone's, whose thumb is there, else right after the
 * content; with more of the page under it, a hairline of sunk is over it. Where it would take more
 * than a third of the height, on a phone on its side or at a large text size, it ends the page and
 * scrolls with it.
 */
@Composable
fun Footed(
    fill: Boolean,
    /** Null where the page has nothing to do. */
    foot: (@Composable ColumnScope.() -> Unit)?,
    content: @Composable ColumnScope.() -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        var tall by remember { mutableIntStateOf(0) }
        val measured = Modifier.onSizeChanged { tall = it.height }
        val keep = tall * 3 <= constraints.maxHeight
        val s = rememberScrollState()
        val line = pk.sunk
        Column(Modifier.fillMaxSize()) {
            Column(
                Modifier.weight(1f, fill = fill)
                    .fillMaxWidth()
                    .scrollbar(rememberBar(s))
                    .verticalScroll(s)
            ) {
                content()
                if (foot != null && !keep) Column(measured.fillMaxWidth(), content = foot)
            }
            if (foot != null && keep)
                Column(
                    measured.fillMaxWidth().drawBehind {
                        if (s.canScrollForward)
                            drawRect(line, size = size.copy(height = 1.dp.toPx()))
                    },
                    content = foot,
                )
        }
    }
}
