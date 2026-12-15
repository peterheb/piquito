package net.piquito.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.InlineTextContent
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.Placeholder
import androidx.compose.ui.text.PlaceholderVerticalAlign
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import net.piquito.app.Clips
import net.piquito.app.R
import net.piquito.app.Seg
import net.piquito.app.Speakers
import net.piquito.app.Voices

/*
 * Speakers recognized in other recordings, on the screen (PKT-48; Voices is their state), as the
 * desktop's window has them (ui/app.js, openCard, renderVoices, voicesShown): a mark after a
 * recognized name, a line that says once what it means, a speaker's card, and Saved speakers.
 */

/** The mark's size beside text of an em: the desktop's 11 px at its 15. */
private const val SPARK_SIZE = 0.73f

/** The mark's name among a text's inline content (speakerName, sparkInline). */
const val SPARK = "spark"

/**
 * The mark of a recognized name (app.js, ICON.spark), a four-pointed star beside text of size text,
 * in whole pixels: 55% of the ink, as the desktop's.
 */
@Composable
fun Spark(text: TextUnit = Type.ui.fontSize, modifier: Modifier = Modifier) {
    val side = with(LocalDensity.current) { (text.toPx() * SPARK_SIZE).roundToInt().toDp() }
    Icon(Icons.spark, null, tint = pk.ink.copy(alpha = 0.55f), modifier = modifier.size(side))
}

/**
 * The mark in a line of text, after a turn's name (speakerName): the text's inline content, a
 * square of the mark's size standing on the line's letters.
 */
@Composable
fun sparkInline(): Map<String, InlineTextContent> {
    val p = pk
    return remember(p) {
        mapOf(
            SPARK to
                InlineTextContent(
                    Placeholder(SPARK_SIZE.em, SPARK_SIZE.em, PlaceholderVerticalAlign.TextCenter)
                ) {
                    Icon(
                        Icons.spark,
                        null,
                        tint = p.ink.copy(alpha = 0.55f),
                        modifier = Modifier.fillMaxSize(),
                    )
                }
        )
    }
}

/**
 * The sentences that open a recognized speaker's first turn, by their place in rows: where the
 * name's mark stands (SpeakersView.marked).
 */
fun firstTurns(rows: List<Seg>, recognized: List<Int>): Set<Int> {
    val left = recognized.toMutableSet()
    val out = HashSet<Int>()
    for ((i, r) in rows.withIndex()) {
        if (left.isEmpty()) break
        val n = r.speaker ?: continue
        // a turn's first sentence: the one before it is another speaker's
        if (left.remove(n)) out.add(i)
    }
    return out
}

/**
 * Under the speakers' line, the first time a transcript has a recognized name: what the mark means
 * and where the people are, until Got it, once (Voices.seen; app.js, voicesShown). The words wrap,
 * and the two links stay whole, on their line or the next.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RecognizedLine(onOpen: () -> Unit, onGotIt: () -> Unit, modifier: Modifier = Modifier) {
    FlowRow(
        modifier,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalArrangement = Arrangement.spacedBy(0.dp),
    ) {
        Row(Modifier.padding(vertical = 2.dp)) {
            Spark(Type.small.fontSize, Modifier.alignBy { it.measuredHeight })
            Text(
                stringResource(R.string.voices_recd_line),
                style = Type.small,
                color = pk.inkMuted,
                modifier = Modifier.alignByBaseline().padding(start = 6.dp),
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            LinkButton(stringResource(R.string.voices_open), onOpen)
            LinkButton(stringResource(R.string.voices_got_it), onGotIt)
        }
    }
}

/**
 * A name's field in a dialog: sunk, 40 dp tall, the name chosen when it opens, so that typing
 * replaces it (the desktop's field.select()), with the keys once the dialog is up; Done on the
 * keyboard is the dialog's own button.
 */
@Composable
private fun NameField(
    value: TextFieldValue,
    onChange: (TextFieldValue) -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val p = pk
    var focused by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    val label = stringResource(R.string.speakers_name)
    BasicTextField(
        value = value,
        onValueChange = onChange,
        singleLine = true,
        textStyle = Type.ui.copy(fontWeight = FontWeight.W500, color = p.ink),
        cursorBrush = SolidColor(p.ink),
        keyboardOptions =
            KeyboardOptions(
                capitalization = KeyboardCapitalization.Words,
                autoCorrectEnabled = false,
                imeAction = ImeAction.Done,
            ),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
        modifier =
            modifier
                .focusRequester(focus)
                .onFocusChanged { focused = it.isFocused }
                .semantics { contentDescription = label },
        decorationBox = { field ->
            Box(
                Modifier.then(if (focused) Modifier.border(2.dp, p.focus, CornerSm) else Modifier)
                    .background(p.sunk, CornerSm)
                    .heightIn(min = 40.dp)
                    .padding(horizontal = 10.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                field()
            }
        },
    )
    LaunchedEffect(Unit) {
        withFrameNanos {}
        runCatching { focus.requestFocus() }
    }
}

/** The name, chosen. */
private fun chosen(name: String) = TextFieldValue(name, TextRange(0, name.length))

/**
 * A clip's button: Play, or Pause while it is the one playing (Clips). It opens its line, so its
 * ink stands on the line's edge, not its box (inkInset; the triangle starts 6 into Feather's grid).
 */
@Composable
private fun ClipButton(key: String, name: String, enabled: Boolean = true, path: () -> String?) {
    val context = LocalContext.current
    val on = Clips.playing == key
    IconBtn(
        if (on) Icons.pause else Icons.play,
        stringResource(if (on) R.string.voices_pause else R.string.voices_play, name),
        { Clips.toggle(context, key, path) },
        Modifier.hang(start = inkInset(6f)),
        kind = Kind.Ghost,
        enabled = enabled,
    )
}

/** Cancel, then the dialog's own button, at its end (Confirm; Material's order). */
@Composable
private fun Buttons(yes: String, onYes: () -> Unit, onCancel: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(top = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
    ) {
        PkButton(stringResource(R.string.ask_cancel), onCancel, Modifier.widthIn(min = 80.dp))
        PkButton(yes, onYes, Modifier.widthIn(min = 80.dp), kind = Kind.Primary)
    }
}

/** Who a name typed in a speaker's card could be. */
private class Offered(
    val name: String,
    /** the speaker of this transcript whose it is */
    val here: Int?,
)

/**
 * A speaker's card (app.js, openCard), from the pencil in the Speakers menu, Rename in Who's
 * speaking and the found speaker's own menu, as a Modal: whose it is, Play where their clip was
 * kept, to hear who is being named, and their name's field, the name chosen; under it what the name
 * typed does where that is more than a name (it joins another speaker, or the field is empty), and
 * who it could be, only while typing: the transcript's other named speakers, then the saved people.
 * A name touched there is the name given. Before 0.9.9 the dialog had the field alone.
 */
@Composable
fun SpeakerCard(
    /** the speaker, and the transcript's id, whose clip of them Play plays */
    n: Int,
    id: String,
    segments: List<Seg>,
    names: List<String>,
    /** what the field holds as it opens, where not the name: a screenshot's */
    typed: String? = null,
    onRename: (String) -> Unit,
    onCancel: () -> Unit,
) {
    val p = pk
    val res = LocalContext.current.resources
    val shown = Speakers.nameOf(res, names, n)
    var v by remember {
        mutableStateOf(typed?.let { TextFieldValue(it, TextRange(it.length)) } ?: chosen(shown))
    }
    val name = v.text.trim()
    val other = if (name.isEmpty()) null else Speakers.joinee(res, segments, names, n, name)
    val says =
        when {
            other != null ->
                stringResource(R.string.speakers_joins, Speakers.nameOf(res, names, other))
            name.isEmpty() && Speakers.given(names, n).isNotEmpty() ->
                stringResource(
                    R.string.speakers_unnames,
                    stringResource(R.string.speakers_default, n),
                )
            else -> null
        }
    val people = Voices.people
    val recognizing = Voices.offered && Voices.on
    // who it could be: the transcript's other named speakers, then the saved people, each once
    val offered =
        remember(name, shown, names, people, recognizing) {
            if (name == shown) emptyList()
            else {
                val all = ArrayList<Offered>()
                for (k in Speakers.present(segments)) {
                    val given = Speakers.given(names, k)
                    if (k != n && given.isNotEmpty() && all.none { it.name.equals(given, true) })
                        all.add(Offered(given, k))
                }
                if (recognizing)
                    for (q in people) if (all.none { it.name.equals(q.name, true) })
                        all.add(Offered(q.name, null))
                Voices.like(name, all.map { it.name }).mapNotNull { k ->
                    all.firstOrNull { it.name == k }
                }
            }
        }
    LaunchedEffect(Unit) { Voices.refresh() }
    DisposableEffect(Unit) { onDispose { Clips.stop() } }
    Modal(onCancel) {
        Column(Modifier.widthIn(max = 400.dp).fillMaxWidth().floating().padding(24.dp)) {
            Row(Modifier.semantics(mergeDescendants = true) { heading() }) {
                Mark(n, Type.ui.fontSize)
                Text(
                    stringResource(R.string.speakers_card_title),
                    Modifier.alignByBaseline(),
                    style = Type.ui,
                    color = p.ink,
                )
            }
            Row(
                Modifier.padding(top = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (n in Voices.heard) ClipButton("heard $n", shown) { Voices.heardWav(id, n) }
                NameField(v, { v = it }, { onRename(v.text) }, Modifier.weight(1f))
            }
            if (says != null)
                Text(
                    says,
                    style = Type.small,
                    color = p.inkMuted,
                    modifier = Modifier.padding(top = 8.dp),
                )
            if (offered.isNotEmpty())
                Column(Modifier.padding(top = 4.dp).bleed(horizontal = 10.dp)) {
                    for (o in offered) Suggestion(o) { onRename(o.name) }
                }
            Buttons(stringResource(R.string.speakers_rename_do), { onRename(v.text) }, onCancel)
        }
    }
}

/**
 * One of the card's names to give: a speaker of this transcript's with their mark, and "in this
 * transcript" after the name where the two fit on a line, under it where they do not (large text, a
 * long language), neither cut for the other; a saved person's by their name alone.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Suggestion(o: Offered, onClick: () -> Unit) {
    val p = pk
    Box(
        Modifier.control(CornerSm, onClick = onClick)
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (o.here == null)
            Text(
                o.name,
                style = Type.ui.copy(fontWeight = FontWeight.W500, lineHeight = 20.sp),
                color = p.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        else
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(2.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                Marked(o.here, o.name)
                Text(
                    stringResource(R.string.speakers_same_here),
                    style = Type.small,
                    color = p.inkMuted,
                )
            }
    }
}

/**
 * A name asked for, as a Modal: a saved person's new one (SavedSpeakers), its field with the name
 * chosen, and under it what the name typed does where that is more than a name (says).
 */
@Composable
private fun NameDialog(
    title: String,
    name: String,
    says: (String) -> String?,
    yes: String,
    onDone: (String) -> Unit,
    onCancel: () -> Unit,
) {
    val p = pk
    var v by remember { mutableStateOf(chosen(name)) }
    Modal(onCancel) {
        Column(Modifier.widthIn(max = 400.dp).fillMaxWidth().floating().padding(24.dp)) {
            Text(title, style = Type.ui, color = p.ink)
            NameField(
                v,
                { v = it },
                { onDone(v.text) },
                Modifier.padding(top = 16.dp).fillMaxWidth(),
            )
            says(v.text)?.let {
                Text(
                    it,
                    style = Type.small,
                    color = p.inkMuted,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
            Buttons(yes, { onDone(v.text) }, onCancel)
        }
    }
}

/**
 * Saved speakers (app.js, renderVoices), from the Speakers menu, the names' line and the line that
 * explains the mark: what it is for; the people by name, each with Play, the transcripts they speak
 * in, and a menu (Rename, Voices, Forget); a search once they are more than a glance; at the foot,
 * under the list, whether speakers are recognized at all, and Forget all. A person's Voices are the
 * ways they were heard, each with the recording it came from and Remove. Rename to another person's
 * name makes the two one, which the dialog says first. A phone's sheet under Material's compact
 * width, else a Modal, as Manage models is.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SavedSpeakers(compact: Boolean, onClose: () -> Unit) {
    val p = pk
    /** whose voices are shown, by id; null for the people */
    var of by rememberSaveable { mutableStateOf<String?>(null) }
    var renaming by remember { mutableStateOf<Voices.Person?>(null) }
    var forgetting by remember { mutableStateOf<Voices.Person?>(null) }
    var forgettingAll by rememberSaveable { mutableStateOf(false) }
    val person = of?.let { id -> Voices.people.firstOrNull { it.id == id } }
    val res = LocalContext.current.resources
    LaunchedEffect(Unit) { Voices.refresh() }
    DisposableEffect(Unit) { onDispose { Clips.stop() } }
    val panel =
        @Composable { top: Dp, edge: Dp ->
            Column(Modifier.fillMaxWidth()) {
                Column(
                    Modifier.weight(1f, fill = false)
                        .fillMaxWidth()
                        .scrolls()
                        .padding(start = edge, end = edge, top = top, bottom = 12.dp)
                ) {
                    if (person != null)
                        VoicesOf(person) {
                            Clips.stop()
                            of = null
                        }
                    else
                        People(
                            onRename = { renaming = it },
                            onVoices = {
                                Clips.stop()
                                of = it.id
                            },
                            onForget = { forgetting = it },
                        )
                }
                Line()
                Column(Modifier.padding(start = edge, end = edge, top = 4.dp, bottom = 20.dp)) {
                    if (person == null)
                        Box(Modifier.bleed(horizontal = 10.dp)) {
                            Check(stringResource(R.string.voices_toggle), Voices.on) {
                                Voices.set(it)
                            }
                        }
                    Row(
                        Modifier.fillMaxWidth().padding(top = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        if (person == null && Voices.people.isNotEmpty())
                            PkButton(
                                stringResource(R.string.voices_delete_all),
                                { forgettingAll = true },
                                Modifier.widthIn(min = 80.dp),
                                kind = Kind.Del,
                            )
                        Box(Modifier.weight(1f))
                        PkButton(
                            stringResource(R.string.sheet_close),
                            onClose,
                            Modifier.widthIn(min = 80.dp),
                        )
                    }
                }
            }
        }
    if (compact) {
        val sheet = rememberModalBottomSheetState(skipPartiallyExpanded = true)
        // the sheet opened at the height of what it had then: the people listed
        // while it was still rising, or a person's voices in their place, ran
        // past the screen's foot with Close (the Android sweep, 2026-12-07), so
        // it is raised again to its content's height whenever that changes
        var tall by remember { mutableStateOf(0) }
        LaunchedEffect(tall) {
            if (tall > 0 && sheet.targetValue != SheetValue.Hidden) sheet.show()
        }
        ModalBottomSheet(
            onDismissRequest = onClose,
            sheetState = sheet,
            containerColor = p.ground,
            contentColor = p.ink,
            scrimColor = p.scrim,
            dragHandle = { BottomSheetDefaults.DragHandle(color = p.inkMuted) },
        ) {
            Box(Modifier.onSizeChanged { tall = it.height }) { panel(0.dp, 16.dp) }
        }
    } else
        Modal(onClose) {
            Box(Modifier.widthIn(max = 440.dp.withText()).fillMaxWidth().floating()) {
                panel(24.dp, 24.dp)
            }
        }
    renaming?.let { q ->
        NameDialog(
            stringResource(R.string.speakers_rename_title, q.name),
            q.name,
            says = { v ->
                Voices.other(v, q)?.let { o -> res.getString(R.string.voices_merges, o.name) }
            },
            stringResource(R.string.speakers_rename_do),
            onDone = { v ->
                renaming = null
                Voices.rename(q, v)
            },
            onCancel = { renaming = null },
        )
    }
    forgetting?.let { q ->
        Confirm(
            stringResource(R.string.voices_delete_title, q.name),
            stringResource(R.string.voices_delete_text),
            stringResource(R.string.voices_forget),
            onYes = {
                forgetting = null
                if (of == q.id) of = null
                Voices.forget(q)
            },
            onCancel = { forgetting = null },
        )
    }
    if (forgettingAll)
        Confirm(
            stringResource(R.string.voices_delete_all_title),
            stringResource(R.string.voices_delete_all_text),
            stringResource(R.string.voices_delete_all),
            onYes = {
                forgettingAll = false
                Voices.forgetAll()
            },
            onCancel = { forgettingAll = false },
        )
}

/** The people: the title, what this is, a search past six, and each person's row. */
@Composable
private fun People(
    onRename: (Voices.Person) -> Unit,
    onVoices: (Voices.Person) -> Unit,
    onForget: (Voices.Person) -> Unit,
) {
    val p = pk
    val people = Voices.people
    var query by rememberSaveable { mutableStateOf("") }
    val q = query.trim().lowercase()
    val shown = if (q.isEmpty()) people else people.filter { q in it.name.lowercase() }
    Text(
        stringResource(R.string.voices_title),
        style = Type.ui,
        color = p.ink,
        modifier = Modifier.semantics { heading() },
    )
    Text(
        stringResource(if (people.isEmpty()) R.string.voices_none else R.string.voices_intro),
        style = Type.small,
        color = p.inkMuted,
        modifier = Modifier.padding(top = 4.dp),
    )
    if (people.size > 6) {
        val label = stringResource(R.string.voices_search)
        BasicTextField(
            value = query,
            onValueChange = { query = it },
            singleLine = true,
            textStyle = Type.ui.copy(fontWeight = FontWeight.W400, color = p.ink),
            cursorBrush = SolidColor(p.ink),
            keyboardOptions =
                KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search),
            modifier =
                Modifier.padding(top = 12.dp).fillMaxWidth().semantics {
                    contentDescription = label
                },
            decorationBox = { field ->
                Row(
                    Modifier.background(p.sunk, CornerSm)
                        .heightIn(min = 40.dp)
                        .padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.search, null, tint = p.inkMuted, modifier = Modifier.size(16.dp))
                    Box(Modifier.weight(1f)) {
                        if (query.isEmpty())
                            Text(
                                label,
                                style = Type.ui.copy(fontWeight = FontWeight.W400),
                                color = p.inkMuted,
                            )
                        field()
                    }
                }
            },
        )
    }
    if (shown.isNotEmpty())
        Column(Modifier.padding(top = 12.dp)) {
            for (who in shown) {
                Line()
                Row(
                    Modifier.fillMaxWidth().padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Clip(who.voices.firstOrNull(), who.name)
                    Column(Modifier.weight(1f)) {
                        Text(
                            who.name,
                            style = Type.ui,
                            color = p.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (who.transcripts > 0)
                            Text(
                                pluralStringResource(
                                    R.plurals.voices_in,
                                    who.transcripts,
                                    who.transcripts,
                                ),
                                style = Type.small,
                                color = p.inkMuted,
                            )
                    }
                    var open by remember { mutableStateOf(false) }
                    Box {
                        IconBtn(
                            Icons.dots,
                            stringResource(R.string.voices_more, who.name),
                            { open = true },
                            // the last dot's ink on the row's end (Icons.dots: 3.6 from it)
                            Modifier.hang(end = inkInset(3.6f)),
                            kind = Kind.Ghost,
                        )
                        Menu(open, { open = false }) {
                            Item(stringResource(R.string.voices_rename), null) {
                                open = false
                                onRename(who)
                            }
                            Item(stringResource(R.string.voices_voices), null) {
                                open = false
                                onVoices(who)
                            }
                            Item(stringResource(R.string.voices_forget), null) {
                                open = false
                                onForget(who)
                            }
                        }
                    }
                }
            }
            Line()
        }
}

/**
 * One person's voices: back to the people, whose they are, and each voice with Play, the recording
 * it came from and Remove, which the last one has dimmed (a person is at least a voice). Remove
 * beside the words where it fits, under them at the end where it does not (Beside); a file's name
 * gives up its end past two lines (Compose cuts a middle in a single line alone).
 */
@Composable
private fun VoicesOf(q: Voices.Person, onBack: () -> Unit) {
    val p = pk
    Row(
        Modifier.bleed(horizontal = 8.dp)
            .control(CornerSm, onClick = onBack)
            .heightIn(min = 40.dp)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(Icons.back, null, tint = p.ink, modifier = Modifier.size(16.dp))
        Text(stringResource(R.string.voices_back), style = Type.ui, color = p.ink)
    }
    Text(
        q.name,
        style = Type.ui,
        color = p.ink,
        modifier = Modifier.padding(top = 8.dp).semantics { heading() },
    )
    Text(
        stringResource(R.string.voices_of_about, q.name),
        style = Type.small,
        color = p.inkMuted,
        modifier = Modifier.padding(top = 4.dp),
    )
    Column(Modifier.padding(top = 12.dp)) {
        for (s in q.voices) {
            Line()
            Beside(
                Modifier.fillMaxWidth().padding(vertical = 6.dp),
                words = {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Clip(s, q.name)
                        Text(
                            if (s.file.isEmpty()) stringResource(R.string.voices_from_gone)
                            else stringResource(R.string.voices_from, s.file),
                            style = Type.ui.copy(fontWeight = FontWeight.W400),
                            color = p.ink,
                            maxLines = if (s.file.isEmpty()) Int.MAX_VALUE else 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                },
            ) {
                PkButton(
                    stringResource(R.string.voices_remove),
                    { Voices.remove(s, q) },
                    Modifier.widthIn(min = 80.dp),
                    enabled = q.voices.size > 1,
                )
            }
        }
        Line()
    }
}

/** A saved voice's Play, dimmed where its clip is not on this phone. */
@Composable
private fun Clip(s: Voices.Voice?, name: String) {
    val id = s?.id ?: ""
    ClipButton("voice $id", name, enabled = s?.audio == true) { Voices.voiceWav(id) }
}

/** Between the rows, the line a menu draws between its groups (MenuLine), across. */
@Composable
private fun Line() {
    Box(Modifier.fillMaxWidth().height(1.dp).background(pk.sunk))
}
