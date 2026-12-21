package net.piquito.app.ui

import android.content.res.Configuration
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.coerceAtMost
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.offset
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import kotlin.math.roundToInt
import net.piquito.app.R

val Corner = RoundedCornerShape(Radius.radiusUi)
val CornerSm = RoundedCornerShape(Radius.radiusSm)

/**
 * The dot between a line's parts, after a no-break space, as strings.xml has it: a line that breaks
 * there ends with the dot rather than starting the next with it, as the setup's button began its
 * second line "· 624 MB" at 1.5 times the text size on a phone.
 */
const val DOT = " · "

/**
 * Hover and press as every control of the desktop's has them, a tint laid over its fill or what it
 * sits on (design/README.md): darker in light, lighter in dark, term's own on the strip. Keyboard
 * focus is a 2 dp ring, ink in light and plume in dark. No ripple: the desktop has none. A long
 * press, where a control has one, is Android's way to a row's other actions, which the desktop
 * keeps under the pointer. Held, while the menu it opened is up, it keeps its press, as every
 * menu's opener does (design/README.md, Hover and press), and as macOS's and Windows's menu titles
 * and pop-up buttons do: a recent row's menu lies under the row and over the next, and once the
 * finger was off, which of the two the menu would delete was unclear.
 */
@Composable
fun Modifier.control(
    shape: Shape,
    fill: Color = Color.Transparent,
    onTerm: Boolean = false,
    enabled: Boolean = true,
    role: Role = Role.Button,
    label: String? = null,
    held: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    /**
     * What a tap does, for TalkBack's "Double-tap to …", where the control's own words name it and
     * a label would replace them: the time keeps its time and says that a tap chooses seconds or
     * frames.
     */
    action: String? = null,
    onClick: () -> Unit,
): Modifier {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val hovered by source.collectIsHoveredAsState()
    val focused by source.collectIsFocusedAsState()
    val p = pk
    val tint =
        when {
            !enabled -> Color.Transparent
            pressed || held -> if (onTerm) p.tintTermPress else p.tintPress
            hovered -> if (onTerm) p.tintTerm else p.tint
            else -> Color.Transparent
        }
    return this.then(
            if (focused) Modifier.border(2.dp, if (onTerm) p.plume else p.focus, shape)
            else Modifier
        )
        .clip(shape)
        .background(fill)
        .background(tint)
        .hoverable(source, enabled)
        .then(
            if (onLongClick == null)
                Modifier.clickable(
                    source,
                    null,
                    enabled,
                    onClickLabel = action,
                    role = role,
                    onClick = onClick,
                )
            else
                Modifier.combinedClickable(
                    source,
                    null,
                    enabled,
                    onClickLabel = action,
                    role = role,
                    onLongClick = onLongClick,
                    onClick = onClick,
                )
        )
        .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier)
}

/**
 * The room a control takes back around itself, as CSS's negative margin does: laid out the size of
 * what it holds less horizontal on each side and top and bottom (vertical on both unless given),
 * drawn and touched whole, so that the strip's small buttons leave its lines as tall as their words
 * (app.css, .pk-speed, .pk-vol).
 */
fun Modifier.bleed(
    horizontal: Dp = 0.dp,
    vertical: Dp = 0.dp,
    top: Dp = vertical,
    bottom: Dp = vertical,
) = layout { measurable, constraints ->
    val h = horizontal.roundToPx()
    val t = top.roundToPx()
    val b = bottom.roundToPx()
    val p = measurable.measure(constraints.offset(2 * h, t + b))
    layout(p.width - 2 * h, p.height - t - b) { p.place(-h, -t) }
}

/**
 * The room a control hangs past the edge it is laid out on, at its start and its end, as type hangs
 * punctuation past the measure: laid out that much narrower, drawn and touched whole. An icon
 * button on an edge hangs its icon's inset (inkInset), so that its ink stands there at any text
 * size: from about 1.7 times it the inset is more than a phone's 16 dp edge, where a padding of the
 * edge less the inset would be under 0, which Compose refuses (the layout audit, 2026-11-01).
 */
fun Modifier.hang(start: Dp = 0.dp, end: Dp = 0.dp) = layout { measurable, constraints ->
    val s = start.roundToPx()
    val e = end.roundToPx()
    val p = measurable.measure(constraints.offset(s + e, 0))
    layout(p.width - s - e, p.height) { p.place(-s, 0) }
}

/**
 * A line of text as tall as CSS makes it where that is shorter than its font, as the desktop's
 * figure (64 px at 0.9) and wordmark (20 at 1) are: Compose keeps a line at least as tall as its
 * font's ascent and descent (ui-text 1.12: 64 sp at 0.9 em and at 1 em both 70 dp, at 1.2 em 77;
 * LinesTest), where CSS lets the letters overflow a shorter line evenly above and below. A single
 * line, in style.
 */
fun Modifier.cssLine(style: TextStyle) = layout { measurable, constraints ->
    val line =
        (if (style.lineHeight.isEm) style.fontSize.toPx() * style.lineHeight.value
            else style.lineHeight.toPx())
            .roundToInt()
    val p = measurable.measure(constraints.copy(minHeight = 0, maxHeight = Constraints.Infinity))
    layout(p.width, line) { p.place(0, (line - p.height) / 2) }
}

enum class Kind {
    Default,
    Primary,
    Ghost,
    Del,
}

/**
 * A button: sunk at rest, plume for the one a screen is for, ghost for one that waits its turn
 * (Stop), and sunk with the error's red for one that deletes (app.css, .pk-btn-del). 40 dp tall,
 * past the desktop's 32 for a finger, 48 large; a dimmed one is disabled. An icon before its words
 * or after them, 6 dp apart. Where the button is narrower than its words they wrap, each line
 * centred, and it grows to hold them 6 dp from its top and foot: kept to one line, their end was
 * cut, the setup's Download the English model · 624 MB at 1.3 times the text size on a phone. A
 * file's name (file) keeps to its line and gives up its middle instead, which keeps its extension,
 * as file names do everywhere in the app. Held while the menu it opened is up (control). Small, 32
 * dp and 13 sp, the desktop's .pk-btn-sm (28 px) and a little, as the names' chips (Chips), for a
 * model's offer on a line of its row in Manage models: a finger's touch is still 48, Compose
 * widening a smaller target's reach to the system's least.
 */
@Composable
fun PkButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: Kind = Kind.Default,
    large: Boolean = false,
    enabled: Boolean = true,
    trailing: ImageVector? = null,
    leading: ImageVector? = null,
    file: Boolean = false,
    held: Boolean = false,
    small: Boolean = false,
    /** what a screen reader says in its words' place, where they need saying what they are */
    label: String? = null,
    role: Role = Role.Button,
) {
    val p = pk
    val fill =
        when (kind) {
            Kind.Primary -> p.plume
            Kind.Default,
            Kind.Del -> p.sunk
            Kind.Ghost -> Color.Transparent
        }
    val ink =
        when (kind) {
            Kind.Primary -> p.onPlume
            Kind.Del -> p.err
            else -> p.ink
        }
    Row(
        modifier
            .alpha(if (enabled) 1f else 0.45f)
            .control(
                Corner,
                fill,
                enabled = enabled,
                role = role,
                label = label,
                held = held,
                onClick = onClick,
            )
            .heightIn(
                min =
                    when {
                        large -> 48.dp
                        small -> 32.dp
                        else -> 40.dp
                    }
            )
            .padding(
                horizontal = if (large) 18.dp else 12.dp,
                vertical = if (small) 4.dp else 6.dp,
            ),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
    ) {
        if (leading != null) Icon(leading, null, tint = ink, modifier = Modifier.size(16.dp))
        // measured after the icons, so that wrapping it leaves them their room
        Text(
            text,
            style =
                Type.ui.copy(
                    fontSize =
                        when {
                            large -> 15.sp
                            small -> 13.sp
                            else -> 14.sp
                        }
                ),
            color = ink,
            textAlign = TextAlign.Center,
            maxLines = if (file) 1 else Int.MAX_VALUE,
            overflow = if (file) TextOverflow.MiddleEllipsis else TextOverflow.Clip,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (trailing != null) Icon(trailing, null, tint = ink, modifier = Modifier.size(16.dp))
    }
}

/** An IconBtn's side (IconBtn): 40 dp, or more at a larger text size. */
@Composable
fun iconSide(): Dp = maxOf(40.dp, with(LocalDensity.current) { 14.sp.toDp() } * 1.4f + 12.dp)

/**
 * How far an IconBtn's icon's ink is from the button's side, for an icon whose ink starts units
 * into Feather's 24 grid on that side (the arrow back 4, the close cross 5, each with its stroke):
 * the 18 dp icon is in the middle of the button, 18 / 24 dp a unit. An icon on an edge hangs that
 * past it (hang), so that its ink stands there, not its box (design/README.md, On an edge).
 */
@Composable fun inkInset(units: Float): Dp = (iconSide() - 18.dp) / 2 + 18.dp * units / 24

/**
 * A button of an icon alone, its words for a reader and a long press: 40 dp square, and as big as a
 * PkButton's words make it beside it at a larger text size, their 14 sp line and 6 dp above and
 * below: at twice the text size Copy stayed 40 beside Share's 48.5 (2026-11-01).
 */
@Composable
fun IconBtn(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: Kind = Kind.Default,
    enabled: Boolean = true,
) {
    val p = pk
    val side = iconSide()
    Box(
        modifier
            .alpha(if (enabled) 1f else 0.45f)
            .control(
                Corner,
                if (kind == Kind.Ghost) Color.Transparent else p.sunk,
                enabled = enabled,
                label = label,
                onClick = onClick,
            )
            .size(side),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, null, tint = p.ink, modifier = Modifier.size(18.dp))
    }
}

/** Piquito in Archivo 700, and the beak's square after it on the line. */
@Composable
fun Wordmark(modifier: Modifier = Modifier, size: TextUnit = 20.sp) {
    val square = with(LocalDensity.current) { (size * 0.5f).toDp() }
    val gap = with(LocalDensity.current) { (size * 0.08f).toDp() }
    val style =
        TextStyle(
            fontFamily = Fonts.sans,
            fontWeight = FontWeight.W700,
            fontSize = size,
            lineHeight = 1.em,
            lineHeightStyle = CssLine,
            letterSpacing = (-0.03).em,
        )
    Row(modifier) {
        Text(
            "Piquito",
            style = style,
            color = pk.ink,
            modifier = Modifier.alignByBaseline().cssLine(style),
        )
        Spacer(Modifier.width(gap))
        Box(Modifier.size(square).alignBy { it.measuredHeight }.background(pk.beak))
    }
}

/**
 * Beside the file's name while it is at work until its progress shows: a ring in sunk, a quarter of
 * it ink-muted, turning. Not through the whole job: a frame each 16 ms is the CPU's and the
 * battery's, taken from the engine, and on the Pi 5 the desktop's 60 fps spinner took three
 * quarters of a core from its four threads, chapter 1 at 8.0x to the CLI's 13.4x, 14.2x without it
 * (364d3f0; design/README.md, Motion).
 */
@Composable
fun Spinner(modifier: Modifier = Modifier) {
    val p = pk
    val turn by
        rememberInfiniteTransition(label = "spin")
            .animateFloat(
                0f,
                360f,
                infiniteRepeatable(tween(900, easing = LinearEasing)),
                label = "turn",
            )
    Canvas(modifier.size(14.dp)) {
        val w = 2.dp.toPx()
        val r = Size(size.width - w, size.height - w)
        val at = Offset(w / 2, w / 2)
        drawArc(p.sunk, 0f, 360f, false, at, r, style = Stroke(w))
        drawArc(p.inkMuted, turn - 135f, 90f, false, at, r, style = Stroke(w))
    }
}

/**
 * A width for words, set at the default text size, grown as the app's 14 sp text is at the
 * system's, so that it holds as many letters at any size: 2.0 times the text size makes 14 sp 26
 * dp, and 160 dp 297.
 */
@Composable fun Dp.withText(): Dp = this * with(LocalDensity.current) { 14.sp.toDp() / 14.dp }

/**
 * The least that words keep beside the control they go with before it moves under them (Beside, the
 * work screen's header): 160 dp at the default text size, the three apps' floor (2026-10-31),
 * withText.
 */
@Composable fun wordsFloor(): Dp = 160.dp.withText()

/**
 * Words and the control they go with on one line, the control at its end, or right after the words
 * (follow), while the words keep least beside it, or their whole width where that is less; else the
 * control on a line of its own under them, at the end, as a dialog's buttons go under its words:
 * Manage models' rows and its foot, the start screen's top row, the strip's Locate…. Until then the
 * words wrap beside it.
 */
@Composable
fun Beside(
    modifier: Modifier = Modifier,
    least: Dp = wordsFloor(),
    gap: Dp = 16.dp,
    follow: Boolean = false,
    words: @Composable () -> Unit,
    control: @Composable () -> Unit,
) {
    Layout(
        {
            Box { words() }
            Box { control() }
        },
        modifier,
    ) { (w, k), c ->
        val kp = k.measure(c.copy(minWidth = 0, minHeight = 0))
        val room = c.maxWidth - kp.width - gap.roundToPx()
        if (room >= minOf(least.roundToPx(), w.maxIntrinsicWidth(Constraints.Infinity))) {
            val wp = w.measure(c.copy(minWidth = 0, minHeight = 0, maxWidth = room))
            val h = maxOf(wp.height, kp.height, c.minHeight)
            layout(c.maxWidth, h) {
                wp.place(0, (h - wp.height) / 2)
                kp.place(
                    if (follow) wp.width + gap.roundToPx() else c.maxWidth - kp.width,
                    (h - kp.height) / 2,
                )
            }
        } else {
            val wp = w.measure(c.copy(minWidth = 0, minHeight = 0))
            // the words keep the line the control would have given them, in
            // its middle, as beside it: the side's wordmark, alone on its
            // line at twice the text size, sat 7 dp above the work header's
            // line beside it (2026-11-01)
            val line = maxOf(wp.height, kp.height)
            val under = line + 8.dp.roundToPx()
            layout(c.maxWidth, under + kp.height) {
                wp.place(0, (line - wp.height) / 2)
                kp.place(c.maxWidth - kp.width, under)
            }
        }
    }
}

/**
 * A button that reads as a link (app.css, .pk-linkbtn): its words in ink, underlined, 500 14/20.
 * Its padding outside it holds its tint and its focus ring, 8 dp above and below where the
 * desktop's has 2, for a finger.
 */
@Composable
fun LinkButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Text(
        text,
        style = Type.ui.copy(lineHeight = 20.sp, textDecoration = TextDecoration.Underline),
        color = pk.ink,
        modifier =
            modifier
                .bleed(4.dp, 8.dp)
                .control(RoundedCornerShape(4.dp), onClick = onClick)
                .padding(horizontal = 4.dp, vertical = 8.dp),
    )
}

/**
 * What floats over a screen until it is done with, About's sheets and the recent list's question: a
 * dialog, so that a reader and the keys stay in it while it is up, in the middle of the window on
 * the desktop's scrim, not the system's darker dim, 24 dp in from its edges. Back, Esc and a tap
 * beside what it holds dismiss it; what it holds is floating.
 */
@Composable
fun Modal(onDismiss: () -> Unit, content: @Composable BoxScope.() -> Unit) {
    Follow.Held()
    Dialog(
        onDismiss,
        DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        val window = (LocalView.current.parent as? DialogWindowProvider)?.window
        SideEffect { window?.setDimAmount(0f) }
        Box(
            Modifier.fillMaxSize()
                .background(pk.scrim)
                .pointerInput(onDismiss) { detectTapGestures { onDismiss() } }
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(24.dp),
            contentAlignment = Alignment.Center,
            content = content,
        )
    }
}

/**
 * What a Modal holds: on the ground, with the shadow of what floats, the app's corners; a tap on it
 * is not one beside it.
 */
@Composable
fun Modifier.floating(): Modifier {
    val p = pk
    return this.shadow(12.dp, Corner).clip(Corner).background(p.ground).pointerInput(Unit) {
        detectTapGestures {}
    }
}

/**
 * A question before something is deleted, as a Modal: what, what it means, and its button in the
 * error's red after Cancel, which the keys start on where there are keys, so that Enter does not
 * delete. A safe question's (safe: the speaker model's download, app.js's ask with safe) is the one
 * asked for, in plume, and the keys start on it. Cancel first and the question's own button at the
 * end, where Android's dialogs put them (Material's: the dismissing action before the confirming
 * one), as the desktop's follow its system's (app.js, ask-btns: Cancel first on macOS and Linux,
 * last on Windows).
 */
@Composable
fun Confirm(
    title: String,
    text: String,
    yes: String,
    onYes: () -> Unit,
    onCancel: () -> Unit,
    safe: Boolean = false,
) {
    val p = pk
    val cancel = remember { FocusRequester() }
    val keys = hasKeys()
    Modal(onCancel) {
        Column(Modifier.widthIn(max = 400.dp).fillMaxWidth().floating().padding(24.dp)) {
            // balanced: at twice the text size a phone's 352 dp box left
            // "model?" alone under "Delete the English" (2026-11-01)
            Text(title, style = Type.ui.copy(lineBreak = LineBreak.Heading), color = p.ink)
            Text(
                text,
                style = Type.ui.copy(fontWeight = FontWeight.W400),
                color = p.ink,
                modifier = Modifier.padding(top = 8.dp),
            )
            Row(
                Modifier.fillMaxWidth().padding(top = 24.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
            ) {
                if (safe) {
                    PkButton(
                        stringResource(R.string.ask_cancel),
                        onCancel,
                        Modifier.widthIn(min = 80.dp),
                    )
                    PkButton(
                        yes,
                        onYes,
                        Modifier.widthIn(min = 80.dp).focusRequester(cancel),
                        kind = Kind.Primary,
                    )
                } else {
                    PkButton(
                        stringResource(R.string.ask_cancel),
                        onCancel,
                        Modifier.widthIn(min = 80.dp).focusRequester(cancel),
                        kind = Kind.Primary,
                    )
                    PkButton(yes, onYes, Modifier.widthIn(min = 80.dp), kind = Kind.Del)
                }
            }
        }
    }
    if (keys)
        LaunchedEffect(Unit) {
            withFrameNanos {}
            runCatching { cancel.requestFocus() }
        }
}

/**
 * A word that comes and goes at the screen's foot, on term, as the desktop's toast, and in dark its
 * 1 dp edge inside it (toastEdge, app.css .pk-toast): term there is one step above the ground,
 * which left it all but unseen.
 */
@Composable
fun Toast(text: String, modifier: Modifier = Modifier) {
    val p = pk
    Text(
        text,
        style = Type.ui,
        color = p.termInk,
        modifier =
            modifier
                // read by TalkBack as it appears, as a snackbar is: a toast said nothing to one
                .semantics { liveRegion = LiveRegionMode.Polite }
                .widthIn(max = 420.dp)
                .background(p.term, Corner)
                .border(1.dp, p.toastEdge, Corner)
                .padding(horizontal = 16.dp, vertical = 10.dp),
    )
}

/**
 * The desktop's menu: on the ground, its corners the app's, a ring of menuEdge (sunk in light; in
 * dark the toast's edge, where the shadow is lost on the ground) and the shadow of what floats, its
 * items 6 dp in from its sides and 2 apart (app.css, .pk-menu), and Material's 8 above and below
 * them; at most 420 dp wide, or 480 for the time menu's rates (.pk-menu.is-wide). Items are Item
 * and Check below. What opened it keeps its press while it is up (control, held).
 */
@Composable
fun Menu(
    expanded: Boolean,
    onDismiss: () -> Unit,
    gap: Dp = 6.dp,
    wide: Boolean = false,
    /**
     * How far toward the end it starts from its anchor's start: its button drawn past its box
     * (offset), its edge the button's; or back, less than 0, where from the anchor it would pass
     * the window's edge (Strip, Time).
     */
    shift: Dp = 0.dp,
    content: @Composable () -> Unit,
) {
    val p = pk
    if (expanded) Follow.Held()
    DropdownMenu(
        expanded = expanded,
        onDismissRequest = onDismiss,
        offset = DpOffset(shift, gap),
        shape = Corner,
        containerColor = p.ground,
        shadowElevation = 12.dp,
        border = BorderStroke(1.dp, p.menuEdge),
    ) {
        // never wider than the screen less its 16 dp edges: a long name, or the
        // wide times menu, had it flush with both sides (the Android sweep,
        // 2026-12-07)
        val room = LocalConfiguration.current.screenWidthDp.dp - 32.dp
        Column(
            Modifier.widthIn(
                    min = 240.dp.coerceAtMost(room),
                    max = minOf(if (wide) 480.dp else 420.dp, room),
                )
                .padding(horizontal = 6.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            content()
        }
    }
}

/**
 * A menu's item (app.css, .pk-mi): what it does, under it in mono the file it makes, or in its
 * words what it is (note, .pk-sub, as the model menu has it), and 16 dp after its words, on their
 * line, the key that does it too where there are keys (hint: KeyCap), or the check of the one
 * chosen of a menu's choices (selected, not null for a choice). A file too long for the menu gives
 * up its middle, which keeps its extension: from 1.5 times the text size, Share's five files had
 * lost theirs on a phone. At least 48 dp tall, Android's least for a finger, as Material's menu
 * items are: an item of one line was 35 to 40 (2026-11-01).
 */
@Composable
fun Item(
    text: String,
    sub: String?,
    hint: (@Composable () -> Unit)? = null,
    selected: Boolean? = null,
    note: AnnotatedString? = null,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val words = Type.ui.copy(lineHeight = 1.35.em)
    Row(
        Modifier.alpha(if (enabled) 1f else 0.45f)
            .control(
                CornerSm,
                enabled = enabled,
                role = if (selected != null) Role.RadioButton else Role.Button,
                onClick = onClick,
            )
            .then(
                if (selected != null) Modifier.semantics { this.selected = selected } else Modifier
            )
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(Modifier.weight(1f)) {
            Text(text, style = words, color = pk.ink)
            if (sub != null)
                Text(
                    sub,
                    style = Type.stamp.copy(lineHeight = 1.4.em),
                    color = pk.inkMuted,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                )
            if (note != null)
                Text(note, style = Type.small.copy(lineHeight = 1.4.em), color = pk.inkMuted)
        }
        if (hint != null) {
            val line = with(LocalDensity.current) { (words.fontSize * 1.35f).toDp() }
            Box(
                // on the words' first line where a second is under them: the versions'
                // check sat between their two
                Modifier.align(
                        if (sub != null || note != null) Alignment.Top
                        else Alignment.CenterVertically
                    )
                    .heightIn(min = line),
                contentAlignment = Alignment.Center,
            ) {
                hint()
            }
        }
    }
}

/**
 * Whether there are keys to press: a keyboard as the Googlebook's, or one given to a tablet or a
 * phone. A phone alone has none, and its menus say no keys.
 */
@Composable
fun hasKeys(): Boolean {
    val c = LocalConfiguration.current
    return c.keyboard == Configuration.KEYBOARD_QWERTY &&
        c.hardKeyboardHidden == Configuration.HARDKEYBOARDHIDDEN_NO
}

/**
 * Whether the screen is a finger's: no keyboard, and so no trackpad either, as on a phone or a
 * tablet, where the Googlebook has both, and a tablet's keyboard cover a trackpad with its keys.
 * The input devices cannot say it: a Tab S7 FE with no cover on lists sec_touchpad, a mouse among
 * its sources (2026-10-27). A finger's strip is a thumb's (Strip).
 */
@Composable fun byFinger(): Boolean = !hasKeys()

/**
 * A key to press beside its item, on a key's tone step: a lone < or > in the type of a shortcut
 * read as no key at all (app.css, .pk-key). 22 dp tall, or as tall as its key at a larger text
 * size: at 2.0 its 13 sp line is 25.
 */
@Composable
fun KeyCap(key: String) {
    Box(
        Modifier.heightIn(min = 22.dp)
            .widthIn(min = 22.dp)
            .background(pk.sunk, RoundedCornerShape(5.dp))
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            key,
            style = Type.stamp.copy(fontWeight = FontWeight.W500, lineHeight = 1.em),
            color = pk.ink,
            maxLines = 1,
        )
    }
}

/**
 * A menu's choice that stays: a box ticked or not, on its words' first line, and the words
 * (app.css, .pk-check).
 */
@Composable
fun Check(text: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    val p = pk
    Row(
        // its state to TalkBack: a checkbox's role without one read neither checked nor not
        Modifier.control(CornerSm, role = Role.Checkbox) { onChange(!checked) }
            .semantics { toggleableState = ToggleableState(checked) }
            .fillMaxWidth()
            // 48 dp at the least, as Item, its box still on its words' first line
            .heightIn(min = 48.dp)
            .wrapContentHeight()
            .padding(horizontal = 10.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            Modifier.padding(top = 1.dp)
                .size(16.dp)
                .background(if (checked) p.ink else Color.Transparent, RoundedCornerShape(3.dp))
                .border(1.5.dp, if (checked) p.ink else p.inkMuted, RoundedCornerShape(3.dp)),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) Icon(Icons.check, null, tint = p.ground, modifier = Modifier.size(12.dp))
        }
        Text(
            text,
            style = Type.ui.copy(fontWeight = FontWeight.W400, lineHeight = 1.35.em),
            color = p.ink,
        )
    }
}

/**
 * A group's name over its choices, the model menu's Transcript (app.css, .pk-menu-head): smaller
 * and quieter than a choice, 12/16 at 600 in ink-muted, at the choices' words' left edge (an Item's
 * 10 inside the menu's 6), 8 over it and 4 under it to the first choice's box.
 */
@Composable
fun MenuHead(text: String) {
    Text(
        text,
        style = Type.small.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.W600),
        color = pk.inkMuted,
        modifier =
            Modifier.fillMaxWidth()
                .padding(start = 10.dp, end = 10.dp, top = 8.dp, bottom = 4.dp)
                .semantics { heading() },
    )
}

/** Between a menu's groups, the line the platforms' own menus draw. */
@Composable
fun MenuLine() {
    Box(
        Modifier.padding(horizontal = 10.dp, vertical = 3.dp)
            .fillMaxWidth()
            .height(1.dp)
            .background(pk.sunk)
    )
}

/**
 * A menu's row of chips, the one chosen in ink (app.css, .pk-rates): the speeds, and the frame
 * rates. top is 8 dp where the chips open the menu, 2 under a choice they serve.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun <T> Rates(
    chips: List<Pair<String, T>>,
    chosen: (T) -> Boolean,
    label: String,
    top: Dp,
    onPick: (T) -> Unit,
) {
    val p = pk
    FlowRow(
        Modifier.padding(start = 10.dp, end = 10.dp, top = top, bottom = 8.dp)
            .semantics { contentDescription = label }
            .selectableGroup(),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for ((text, value) in chips) {
            val on = chosen(value)
            Text(
                text,
                style =
                    TextStyle(
                        fontFamily = Fonts.mono,
                        fontWeight = FontWeight.W400,
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                        lineHeightStyle = CssLine,
                        fontFeatureSettings = "tnum",
                    ),
                color = if (on) p.ground else p.ink,
                // one of a group, the one chosen selected (it was a button with no state)
                modifier =
                    Modifier.control(
                            CornerSm,
                            if (on) p.ink else p.surface,
                            role = Role.RadioButton,
                        ) {
                            onPick(value)
                        }
                        .semantics { selected = on }
                        .padding(horizontal = 7.dp, vertical = 4.dp),
            )
        }
    }
}

/**
 * Words said to a screen reader that the screen does not show as they happen: a transcription's
 * start, its quarters and its end (the desktop's, app.js, say). A live region of a pixel, made anew
 * for each (n), which TalkBack reads as it appears, as it reads a snackbar; the caller lets it go
 * after a while, so that someone moving through the screen does not meet it there.
 */
@Composable
fun Said(said: Pair<Int, String>?, modifier: Modifier = Modifier) {
    if (said == null) return
    key(said.first) {
        Box(
            modifier.size(1.dp).semantics {
                liveRegion = LiveRegionMode.Polite
                contentDescription = said.second
            }
        )
    }
}
