package net.piquito.app.ui

import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import net.piquito.app.Download
import net.piquito.app.Earlier
import net.piquito.app.Mark
import net.piquito.app.Models
import net.piquito.app.Offer
import net.piquito.app.Passage
import net.piquito.app.R
import net.piquito.app.Ranked
import net.piquito.app.Redo
import net.piquito.app.mbIn

/**
 * A passage where the model likely failed, between the transcript's rows (the desktop's app.js,
 * passageHtml; the 1.0 mock PhoneAgain): its time in mono, then how much speech it wrote nothing
 * for, or how long it wrote too few words or the same ones over and over, and Try another model,
 * which opens Transcribe again on it. Between dashed rules, not a row: Find and the list's rows
 * count sentences alone. Its time plays from there, as a row's does.
 */
@Composable
fun MarkRow(m: Mark, time: String, column: Dp?, onPlay: () -> Unit, onTry: () -> Unit) {
    val p = pk
    val rule = p.inkMuted
    val what =
        stringResource(
            when (m.kind) {
                "gap" -> R.string.mark_gap
                "sparse" -> R.string.mark_sparse
                else -> R.string.mark_loop
            },
            clock(m.length),
        )
    val dashed = Modifier.drawBehind {
        val dash = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 3.dp.toPx()))
        val w = 1.dp.toPx()
        drawLine(rule, Offset(0f, w / 2), Offset(size.width, w / 2), w, pathEffect = dash)
        drawLine(
            rule,
            Offset(0f, size.height - w / 2),
            Offset(size.width, size.height - w / 2),
            w,
            pathEffect = dash,
        )
    }
    val stamp =
        @Composable { mod: Modifier ->
            Text(
                time,
                style = Type.stamp.copy(fontFeatureSettings = "tnum"),
                color = p.inkMuted,
                modifier = mod.control(CornerSm, onClick = onPlay),
            )
        }
    val words =
        @Composable { mod: Modifier ->
            Column(
                mod.then(dashed).padding(vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                val says =
                    @Composable { m: Modifier ->
                        Text(
                            what,
                            style = Type.body.copy(fontSize = 15.sp),
                            color = p.inkMuted,
                            modifier = m,
                        )
                    }
                // without the rows' time column, the time leads the line, as on iOS and the desktop
                if (column == null)
                    Row {
                        stamp(Modifier.alignByBaseline())
                        Text(
                            "\u00A0· ",
                            style = Type.body.copy(fontSize = 15.sp),
                            color = p.inkMuted,
                            modifier = Modifier.alignByBaseline(),
                        )
                        says(Modifier.weight(1f).alignByBaseline())
                    }
                else says(Modifier)
                Text(
                    stringResource(R.string.mark_try),
                    style = Type.body.copy(fontSize = 15.sp, fontWeight = FontWeight.W500),
                    color = p.ink,
                    modifier =
                        Modifier.control(CornerSm, role = Role.Button, onClick = onTry)
                            .heightIn(min = 44.dp)
                            .padding(vertical = 10.dp),
                )
            }
        }
    // the time beside the words where the rows have their times in a column (Rows)
    if (column != null)
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 6.dp)) {
            Box(Modifier.width(column).padding(top = 12.dp)) { stamp(Modifier) }
            Box(Modifier.width(ROW_GUTTER))
            words(Modifier.weight(1f))
        }
    else words(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp))
}

/** The gap between a row's time and its text in a column (Screens.kt, Rows' GUTTER). */
private val ROW_GUTTER = 46.dp

/** What Transcribe again asks of the screen (MainActivity). */
class AgainActions(
    /**
     * Run it: the model chosen, here; the language picked, "" where it is the one heard (a model
     * left to hear it hears each chunk's own, app.js, redoGo); the whole recording, or the mark's
     * passage alone; and for the whole recording, whether it is written clean (the Transcript
     * switch; false where the sheet offers none).
     */
    val go: (o: Offer, language: String, whole: Boolean, clean: Boolean) -> Unit,
    /** The model chosen downloaded first, for this run alone (Downloads, only). */
    val download: (Offer) -> Unit,
    val cancelDownload: () -> Unit,
    val retryDownload: () -> Unit,
    val close: () -> Unit,
)

/**
 * Transcribe again (the 1.0 review's sheet; iOS's AgainSheet): the language, from a mark the
 * passage or the whole recording, for the whole recording the Transcript switch where a model for
 * the language writes clean (Redo.styles), the models for the language as the core ranks them for
 * it (Models.ranked) less the one that made the transcript in its own way (Redo.models), as setup's
 * cards with their accuracy and speed, the first one here chosen; what happens to the transcript
 * shown; and at the foot Cancel and Transcribe, or Download and transcribe for a model not here,
 * whose download the sheet shows and then runs. mark null: the transcript's menu's, the whole
 * recording alone. Android's frame: a Material bottom sheet, its title at its start, closed by
 * back, a swipe or a tap outside.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AgainSheet(
    mark: Mark?,
    offers: List<Offer>,
    /** the model that made the transcript */
    made: String,
    /** whether it wrote it clean (Transcriber.clean) */
    madeClean: Boolean,
    /** the language of its words, "" where it is not known */
    said: String,
    download: Download?,
    /** the passage being heard */
    hearing: Boolean,
    compact: Boolean,
    a: AgainActions,
    /** The catalog ranked for languages (Models.ranked). */
    rank: (List<String>) -> List<Ranked>,
) {
    val p = pk
    val context = LocalContext.current
    val res = context.resources
    val guess = remember(offers) { Redo.start(offers, said) }
    var lang by remember { mutableStateOf(guess) }
    var whole by remember { mutableStateOf(mark == null) }
    var more by remember { mutableStateOf(false) }
    var pick by remember { mutableStateOf<String?>(null) }
    // the Transcript switch, on the transcript's own way to begin with
    var clean by remember { mutableStateOf(madeClean) }
    // a download asked for here: once its model is here, it runs (app.js, redoDownload)
    var waiting by remember { mutableStateOf<String?>(null) }
    val ranked = remember(lang, offers, rank) { rank(listOf(lang)) }
    val writes = { name: String -> offers.find { it.name == name }?.clean == true }
    val styles = Redo.styles(ranked, whole, writes)
    val modelsFor = { c: Boolean -> Redo.models(ranked, made, styles, c, madeClean, writes) }
    val models = modelsFor(clean)
    // what the run is asked: clean only where the switch is offered (app.js, redoGo)
    val asked = styles && clean
    val offer = { r: Ranked -> offers.find { it.name == r.name } }
    // the person's pick, else the first here, by the core's order, else its first
    val chosen =
        models.find { it.name == pick }
            ?: models.find { offer(it)?.have == true }
            ?: models.firstOrNull()
    val chosenOffer = chosen?.let(offer)
    val dl = download?.takeIf { it.name == waiting }
    val going = dl != null || hearing
    LaunchedEffect(waiting, offers, download) {
        val w = waiting ?: return@LaunchedEffect
        val o = offers.find { it.name == w }
        if (o?.have == true) {
            waiting = null
            a.go(o, if (lang != guess) lang else "", whole, asked)
        } else if (download?.name != w) waiting = null // cancelled, or gone
    }
    // closed while its download goes, the download goes with it (app.js, closeRedo); not while a
    // passage is heard, which is a few seconds
    val close = {
        if (!hearing) {
            if (dl != null) a.cancelDownload()
            a.close()
        }
    }
    PkSheet(compact, close) { edge ->
        Column(
            Modifier.fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(start = edge, end = edge, bottom = Space.space4)
        ) {
            SheetTitle(stringResource(R.string.redo_title))
            // the sheet's parts 24 apart (space-4), 16 under its title
            // (space-3) as iOS's under its bar: what to hear again, the models
            // under their heading (8, space-2), the cards 8 apart and their
            // link 16 under them, and the note with the button 16 under it
            var open by remember { mutableStateOf(false) }
            val language = stringResource(R.string.redo_language)
            Box(Modifier.padding(top = Space.space3)) {
                LanguagesLine(language, chip = true) {
                    Box {
                        // its 48 to a finger 7 over and under the chip, outside the
                        // row (bleed), so the chip's own edge is the 24 over Model
                        Row(
                            Modifier.bleed(vertical = 7.dp)
                                .heightIn(min = 48.dp)
                                .alpha(if (going) 0.45f else 1f)
                                .control(
                                    RoundedCornerShape(999.dp),
                                    enabled = !going,
                                    held = open,
                                    label = "$language, ${Redo.name(lang)}",
                                ) {
                                    open = true
                                }
                                .padding(vertical = 7.dp)
                                .background(p.sunk, RoundedCornerShape(999.dp))
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                Redo.name(lang),
                                style = Type.ui.copy(fontSize = 15.sp),
                                color = p.ink,
                            )
                            Icon(Icons.down, null, tint = p.ink, modifier = Modifier.size(14.dp))
                        }
                        Menu(open, { open = false }) {
                            for (c in Redo.languages(offers)) Item(
                                Redo.name(c),
                                null,
                                selected = c == lang,
                                hint =
                                    if (c == lang)
                                        ({
                                            Icon(
                                                Icons.check,
                                                null,
                                                tint = p.ink,
                                                modifier = Modifier.size(16.dp),
                                            )
                                        })
                                    else null,
                            ) {
                                open = false
                                lang = c
                                more = false
                                pick = null
                            }
                        }
                    }
                }
            }
            // the mark's passage or the whole recording, 24 over the models' label
            if (mark != null)
                TwoWay(
                    stringResource(R.string.redo_passage),
                    stringResource(R.string.redo_whole),
                    secondOn = whole,
                    onPick = { whole = it },
                    modifier = Modifier.padding(bottom = Space.space4),
                    enabled = !going,
                    description = res.getString(R.string.redo_scope),
                )
            // the way the whole recording is written, where the desktop has it
            // beside the language: on a phone a row of its own, its name in the
            // language's column and its switch at the chip's edge. Under the
            // passage | whole recording switch where there is one, so that
            // choosing Whole recording adds it below the finger rather than
            // moving that switch down.
            if (styles) {
                val transcript = stringResource(R.string.models_transcript)
                Row(
                    // 16 under the line or switch over it (space-3, its own
                    // control; their band is 24) and 24 over the models' label
                    Modifier.fillMaxWidth().bleed(top = 8.dp).padding(bottom = Space.space4),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        transcript,
                        style = Type.small,
                        color = p.inkMuted,
                        modifier = Modifier.weight(1f),
                    )
                    TwoWay(
                        stringResource(R.string.models_verbatim),
                        stringResource(R.string.models_clean),
                        secondOn = clean,
                        onPick = { c ->
                            if (c != clean) {
                                clean = c
                                // the same model the other way, where it is offered: the
                                // change of mind the switch is for (app.js, data-style)
                                if (modelsFor(c).any { it.name == made }) pick = made
                                more = false
                            }
                        },
                        modifier = Modifier.width(IntrinsicSize.Max),
                        enabled = !going,
                        description = transcript,
                    )
                }
            }
            // 24 under the language line or the switch (space-4), theirs, less
            // the 1.5 the heading keeps over its letters (24.4 and 24.0; 25.9
            // and 25.5 with it)
            GroupLabel(stringResource(R.string.redo_models), Modifier.bleed(top = 1.5.dp))
            val shown = Redo.shown(models, chosen?.name, more)
            Column(
                Modifier.padding(top = 8.dp).selectableGroup().semantics {
                    contentDescription = res.getString(R.string.redo_models)
                },
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (models.isEmpty())
                    Text(
                        stringResource(R.string.redo_none, Redo.name(lang)),
                        style = Type.small,
                        color = p.inkMuted,
                    )
                for (r in shown) {
                    val o = offer(r) ?: continue
                    ModelChoice(
                        o,
                        on = r.name == chosen?.name,
                        enabled = !going,
                        onTap = { pick = r.name },
                    ) {
                        RankLine(r, tag = false)
                    }
                }
                val left = models.size - shown.size
                if (left > 0 && !going)
                    // the list's 8 and 5 more, the link's line over its letters
                    // making the rest: 17.5 under the cards
                    LinkButton(
                        stringResource(R.string.redo_more, left),
                        { more = true },
                        Modifier.padding(top = 5.dp),
                    )
            }
            // the transcript shown: that it is kept, and by whom it was made
            val maker =
                offers.find { it.name == made }?.let { Models.label(res, it.key) }
                    ?: made.substringAfterLast('/').removeSuffix(".pkf")
            // its way said where the whole recording may be written the other
            Text(
                stringResource(
                    when {
                        mark != null && !whole -> R.string.redo_kept_now_passage
                        styles && writes(made) ->
                            if (madeClean) R.string.redo_kept_now_clean
                            else R.string.redo_kept_now_verbatim
                        else -> R.string.redo_kept_now
                    },
                    maker,
                ),
                style = Type.body.copy(fontSize = 14.sp),
                color = p.inkMuted,
                // the link's line and the note's own make up the rest: 24 ink
                // to ink from the models' part
                modifier = Modifier.padding(top = 16.dp),
            )
            // 16 less the note's line under its letters: 17.5 to the buttons
            Box(Modifier.fillMaxWidth().padding(top = 12.dp)) {
                when {
                    hearing ->
                        Text(
                            stringResource(R.string.redo_hearing),
                            style = Type.body.copy(fontSize = 15.sp),
                            color = p.inkMuted,
                            modifier = Modifier.heightIn(min = 48.dp).padding(vertical = 12.dp),
                        )
                    dl != null -> {
                        val failed = dl.step == "failed"
                        Column(verticalArrangement = Arrangement.spacedBy(Space.space3)) {
                            Text(
                                when {
                                    failed ->
                                        stringResource(
                                            R.string.download_stopped_at,
                                            mbIn(res, dl.got),
                                            mbIn(res, dl.total),
                                        )
                                    dl.step == "checking" ->
                                        stringResource(R.string.download_checking)
                                    else ->
                                        stringResource(
                                            R.string.manage_downloading,
                                            sizeOf(res, dl.got),
                                            sizeOf(res, dl.total),
                                        )
                                },
                                style =
                                    Type.body.copy(fontSize = 15.sp, fontFeatureSettings = "tnum"),
                                color = p.inkMuted,
                            )
                            Row(
                                Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                            ) {
                                PkButton(
                                    stringResource(R.string.download_cancel),
                                    {
                                        waiting = null
                                        a.cancelDownload()
                                    },
                                )
                                if (failed)
                                    PkButton(
                                        stringResource(R.string.download_try_again),
                                        a.retryDownload,
                                        kind = Kind.Primary,
                                    )
                            }
                        }
                    }
                    // Android's: the action filled at the end, Cancel before it
                    else ->
                        Row(
                            Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                        ) {
                            PkButton(stringResource(R.string.ask_cancel), close)
                            PkButton(
                                stringResource(
                                    if (chosenOffer != null && !chosenOffer.have)
                                        R.string.redo_download_go
                                    else R.string.redo_go
                                ),
                                {
                                    val o = chosenOffer ?: return@PkButton
                                    if (o.have)
                                        a.go(o, if (lang != guess) lang else "", whole, asked)
                                    else {
                                        waiting = o.name
                                        a.download(o)
                                    }
                                },
                                kind = Kind.Primary,
                                enabled = chosenOffer != null,
                                leading = if (chosenOffer?.have == false) Icons.download else null,
                            )
                        }
                }
            }
        }
    }
}

/**
 * Earlier versions (the desktop's app.js, versionsMenu; the 1.0 review's sheet): the transcript
 * shown, then those Transcribe again replaced, newest first, each a choice row with its model, and
 * Clean where it was written so, when it was made and the passages heard again in it; one tapped is
 * shown in its place, which is kept where it was (Engine.useVersion). Android's frame: no close
 * button, back, a swipe or a tap outside closes it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VersionsSheet(
    made: String,
    /** whether the transcript shown was written clean (Transcriber.clean) */
    madeClean: Boolean,
    passages: List<Passage>,
    earlier: List<Earlier>,
    offers: List<Offer>,
    compact: Boolean,
    onPick: (Int) -> Unit,
    onClose: () -> Unit,
) {
    val p = pk
    val context = LocalContext.current
    val res = context.resources
    val nameOf = { m: String ->
        offers.find { it.name == m }?.let { Models.label(res, it.key) }
            ?: m.substringAfterLast('/').removeSuffix(".pkf")
    }
    // a version's model, and Clean where it was written so (app.js, madeBy):
    // two versions of one model may differ in that alone
    val madeBy = { m: String, clean: Boolean ->
        if (clean) nameOf(m) + DOT + res.getString(R.string.models_clean) else nameOf(m)
    }
    val heard = { ps: List<Passage> ->
        ps.map {
            res.getString(
                R.string.versions_passage,
                nameOf(it.model),
                res.getString(R.string.versions_range, clock(it.start), clock(it.end)),
            )
        }
    }
    val row =
        @Composable { title: String, lines: List<String>, now: Boolean, onClick: (() -> Unit)? ->
            Row(
                Modifier.fillMaxWidth()
                    .then(if (now) Modifier.border(2.dp, p.ink, Corner) else Modifier)
                    .then(
                        if (onClick != null)
                            Modifier.control(
                                Corner,
                                p.surface,
                                role = Role.RadioButton,
                                onClick = onClick,
                            )
                        else Modifier.background(if (now) p.ground else p.surface, Corner)
                    )
                    .semantics { selected = now }
                    .padding(Space.space3),
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Box(Modifier.padding(top = Space.space1)) { ChoiceRadio(now) }
                Column(
                    Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(Space.space1),
                ) {
                    Text(
                        title,
                        style = Type.body.copy(fontSize = 17.sp, fontWeight = FontWeight.W700),
                        color = p.ink,
                    )
                    Text(lines.joinToString(DOT), style = Type.small, color = p.inkMuted)
                }
            }
        }
    PkSheet(compact, onClose) { edge ->
        Column(
            Modifier.fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(start = edge, end = edge, bottom = Space.space4)
        ) {
            SheetTitle(stringResource(R.string.versions_title))
            Column(
                Modifier.padding(top = Space.space3).selectableGroup(),
                verticalArrangement = Arrangement.spacedBy(Space.space2),
            ) {
                row(
                    madeBy(made, madeClean),
                    listOf(res.getString(R.string.versions_now)) + heard(passages),
                    true,
                    null,
                )
                for ((n, v) in earlier.withIndex().sortedByDescending { it.value.finished }) row(
                    madeBy(v.model, v.clean),
                    listOf(
                        DateUtils.formatDateTime(
                            context,
                            v.finished * 1000,
                            DateUtils.FORMAT_SHOW_DATE or
                                DateUtils.FORMAT_SHOW_TIME or
                                DateUtils.FORMAT_ABBREV_MONTH,
                        )
                    ) + heard(v.passages),
                    false,
                ) {
                    onPick(n)
                }
            }
        }
    }
}

/**
 * A Material bottom sheet on a phone's width, its drag handle on top and its contents 16 dp from
 * its sides, as Manage models and Saved speakers have one; else the floating panel of a wider
 * screen, 24 in. The sheet's title is its contents' (SheetTitle); back, a swipe down or a tap
 * outside closes it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PkSheet(compact: Boolean, onClose: () -> Unit, content: @Composable (Dp) -> Unit) {
    val p = pk
    if (compact)
        ModalBottomSheet(
            onDismissRequest = onClose,
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = p.ground,
            contentColor = p.ink,
            scrimColor = p.scrim,
            dragHandle = { BottomSheetDefaults.DragHandle(color = p.inkMuted) },
        ) {
            content(16.dp)
        }
    else
        Modal(onClose) {
            Box(
                Modifier.widthIn(max = 440.dp.withText())
                    .fillMaxWidth()
                    .floating()
                    .padding(top = 20.dp)
            ) {
                content(24.dp)
            }
        }
}
