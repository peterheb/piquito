package net.pktito.app.ui

import android.text.format.DateUtils
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import net.pktito.app.Download
import net.pktito.app.Earlier
import net.pktito.app.Mark
import net.pktito.app.Models
import net.pktito.app.Offer
import net.pktito.app.Passage
import net.pktito.app.R
import net.pktito.app.Redo
import net.pktito.app.mb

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
     * passage alone.
     */
    val go: (o: Offer, language: String, whole: Boolean) -> Unit,
    /** The model chosen downloaded first, for this run alone (Downloads, only). */
    val download: (Offer) -> Unit,
    val cancelDownload: () -> Unit,
    val retryDownload: () -> Unit,
    val close: () -> Unit,
)

/**
 * Transcribe again (the desktop's app.js, renderRedo; the 1.0 mock PhoneAgain): the language, from
 * a mark the passage or the whole recording, the models that write the language, the most accurate
 * first with their accuracy as five dots (Redo), what happens to the transcript shown, and
 * Transcribe, or Download and transcribe for a model not here, whose download the sheet shows and
 * then runs. mark null: the transcript's menu's, the whole recording alone.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AgainSheet(
    mark: Mark?,
    offers: List<Offer>,
    /** the model that made the transcript */
    made: String,
    /** the language of its words, "" where it is not known */
    said: String,
    download: Download?,
    /** the passage being heard */
    hearing: Boolean,
    compact: Boolean,
    a: AgainActions,
) {
    val p = pk
    val res = LocalContext.current.resources
    val guess = remember(offers) { Redo.start(offers, said) }
    var lang by remember { mutableStateOf(guess) }
    var whole by remember { mutableStateOf(mark == null) }
    var more by remember { mutableStateOf(false) }
    var pick by remember { mutableStateOf<String?>(null) }
    // a download asked for here: once its model is here, it runs (app.js, redoDownload)
    var waiting by remember { mutableStateOf<String?>(null) }
    val models = Redo.models(offers, lang, made)
    // the model chosen for the language in Manage models, where it writes it and did not make the
    // transcript, else the ranking's first (app.js, renderRedo)
    if (models.none { it.name == pick })
        pick = (models.find { it.name == Models.chosen[lang] } ?: models.firstOrNull())?.name
    val chosen = models.find { it.name == pick }
    val dl = download?.takeIf { it.name == waiting }
    val going = dl != null || hearing
    LaunchedEffect(waiting, offers, download) {
        val w = waiting ?: return@LaunchedEffect
        val o = offers.find { it.name == w }
        if (o?.have == true) {
            waiting = null
            a.go(o, if (lang != guess) lang else "", whole)
        } else if (download?.name != w) waiting = null // cancelled, or gone
    }
    val label = { o: Offer -> Models.label(res, o.key) }
    val panel =
        @Composable { edge: Dp ->
            Column(
                Modifier.fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(start = edge, end = edge, bottom = 28.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                // the title and the language it transcribes in
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        stringResource(R.string.redo_title),
                        style = Type.body.copy(fontSize = 20.sp, fontWeight = FontWeight.W700),
                        color = p.ink,
                        modifier = Modifier.weight(1f).semantics { heading() },
                    )
                    var open by remember { mutableStateOf(false) }
                    val language = stringResource(R.string.redo_language)
                    Box {
                        PkButton(
                            Redo.name(lang),
                            { open = true },
                            Modifier.semantics {
                                contentDescription = "$language, ${Redo.name(lang)}"
                            },
                            trailing = Icons.down,
                            enabled = !going,
                            held = open,
                        )
                        Menu(open, { open = false }) {
                            for (c in Redo.languages(offers)) Item(
                                Redo.name(c),
                                null,
                                selected = c == lang,
                                hint =
                                    if (c == lang)
                                        ({
                                            androidx.compose.material3.Icon(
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
                            }
                        }
                    }
                }
                // the mark's passage or the whole recording, two halves of a switch
                if (mark != null)
                    Row(
                        Modifier.fillMaxWidth()
                            .background(p.sunk, Corner)
                            .padding(3.dp)
                            .selectableGroup()
                            .semantics { contentDescription = res.getString(R.string.redo_scope) },
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        for ((w, text) in
                            listOf(
                                false to
                                    stringResource(R.string.redo_passage) +
                                        " " +
                                        clock(mark.start) +
                                        "–" +
                                        clock(mark.end),
                                true to stringResource(R.string.redo_whole),
                            )) {
                            val on = whole == w
                            Box(
                                Modifier.weight(1f)
                                    .heightIn(min = 44.dp)
                                    .then(
                                        if (on)
                                            Modifier.background(p.ground, CornerSm)
                                                .border(1.dp, p.inkMuted, CornerSm)
                                        else Modifier
                                    )
                                    .selectable(on, enabled = !going, role = Role.RadioButton) {
                                        whole = w
                                    }
                                    .padding(horizontal = 8.dp, vertical = 8.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text,
                                    style = Type.ui.copy(fontSize = 15.sp),
                                    color = if (on) p.ink else p.inkMuted,
                                )
                            }
                        }
                    }
                // the models, the most dots first, then one here, then the smaller (Redo.models)
                val shown = Redo.shown(models, pick, more)
                Column(
                    Modifier.selectableGroup().semantics {
                        contentDescription = res.getString(R.string.redo_models)
                    },
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (models.isEmpty())
                        Text(
                            stringResource(R.string.redo_none, Redo.name(lang)),
                            style = Type.body.copy(fontSize = 15.sp),
                            color = p.inkMuted,
                        )
                    shown.forEach { o ->
                        val on = o.name == pick
                        // the fewest errors of the catalog in lang, wherever the ranking puts
                        // it: first is not always the most accurate (Redo.models)
                        val best = Redo.best(offers, o, lang)
                        val sub =
                            listOfNotNull(
                                    if (best) stringResource(R.string.redo_best, Redo.name(lang))
                                    else null,
                                    if (o.have) stringResource(R.string.redo_installed)
                                    else
                                        stringResource(
                                            R.string.redo_download_size,
                                            sizeOf(
                                                LocalContext.current.resources,
                                                o.bytes - o.partial,
                                            ),
                                        ),
                                )
                                .joinToString(DOT)
                        Row(
                            Modifier.fillMaxWidth()
                                .heightIn(min = 44.dp)
                                .then(
                                    if (on)
                                        Modifier.background(p.surface, Corner)
                                            .border(2.dp, p.ink, Corner)
                                    else Modifier
                                )
                                .selectable(on, enabled = !going, role = Role.RadioButton) {
                                    pick = o.name
                                }
                                .padding(horizontal = 14.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            RadioDot(on)
                            Column(
                                Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    label(o),
                                    style =
                                        Type.body.copy(
                                            fontSize = 17.sp,
                                            fontWeight = FontWeight.W700,
                                        ),
                                    color = p.ink,
                                )
                                Text(
                                    sub,
                                    style = Type.body.copy(fontSize = 14.sp),
                                    color = p.inkMuted,
                                )
                            }
                            Dots(Redo.dots(offers, o, lang))
                        }
                    }
                    val left = models.size - shown.size
                    if (left > 0 && !going)
                        PkButton(
                            stringResource(R.string.redo_more, left),
                            { more = true },
                            kind = Kind.Ghost,
                        )
                }
                // the transcript shown: who made it, and what happens to it
                val maker =
                    offers.find { it.name == made }?.let(label) ?: made.substringAfterLast('/')
                Text(
                    stringResource(R.string.redo_made, maker) +
                        " " +
                        stringResource(
                            if (whole) R.string.redo_kept else R.string.redo_kept_passage
                        ),
                    style = Type.body.copy(fontSize = 14.sp),
                    color = p.inkMuted,
                )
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
                        Text(
                            when {
                                failed ->
                                    stringResource(
                                        R.string.download_stopped_at,
                                        mb(dl.got),
                                        mb(dl.total),
                                    )
                                dl.step == "checking" -> stringResource(R.string.download_checking)
                                else ->
                                    stringResource(
                                        R.string.download_progress,
                                        mb(dl.got),
                                        mb(dl.total),
                                    )
                            },
                            style = Type.body.copy(fontSize = 15.sp, fontFeatureSettings = "tnum"),
                            color = p.inkMuted,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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
                    else ->
                        PkButton(
                            stringResource(
                                if (chosen != null && !chosen.have) R.string.redo_download_go
                                else R.string.redo_go
                            ),
                            {
                                val o = chosen ?: return@PkButton
                                if (o.have) a.go(o, if (lang != guess) lang else "", whole)
                                else {
                                    waiting = o.name
                                    a.download(o)
                                }
                            },
                            Modifier.fillMaxWidth(),
                            kind = Kind.Primary,
                            large = true,
                            enabled = chosen != null,
                        )
                }
            }
        }
    // closed while its download goes, the download goes with it (app.js, closeRedo); not while a
    // passage is heard, which is a few seconds
    val close = {
        if (!hearing) {
            if (dl != null) a.cancelDownload()
            a.close()
        }
    }
    Sheet(compact, close) { edge -> panel(edge) }
}

/** A radio's circle, the ink's (the mock's accent-color); Manage models' too. */
@Composable
fun RadioDot(on: Boolean) {
    val p = pk
    Box(
        Modifier.size(20.dp).border(2.dp, if (on) p.ink else p.inkMuted, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (on) Box(Modifier.size(10.dp).background(p.ink, CircleShape))
    }
}

/** Accuracy as five dots (Redo.dots), read as "Accuracy 3 of 5"; nothing for none. */
@Composable
fun Dots(n: Int) {
    val p = pk
    val said = stringResource(R.string.redo_accuracy, n)
    Row(
        Modifier.width(52.dp)
            .then(if (n > 0) Modifier.semantics { contentDescription = said } else Modifier),
        horizontalArrangement = Arrangement.spacedBy(3.dp, Alignment.End),
    ) {
        if (n > 0)
            for (i in 1..5) Box(
                Modifier.size(8.dp)
                    .background(if (i <= n) p.ink else p.ink.copy(alpha = 0.25f), CircleShape)
            )
    }
}

/**
 * Earlier versions (the desktop's app.js, versionsMenu): the transcript shown, then those
 * Transcribe again replaced, newest first, each its model, when it was made and the passages heard
 * again in it; one tapped is shown in its place, which is kept where it was (Engine.useVersion).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VersionsSheet(
    made: String,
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
        offers.find { it.name == m }?.let { Models.label(res, it.key) } ?: m.substringAfterLast('/')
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
                    .heightIn(min = 48.dp)
                    .then(
                        if (onClick != null)
                            Modifier.control(CornerSm, role = Role.Button, onClick = onClick)
                        else Modifier
                    )
                    .padding(horizontal = 10.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(title, style = Type.body.copy(fontSize = 17.sp), color = p.ink)
                    Text(lines.joinToString(DOT), style = Type.small, color = p.inkMuted)
                }
                if (now)
                    androidx.compose.material3.Icon(
                        Icons.check,
                        null,
                        tint = p.ink,
                        modifier = Modifier.size(18.dp),
                    )
            }
        }
    Sheet(compact, onClose) { edge ->
        Column(
            Modifier.fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(start = edge - 10.dp, end = edge - 10.dp, bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                stringResource(R.string.versions_title),
                style = Type.body.copy(fontSize = 20.sp, fontWeight = FontWeight.W700),
                color = p.ink,
                modifier =
                    Modifier.padding(horizontal = 10.dp, vertical = 8.dp).semantics { heading() },
            )
            row(
                nameOf(made),
                listOf(res.getString(R.string.versions_now)) + heard(passages),
                true,
                null,
            )
            for ((n, v) in earlier.withIndex().sortedByDescending { it.value.finished }) row(
                nameOf(v.model),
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

/**
 * A bottom sheet on a phone's width, as Manage models and Saved speakers have one, else the
 * floating panel of a wider screen; its content given its edge.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Sheet(compact: Boolean, onClose: () -> Unit, content: @Composable (Dp) -> Unit) {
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
                    .padding(top = 16.dp)
            ) {
                content(24.dp)
            }
        }
}
