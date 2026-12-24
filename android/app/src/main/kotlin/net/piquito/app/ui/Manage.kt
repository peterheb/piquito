package net.piquito.app.ui

import android.content.Context
import android.content.res.Resources
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import net.piquito.app.Beside
import net.piquito.app.Download
import net.piquito.app.Editions
import net.piquito.app.Models
import net.piquito.app.Offer
import net.piquito.app.Queue
import net.piquito.app.R
import net.piquito.app.Ranked
import net.piquito.app.Speakers
import net.piquito.app.automatic
import net.piquito.app.jobLine
import net.piquito.app.jobStopped
import net.piquito.app.mbIn
import net.piquito.app.numberInUnitOf

/** What Manage models does with what it is asked. */
class ManageActions(
    val delete: (Offer) -> Unit,
    val deletePart: (Offer) -> Unit,
    val deleteOwn: () -> Unit,
    /** The speaker model deleted, or with part what a download of it kept (Speakers.delete). */
    val deleteSpeakers: (part: Boolean) -> Unit,
    /**
     * The download under way stopped and what it had deleted (Downloads.cancel), as the setup
     * screen's Cancel does, and with it the rest of the job (Downloads.job).
     */
    val stop: () -> Unit,
    /**
     * A download Manage models offers, in the job (Downloads.ask): a model here on the CPU made
     * faster, its NPU's edition, an update, or a retired model's successor.
     */
    val faster: (Offer) -> Unit,
    /** A model here chosen, or null, Automatic: what new transcriptions use (Models.choose). */
    val use: (Offer?) -> Unit,
    /** Add a model, its own page (AddModel). */
    val add: () -> Unit,
    val close: () -> Unit,
    /** What the speaker models' set still lacks downloaded, in the job (Downloads.askSpeakers). */
    val updateSpeakers: () -> Unit = {},
    /** Update all: every model's newer files, one after another (Downloads.askAll). */
    val updateAll: () -> Unit = {},
    /** Try again, where the one under way stopped: it, then the rest of the job. */
    val retry: () -> Unit = {},
)

/**
 * A line of a model's row with what Manage models offers for it, or how what was asked goes (the
 * approved PKT-69 review, app.js's offerLine): its words, and its button's, if it has one; quiet, a
 * button that stops, at rest in sunk where an offer's is plume (OfferLine).
 */
private class Offering(
    val text: String,
    val act: String? = null,
    val quiet: Boolean = false,
    val onAct: () -> Unit = {},
)

/**
 * One thing the app keeps as a row of Manage models: its key (its kind and its name, "have:",
 * "part:", "own:", "retired:", "refused:" or "more:"), its name, its size, the line under it (its
 * accuracy and speed in the person's languages, or words), whether it is a choice (Automatic,
 * "auto:", or a model here, the one in use chosen), the button a download has in place of the menu,
 * its Delete and the question before it, what it takes, for the total, and the line of what is
 * offered for it (Offering).
 */
private class Row(
    val key: String,
    val title: String,
    val size: String = "",
    val ranked: Ranked? = null,
    val note: String = "",
    val offer: Offer? = null,
    val on: Boolean = false,
    val choose: (() -> Unit)? = null,
    val act: String? = null,
    val onAct: () -> Unit = {},
    val ask: Pair<String, String>? = null,
    val delete: () -> Unit = {},
    val enabled: Boolean = true,
    val bytes: Long = 0,
    val line: Offering? = null,
)

/**
 * Manage models, from the model menu (ModelButton; the 1.0 review's design, iOS's the same inside,
 * each platform's own frame): the person's languages, with Change; the models on this phone as
 * choices, Automatic first where they divide the languages between them (automatic), the one chosen
 * what new transcriptions use, each with its accuracy in those languages and its speed here, and a
 * menu of its details and its Delete; on a model's row, what the core offers for it (the NPU's
 * edition, a newer build) and how it goes once asked for, and over the list Update all where two or
 * more have newer files, or the figure of the job of them (PKT-69); a download under way with Stop,
 * or one that stopped with Delete; a model file of the person's own; Add a model…, setup's ranked
 * list on a page of its own (AddModel); the speaker models; and what they all take, with the room
 * left. Android shows what the app keeps no one but as one number in its settings, and only
 * clearing all the app's storage would free it, the recent list with it. In a window of Material's
 * compact width (compact: under 600 dp, a phone's as the screen's root measures it, MainActivity),
 * Android's sheet from the screen's foot, where the thumb is, closed by back, a swipe or a tap
 * outside; in a wider one, a dialog in its middle, 440 dp wide grown with the text (withText).
 * While a transcription runs, the model in use and the one it loaded, if another was chosen since,
 * keep their Delete dimmed: the second is mapped under the transcription (Models.delete), the first
 * will be the next one's. The toast is shown here while this is up, over the screen's.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Manage(
    offers: List<Offer>,
    model: String?,
    own: File?,
    download: Download?,
    running: Boolean,
    loaded: String?,
    speakers: Speakers.Offer?,
    speakersHeld: Boolean,
    free: Long,
    toast: String?,
    compact: Boolean,
    a: ManageActions,
    /**
     * A retired model in use (Models.retired), which the catalog's list no longer has: its row,
     * where its successor's would be, and on it the successor offered, by its name, with Download,
     * even after Not now on the start screen's line
     */
    retired: Offer? = null,
    /** The catalog ranked for languages (Models.ranked). */
    rank: (List<String>) -> List<Ranked> = { emptyList() },
    /** What Manage models was asked to download, in order (Downloads.job). */
    job: Queue = Queue(),
    /** The model in use is for every recording (Models.alone). */
    alone: Boolean = false,
) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    // a job of two or more shows one figure over the list, with its Stop, and the row of the one
    // under way none (app.js, jobBar)
    val stop = a.stop.takeUnless { job.several }
    // the row whose question is up, by its key, kept through a turn of the
    // screen or a fold, which make the screen anew (the pkfold emulator,
    // 2026-10-30: the question went, Manage models stayed)
    var asking by rememberSaveable { mutableStateOf<String?>(null) }
    // the row whose details are open, by its key
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var editing by rememberSaveable { mutableStateOf(false) }
    val langs = Models.languages.ifEmpty { listOf("en") }
    val ranked = remember(langs, offers, rank) { rank(langs) }
    val auto = automatic(offers, model)
    val onAuto = own == null && !alone && auto?.general?.name == model
    val ownBytes = remember(own) { own?.length() ?: 0L }
    val rows = buildList {
        if (auto != null)
            add(
                Row(
                    "auto:",
                    res.getString(R.string.models_auto),
                    note =
                        res.getString(R.string.models_auto_on) +
                            "\n" +
                            Models.automaticLine(res, auto, langs, offers),
                    on = onAuto,
                    choose = { a.use(null) },
                )
            )
        for (r in ranked) {
            val o = offers.find { it.name == r.name } ?: continue
            // the row's name is the full one, the model menu's; a sentence's the short
            val label = Models.label(res, o.key)
            val title = Models.full(res, o)
            val d = download?.takeIf { it.name == o.name }
            if (retired != null && retired.retiredBy == o.name) {
                val inUse = own == null && o.name == model
                add(
                    Row(
                        "retired:${retired.name}",
                        Models.full(res, retired),
                        sizeOf(res, retired.taken),
                        note = retired.name,
                        offer = retired,
                        on = inUse,
                        ask = ask(res, offers, model, retired, inUse, o.name),
                        delete = { a.delete(retired) },
                        enabled = !(running && (inUse || retired.files.any { it.path == loaded })),
                        bytes = retired.taken,
                        // its successor, on its row, until the successor's own download shows
                        // in a row of its own
                        line =
                            when {
                                o.have || d != null -> null
                                job.waiting(o.name) ->
                                    Offering(
                                        res.getString(
                                            R.string.manage_waiting_row,
                                            sizeOf(
                                                res,
                                                job.items.first { it.name == o.name }.bytes,
                                            ),
                                        )
                                    )
                                else ->
                                    Offering(
                                        res.getString(
                                            R.string.manage_better_row,
                                            label,
                                            sizeOf(res, o.bytes),
                                        ),
                                        res.getString(R.string.manage_get),
                                    ) {
                                        a.faster(o)
                                    }
                            },
                    )
                )
            }
            when {
                o.have -> {
                    val inUse = own == null && o.name == model
                    add(
                        Row(
                            "have:${o.name}",
                            title,
                            sizeOf(res, o.taken),
                            ranked = r,
                            offer = o,
                            on = inUse && !onAuto,
                            choose = { a.use(o) },
                            ask = ask(res, offers, model, o, inUse, o.name),
                            delete = { a.delete(o) },
                            enabled = !(running && (inUse || o.files.any { it.path == loaded })),
                            bytes = o.taken,
                            line = offerLine(context, o, d, job, a, stop),
                        )
                    )
                }
                // the NPU refused it, and the CPU's edition, its whole file, isn't
                // here: the slim file's row, to delete, the setup screen's Download
                // being for the whole one
                o.refused != null && d == null && o.partial == 0L && o.taken > 0 ->
                    add(
                        Row(
                            "refused:${o.name}",
                            title,
                            sizeOf(res, o.taken),
                            note = Editions.cpuGetWords(context, o.bytes),
                            offer = o,
                            ask =
                                res.getString(R.string.manage_ask_title, label) to
                                    res.getString(R.string.manage_ask_text, sizeOf(res, o.taken)),
                            delete = { a.delete(o) },
                            bytes = o.taken,
                        )
                    )
                d != null && d.going ->
                    add(
                        Row(
                            "part:${o.name}",
                            title,
                            sizeOf(res, o.bytes),
                            note =
                                res.getString(
                                    R.string.manage_downloading,
                                    sizeOf(res, d.got),
                                    sizeOf(res, d.total),
                                ),
                            act = stop?.let { res.getString(R.string.stop) },
                            onAct = a.stop,
                            bytes = d.got,
                        )
                    )
                d != null || o.partial > 0 -> {
                    val got = d?.got ?: o.partial
                    add(
                        Row(
                            "part:${o.name}",
                            title,
                            sizeOf(res, o.bytes),
                            note =
                                res.getString(
                                    R.string.manage_paused,
                                    sizeOf(res, got),
                                    sizeOf(res, o.bytes),
                                ),
                            ask =
                                res.getString(R.string.manage_ask_part_title) to
                                    res.getString(
                                        R.string.manage_ask_part_text,
                                        sizeOf(res, o.taken),
                                    ),
                            delete = { if (d != null) a.stop() else a.deletePart(o) },
                            bytes = o.taken,
                        )
                    )
                }
            }
        }
        // the own file is the one in use whenever it is here (Models.use deletes it)
        if (own != null) {
            val name = Models.labelOf(own)
            val then = Models.next(offers, model, null)
            val text =
                if (then != null)
                    res.getString(
                        R.string.manage_ask_own_switch,
                        sizeOf(res, ownBytes),
                        Models.label(res, then.key),
                    )
                else res.getString(R.string.manage_ask_own_last, sizeOf(res, ownBytes))
            add(
                Row(
                    "own:${own.name}",
                    name,
                    sizeOf(res, ownBytes),
                    note = own.name,
                    on = true,
                    ask = res.getString(R.string.manage_ask_own_title, name) to text,
                    delete = a.deleteOwn,
                    enabled = !running,
                    bytes = ownBytes,
                )
            )
        }
    }
    val speakerRow = speakers?.let { speakerRow(res, it, download, speakersHeld, job, a, stop) }
    val all = rows + listOfNotNull(speakerRow)
    val panel =
        @Composable { edge: Dp ->
            Column(
                Modifier.fillMaxWidth().scrolls().padding(start = edge, end = edge, bottom = 24.dp)
            ) {
                SheetTitle(stringResource(R.string.manage_title))
                // 16, and the 2 the line takes back over its letters
                Box(Modifier.padding(top = 18.dp)) {
                    LanguagesLine(
                        stringResource(R.string.setup_your_langs, listOfLanguages(res, langs))
                    ) {
                        editing = true
                    }
                }
                val bar = updatesBar(res, offers, download, job, a)
                if (bar != null) UpdatesBar(bar)
                GroupLabel(
                    stringResource(
                        Editions.kind(
                            context,
                            R.string.manage_here_phone,
                            R.string.manage_here_tablet,
                            R.string.manage_here_computer,
                        )
                    ),
                    // the sheet's parts 24 apart (space-4; the languages
                    // line's is its own, less the 1.5 the heading keeps over
                    // its letters: 24.0, 25.5 with it), each heading 8 over
                    // its list (space-2), rows joined 2 apart, a list's link
                    // 16 under it (space-3); under the bar, as under Add a
                    // model's circle, 24 less the heading's 2 over its letters
                    if (bar != null) Modifier.padding(top = Space.space4 - 2.dp)
                    else Modifier.bleed(top = 1.5.dp),
                )
                if (rows.isEmpty())
                    Text(
                        stringResource(R.string.manage_none),
                        style = Type.small,
                        color = p.inkMuted,
                        modifier = Modifier.padding(vertical = 12.dp),
                    )
                else
                    Column(
                        Modifier.padding(top = Space.space2).clip(Corner).selectableGroup(),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        for (r in rows) Line(
                            r,
                            open == r.key,
                            onOpen = { open = if (open == r.key) null else r.key },
                            onAsk = { asking = r.key },
                            lead = bar == null,
                        )
                    }
                // its 48 to a finger reaches 13 above its 22 circle, which
                // stands the list's 16 under it
                Row(
                    Modifier.padding(top = Space.space3 - AddSlack)
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .control(CornerSm, onClick = a.add)
                        .padding(horizontal = 2.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.size(22.dp).background(p.sunk, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text("+", style = Type.ui.copy(fontSize = 15.sp), color = p.ink)
                    }
                    Text(
                        stringResource(R.string.manage_add),
                        style = Type.ui.copy(fontSize = 15.sp),
                        color = p.ink,
                    )
                }
                if (speakerRow != null) {
                    GroupLabel(
                        stringResource(R.string.manage_speakers_heading),
                        // and the heading's 2 more: 24 under the circle's edge
                        Modifier.padding(top = Space.space4 - AddSlack - 2.dp),
                    )
                    Box(Modifier.padding(top = Space.space2).clip(Corner)) {
                        Line(
                            speakerRow,
                            false,
                            onOpen = {},
                            onAsk = { asking = speakerRow.key },
                            lead = bar == null,
                        )
                    }
                }
                Text(
                    used(res, all.sumOf { it.bytes }, free),
                    style = Type.small,
                    color = p.inkMuted,
                    // 24 less the line's 4 over its letters: 24 ink to ink
                    modifier = Modifier.padding(top = Space.space4 - 4.dp),
                )
            }
        }
    if (compact)
        ModalBottomSheet(
            onDismissRequest = a.close,
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = p.ground,
            contentColor = p.ink,
            scrimColor = p.scrim,
            dragHandle = { BottomSheetDefaults.DragHandle(color = p.inkMuted) },
        ) {
            Box(Modifier.fillMaxWidth()) {
                panel(16.dp)
                toast?.let {
                    Toast(it, Modifier.align(Alignment.BottomCenter).padding(bottom = 24.dp))
                }
            }
        }
    else
        Modal(a.close) {
            Box(
                Modifier.widthIn(max = 440.dp.withText())
                    .fillMaxWidth()
                    .floating()
                    .padding(top = 20.dp)
            ) {
                panel(24.dp)
            }
            toast?.let { Toast(it, Modifier.align(Alignment.BottomCenter)) }
        }
    if (editing)
        LanguagesDialog(offers, langs, { Models.setLanguages(context, it) }, { editing = false })
    val k = all.find { it.key == asking }
    // a row gone while its question was up (a download that ended) takes it
    // with it, and so does one whose Delete a transcription begun since has
    // dimmed: that model is in the transcription's hands (Models.delete)
    if (asking != null && (k?.ask == null || !k.enabled)) SideEffect { asking = null }
    k?.takeIf { it.enabled }
        ?.ask
        ?.let { (title, text) ->
            Confirm(
                title,
                text,
                stringResource(R.string.manage_delete),
                onYes = {
                    asking = null
                    k.delete()
                },
                onCancel = { asking = null },
            )
        }
}

/**
 * The question before a model's delete: what it frees, and the model Piquito uses next where it is
 * the one in use.
 */
private fun ask(
    res: Resources,
    offers: List<Offer>,
    model: String?,
    o: Offer,
    inUse: Boolean,
    deleting: String,
): Pair<String, String> {
    val then = Models.next(offers, model, deleting)
    val size = sizeOf(res, o.taken)
    val text =
        when {
            !inUse -> res.getString(R.string.manage_ask_text, size)
            then != null ->
                res.getString(R.string.manage_ask_text_switch, size, Models.label(res, then.key))
            else -> res.getString(R.string.manage_ask_text_last, size)
        }
    return res.getString(R.string.manage_ask_title, Models.label(res, o)) to text
}

/**
 * A row: its radio where it is a choice, its name and size, the line under it, the line of what is
 * offered for it (OfferLine), its details where they are open; at its end its menu (⋯: Details,
 * Delete…), or the button its download has. The chosen one on the ground in an ink ring, the others
 * on surface.
 */
@Composable
private fun Line(
    r: Row,
    open: Boolean,
    onOpen: () -> Unit,
    onAsk: () -> Unit,
    lead: Boolean = true,
) {
    val p = pk
    var menu by remember { mutableStateOf(false) }
    val choose = r.choose
    val menuShown = r.act == null && (r.offer != null || r.ask != null)
    Row(
        Modifier.fillMaxWidth()
            .then(if (r.on) Modifier.border(2.dp, p.ink, Corner) else Modifier)
            .then(
                if (choose != null && !r.on)
                    Modifier.control(RectangleShape, p.surface, role = Role.RadioButton) {
                        choose()
                    }
                else Modifier.background(if (r.on) p.ground else p.surface, Corner)
            )
            // one node to a reader, its name, size and line with its state; the menu its own
            .then(
                if (choose != null || r.on)
                    Modifier.semantics(mergeDescendants = true) { selected = r.on }
                else Modifier
            )
            .padding(start = 14.dp, end = 4.dp, top = Space.space3, bottom = Space.space3),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (choose != null || r.on) Box(Modifier.padding(top = 4.dp)) { ChoiceRadio(r.on) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            // the name has the line but for its size and the 10 between: a spacer weighed
            // beside it would take half of what is left, and "Parakeet Ultra" was cut to
            // "Parak… Ultra" with room to spare on a 384 dp phone
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    r.title,
                    style = Type.body.copy(fontSize = 16.sp, fontWeight = FontWeight.W700),
                    color = p.ink,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                    modifier = Modifier.weight(1f),
                )
                if (r.size.isNotEmpty())
                    Text(
                        r.size,
                        style = Type.stamp,
                        color = p.inkMuted,
                        maxLines = 1,
                        modifier = Modifier.padding(start = 10.dp),
                    )
            }
            if (r.ranked != null) RankLine(r.ranked, tag = false)
            // in figures of one width, as Again's: a download's sizes, proportional, moved
            // the line's end at each update (the Android sweep, 2026-12-07)
            else if (r.note.isNotEmpty())
                Text(
                    r.note,
                    style = Type.small.copy(fontFeatureSettings = "tnum"),
                    color = p.inkMuted,
                )
            // under the menu's corner too, its button's end 14 from the row's edge, as a
            // download's button's (app.css, .pk-mrow-line: the name's column to the row's end)
            r.line?.let {
                OfferLine(
                    it,
                    lead,
                    if (menuShown) Modifier.hang(end = 12.dp + iconSide() + 4.dp - 14.dp)
                    else Modifier.padding(end = 10.dp),
                )
            }
            if (open && r.offer != null) ModelDetails(r.offer, Modifier.padding(top = 10.dp))
        }
        if (r.act != null)
            PkButton(r.act, r.onAct, Modifier.widthIn(min = 72.dp).padding(end = 10.dp))
        else if (menuShown)
            Box(Modifier.offset(y = (-12).dp)) {
                IconBtn(
                    Icons.dots,
                    stringResource(R.string.manage_row_more, r.title),
                    { menu = true },
                    kind = Kind.Ghost,
                )
                Menu(menu, { menu = false }) {
                    if (r.offer != null)
                        Item(stringResource(R.string.setup_details), null) {
                            menu = false
                            onOpen()
                        }
                    if (r.ask != null)
                        Item(
                            stringResource(R.string.manage_delete_ask),
                            null,
                            enabled = r.enabled,
                        ) {
                            menu = false
                            onAsk()
                        }
                }
            }
    }
}

/**
 * The speaker models: downloaded, coming, or what a download of them kept, counted in the total
 * with the models, their Delete dimmed while a transcription with speakers or a find has them
 * (speakersHeld).
 */
private fun speakerRow(
    res: Resources,
    s: Speakers.Offer,
    download: Download?,
    held: Boolean,
    job: Queue,
    a: ManageActions,
    stop: (() -> Unit)?,
): Row? {
    val title = res.getString(R.string.manage_speakers)
    val d = download?.takeIf { it.name == s.name }
    return when {
        s.have ->
            Row(
                "have:${s.name}",
                title,
                note = res.getString(R.string.manage_downloaded_size, sizeOf(res, s.bytes)),
                ask =
                    res.getString(R.string.manage_ask_speakers_title) to
                        res.getString(R.string.manage_ask_speakers_text, sizeOf(res, s.bytes)),
                delete = { a.deleteSpeakers(false) },
                enabled = !held,
                bytes = s.bytes,
            )
        d != null && d.going ->
            Row(
                "part:${s.name}",
                title,
                note =
                    res.getString(
                        R.string.manage_downloading,
                        sizeOf(res, d.got),
                        sizeOf(res, d.total),
                    ),
                act = stop?.let { res.getString(R.string.stop) },
                onAct = a.stop,
                bytes = d.got,
            )
        d != null || s.kept > 0 -> {
            val got = d?.got ?: s.kept
            Row(
                "part:${s.name}",
                title,
                note =
                    res.getString(R.string.manage_paused, sizeOf(res, got), sizeOf(res, s.bytes)),
                ask =
                    res.getString(R.string.manage_ask_part_title) to
                        res.getString(R.string.manage_ask_speakers_part_text, sizeOf(res, got)),
                delete = { if (d != null) a.stop() else a.deleteSpeakers(true) },
                bytes = got,
            )
        }
        // part of the set is here and an update of the app needs more: Speakers is off until it
        // comes, asked for on the set's row
        s.some ->
            Row(
                "more:${s.name}",
                title,
                line =
                    if (job.waiting(s.name))
                        Offering(res.getString(R.string.manage_waiting_row, sizeOf(res, s.bytes)))
                    else
                        Offering(
                            res.getString(R.string.manage_speakers_more, sizeOf(res, s.bytes)),
                            res.getString(R.string.manage_update_get),
                            onAct = a.updateSpeakers,
                        ),
            )
        else -> null
    }
}

/**
 * What Manage models offers for a model here (Offer.get), on its own row (the approved PKT-69
 * review: rows of their own below it repeated the model's name under a title and a button that both
 * said Update), as app.js's offerLine: the catalog's newer build of a file of the edition that runs
 * (Offer.update), which takes the older one's place once no transcription has the model
 * (Transcriber.model); or on the CPU its NPU's edition, the slim file and the graph, which take the
 * whole file's place once the NPU runs the graph (Offer.faster), Faster on this phone's NPU (or
 * tablet's, or computer's: Editions.kind). Once asked for, how it goes: waiting its turn in the
 * job, under way with Stop where the job is it alone (stop), stopped with Try again. A download of
 * it that stopped and kept something goes on from there at Update; what it kept is the model row's,
 * counted and deleted with the rest of the model's files.
 */
private fun offerLine(
    context: Context,
    o: Offer,
    d: Download?,
    job: Queue,
    a: ManageActions,
    stop: (() -> Unit)?,
): Offering? {
    val res = context.resources
    val asked = job.items.find { it.name == o.name && !it.done }
    // the bytes it was asked for at, which the catalog's figure is not once it is here
    val bytes = asked?.bytes ?: if (o.update > 0) o.update else o.faster
    if (d != null) {
        val got = minOf(d.got, bytes)
        return when (d.step) {
            // Try again once: on the bar in a job of two or more, which goes on with this one
            // and then the rest, as the row's Stop is the bar's there
            "failed",
            "paused" ->
                Offering(
                    res.getString(R.string.download_stopped_at, mbIn(res, got), mbIn(res, bytes)),
                    res.getString(R.string.download_try_again).takeUnless { job.several },
                    onAct = a.retry,
                )
            "checking" -> Offering(res.getString(R.string.download_checking))
            else ->
                Offering(
                    res.getString(
                        if (o.update > 0) R.string.manage_updating_row
                        else R.string.manage_downloading,
                        numberInUnitOf(res, got, bytes),
                        sizeOf(res, bytes),
                    ),
                    stop?.let { res.getString(R.string.stop) },
                    onAct = a.stop,
                    quiet = true,
                )
        }
    }
    if (asked != null)
        return Offering(res.getString(R.string.manage_waiting_row, sizeOf(res, bytes)))
    if (o.update > 0)
        return Offering(
            res.getString(R.string.manage_update_row, sizeOf(res, o.update)),
            res.getString(R.string.manage_update_get),
        ) {
            a.faster(o)
        }
    if (o.faster > 0)
        return Offering(
            res.getString(
                Editions.kind(
                    context,
                    R.string.manage_faster_row_phone,
                    R.string.manage_faster_row_tablet,
                    R.string.manage_faster_row_computer,
                ),
                sizeOf(res, o.faster),
            ),
            res.getString(R.string.manage_get),
        ) {
            a.faster(o)
        }
    return null
}

/**
 * An offer's line on its row: its words in ink at the small size, its button small at the end, the
 * desktop's 8 under the line over it (2 of them the column's), as tall as the button with it or
 * without, so that the row keeps its height as Update becomes Waiting (app.css, .pk-mrow-line). The
 * button is plume, the primary button's, where no bar over the list leads (lead) and it offers or
 * goes on (Update, Get, Try again); Stop, and every row's under a bar, at rest in sunk. In sunk
 * alone, Update was lost among the rows' gray (the S24's Manage models, 2026-12-16; app.js,
 * rowBtn).
 */
@Composable
private fun OfferLine(line: Offering, lead: Boolean, modifier: Modifier = Modifier) {
    Row(
        modifier.fillMaxWidth().padding(top = 6.dp).heightIn(min = 32.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.space3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(line.text, style = Type.small, color = pk.ink, modifier = Modifier.weight(1f))
        if (line.act != null)
            PkButton(
                line.act,
                line.onAct,
                small = true,
                kind = if (lead && !line.quiet) Kind.Primary else Kind.Default,
            )
    }
}

/**
 * Over the list (app.js, updatesBar): Update all, with what the updates come to, where two or more
 * models have newer files; while a job of two or more goes, its one figure and Stop; where its one
 * under way stopped, how far it had got and Try again, the job's one (its row says where, with
 * none). Update all stays while one update goes alone, which it then joins the rest to: gone, the
 * list rose by the bar's 56 dp under a finger on its way to a second Update, which on the S24 came
 * down on Add a model (2026-12-16).
 */
private fun updatesBar(
    res: Resources,
    offers: List<Offer>,
    download: Download?,
    job: Queue,
    a: ManageActions,
): Offering? {
    if (job.several) {
        val d = download?.takeIf { job.waiting(it.name) }
        return if (download?.step == "failed" || download?.step == "paused")
            Offering(
                jobStopped(res, job, d),
                res.getString(R.string.download_try_again),
                onAct = a.retry,
            )
        else
            Offering(
                jobLine(res, job, d),
                res.getString(R.string.stop),
                quiet = true,
                onAct = a.stop,
            )
    }
    val ups = offers.filter { it.update > 0 }
    if (ups.size < 2) return null
    return Offering(
        res.getQuantityString(
            R.plurals.manage_updates_all,
            ups.size,
            ups.size,
            sizeOf(res, ups.sumOf { it.update }),
        ),
        res.getString(R.string.manage_update_all),
        onAct = a.updateAll,
    )
}

/**
 * The bar over the list: on the ground in a ring of sunk, its words at the UI's size and its button
 * at its end, 8 from the ring, the desktop's 56 tall with Android's 40 dp button (app.css,
 * .pk-upall).
 */
@Composable
private fun UpdatesBar(bar: Offering) {
    val p = pk
    Row(
        Modifier.fillMaxWidth()
            .background(p.ground, Corner)
            .border(1.dp, p.sunk, Corner)
            .padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(Space.space3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(bar.text, style = Type.ui, color = p.ink, modifier = Modifier.weight(1f))
        if (bar.act != null)
            PkButton(
                bar.act,
                bar.onAct,
                kind = if (bar.quiet) Kind.Default else Kind.Primary,
            )
    }
}

/**
 * What the models take and the room left, each in the size the cards give (sizeOf): "581 MB used ·
 * 23.6 GB free".
 */
private fun used(res: Resources, total: Long, free: Long): String =
    res.getString(R.string.manage_used, sizeOf(res, total)) +
        DOT +
        res.getString(R.string.manage_free, sizeOf(res, free))

/**
 * Add a model, from Manage models, a page of its own, from which the system's back returns there
 * (the 1.0 review's; iOS pushes it inside its sheet): setup's list, ranked by the core for the
 * person's languages, of the models not on the phone that take one of them (Ranked.takes), as
 * choices, the one chosen to begin with one that would take a language's recordings from the model
 * in use (besides), else the recommended one, else the first, with How do I select a model? under
 * them (RankHelp) and a model file of one's own; and Download, in sight whatever the list's length
 * (Footed), which returns to Manage models, where the new model shows how its download goes and is
 * then the one in use, or takes its language's recordings from the one that stays (Downloads). The
 * models already here are Manage models' list, the page before this. With every model here, one
 * line says so, and with every model for their languages here, another.
 */
@Composable
fun AddModel(
    offers: List<Offer>,
    download: Download?,
    onBack: () -> Unit,
    onDownload: (Offer) -> Unit,
    onOwnFile: () -> Unit,
    /** The catalog ranked for languages (Models.ranked). */
    rank: (List<String>) -> List<Ranked>,
    /** The models that take a language's recordings from the one in use (Models.besides). */
    besides: List<Beside> = emptyList(),
) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    val langs = Models.languages.ifEmpty { listOf("en") }
    val list = remember(langs, offers, rank) { rank(langs) }
    val offer = { r: Ranked -> offers.find { it.name == r.name } }
    val absent = list.filter { offer(it)?.have == false }
    val missing = absent.filter { it.takes }
    var choice by rememberSaveable(langs) { mutableStateOf("") }
    var editing by rememberSaveable { mutableStateOf(false) }
    var helping by rememberSaveable { mutableStateOf(false) }
    // none where every model for their languages is here already, which a line
    // says, Download waiting for a change of languages
    val pick =
        missing.find { it.name == choice }
            ?: missing.find { r -> r.beside != null && besides.any { it.name == r.name } }
            ?: missing.find { it.recommended }
            ?: missing.firstOrNull()
    val pair = list.any { it.beside != null }
    val title = stringResource(R.string.add_title)
    BoxWithConstraints(Modifier.fillMaxSize().semantics { paneTitle = title }) {
        val narrow = maxWidth < 600.dp
        val edge = if (narrow) 16.dp else 40.dp
        val foot: @Composable ColumnScope.() -> Unit = {
            // Download, waiting where there is none to choose
            val o = pick?.let(offer)
            PkButton(
                when {
                    o == null -> stringResource(R.string.manage_get)
                    o.partial > 0 ->
                        stringResource(
                            R.string.setup_download_rest,
                            sizeOf(res, o.bytes - o.partial),
                        )
                    else -> stringResource(R.string.setup_download, sizeOf(res, o.bytes))
                },
                { if (o != null) onDownload(o) },
                Modifier.padding(horizontal = edge)
                    .padding(top = Space.space3, bottom = Space.space4)
                    .widthIn(max = 640.dp)
                    .fillMaxWidth(),
                kind = Kind.Primary,
                large = true,
                enabled = o != null && download == null,
                leading = Icons.download,
            )
        }
        Footed(fill = narrow, foot = if (absent.isEmpty()) null else foot) {
            Column(
                // the last link 24 over the button, 16 of them the foot's
                Modifier.padding(horizontal = edge)
                    .padding(top = Space.space2, bottom = Space.space2)
                    .widthIn(max = 640.dp)
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconBtn(
                        Icons.back,
                        stringResource(R.string.back),
                        onBack,
                        Modifier.hang(start = inkInset(4f)),
                        kind = Kind.Ghost,
                    )
                    SheetTitle(title, Modifier.padding(start = 8.dp))
                }
                // every model this build offers here already: a line says so,
                // where the languages line has its words, and the way to a file
                // of one's own 16 under it, ink to ink (the shot add-model-all)
                if (absent.isEmpty()) {
                    Text(
                        stringResource(
                            Editions.kind(
                                context,
                                R.string.add_all_here_phone,
                                R.string.add_all_here_tablet,
                                R.string.add_all_here_computer,
                            )
                        ),
                        style = Type.small,
                        color = p.inkMuted,
                        modifier = Modifier.padding(top = 16.dp),
                    )
                    LinkButton(
                        stringResource(R.string.models_open_file),
                        onOwnFile,
                        Modifier.padding(top = 9.dp),
                    )
                    return@Column
                }
                // 16, and the 2 the line takes back over its letters
                Box(Modifier.padding(top = 18.dp)) {
                    LanguagesLine(
                        stringResource(R.string.add_ranked, listOfLanguages(res, langs))
                    ) {
                        editing = true
                    }
                }
                // in the cards' place, the languages' part's 24 over it
                if (missing.isEmpty())
                    Text(
                        stringResource(
                            Editions.kind(
                                context,
                                R.string.add_have_langs_phone,
                                R.string.add_have_langs_tablet,
                                R.string.add_have_langs_computer,
                            ),
                            listOfLanguages(res, langs),
                        ),
                        style = Type.small,
                        color = p.inkMuted,
                    )
                else {
                    Column(
                        // the languages line a part of its own, 24 over the
                        // cards; the cards 8 apart (space-2)
                        Modifier.selectableGroup(),
                        verticalArrangement = Arrangement.spacedBy(Space.space2),
                    ) {
                        for (r in missing) {
                            val o = offer(r) ?: continue
                            ModelChoice(
                                o,
                                on = r.name == pick?.name,
                                details = true,
                                onTap = { choice = r.name },
                            ) {
                                RankLine(r, pair = pair)
                            }
                        }
                    }
                    // 16 under the cards, less the link's line over its letters
                    RankHelpLink({ helping = true }, Modifier.padding(top = 13.dp))
                }
                // 16 under the words over it, ink to ink, as setup's
                LinkButton(
                    stringResource(R.string.models_open_file),
                    onOwnFile,
                    Modifier.padding(top = 10.dp),
                )
            }
        }
    }
    if (editing)
        LanguagesDialog(offers, langs, { Models.setLanguages(context, it) }, { editing = false })
    if (helping) RankHelp { helping = false }
}

/** What a 48 target stands beyond the Add a model row's 22 circle, above it and below. */
private val AddSlack = (48.dp - 22.dp) / 2
