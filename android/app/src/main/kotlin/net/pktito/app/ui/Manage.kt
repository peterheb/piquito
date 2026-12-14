package net.pktito.app.ui

import android.content.Context
import android.content.res.Resources
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import net.pktito.app.Download
import net.pktito.app.Editions
import net.pktito.app.Models
import net.pktito.app.Offer
import net.pktito.app.R
import net.pktito.app.Ranked
import net.pktito.app.Speakers
import net.pktito.app.words

/** What Manage models does with what it is asked. */
class ManageActions(
    val delete: (Offer) -> Unit,
    val deletePart: (Offer) -> Unit,
    val deleteOwn: () -> Unit,
    /** The speaker model deleted, or with part what a download of it kept (Speakers.delete). */
    val deleteSpeakers: (part: Boolean) -> Unit,
    /**
     * The download under way stopped and what it had deleted (Downloads.cancel), as the setup
     * screen's Cancel does.
     */
    val stop: () -> Unit,
    /**
     * A download Manage models offers: a model here on the CPU made faster, its NPU's edition
     * (Downloads.parts), an update, or a retired model's successor.
     */
    val faster: (Offer) -> Unit,
    /** A model here chosen, the one new transcriptions use. */
    val use: (Offer) -> Unit,
    /** Add a model, its own page (AddModel). */
    val add: () -> Unit,
    val close: () -> Unit,
    /** What the speaker models' set still lacks downloaded (Downloads.startSpeakers). */
    val updateSpeakers: () -> Unit = {},
)

/**
 * One thing the app keeps, or one it offers, as a row of Manage models: its key (its kind and its
 * name, "have:", "part:", "own:", "retired:", or the offers "faster:", "update:", "better:" and
 * "more:"), its name, its size, the line under it (its dots in the person's languages, or words),
 * whether it is a choice (a model here, the one in use chosen), the button an offer or a download
 * has in place of the menu, its Delete and the question before it, and what it takes, for the
 * total.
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
    /** an offer for the model above it, set in under it */
    val under: Boolean = false,
)

/**
 * Manage models, from the model menu (ModelButton; the 1.0 review's design, iOS's the same inside,
 * each platform's own frame): the person's languages, with Change; the models on this phone as
 * choices, the one chosen the one new transcriptions use, each with its dots in those languages and
 * a menu of its details and its Delete; under a model, what the core offers for it (the NPU's
 * edition, a newer build); a download under way with Stop, or one that stopped with Delete; a model
 * file of the person's own; Add a model…, setup's ranked list on a page of its own (AddModel); the
 * speaker models; and what they all take, with the room left. Android shows what the app keeps no
 * one but as one number in its settings, and only clearing all the app's storage would free it, the
 * recent list with it. In a window of Material's compact width (compact: under 600 dp, a phone's as
 * the screen's root measures it, MainActivity), Android's sheet from the screen's foot, where the
 * thumb is, closed by back, a swipe or a tap outside; in a wider one, a dialog in its middle, 440
 * dp wide grown with the text (withText). While a transcription runs, the model in use and the one
 * it loaded, if another was chosen since, keep their Delete dimmed: the second is mapped under the
 * transcription (Models.delete), the first will be the next one's. The toast is shown here while
 * this is up, over the screen's.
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
     * where its successor's would be, and under it the successor offered, by its name, with
     * Download, even after Not now on the start screen's line
     */
    retired: Offer? = null,
    /** The catalog ranked for languages (Models.ranked). */
    rank: (List<String>) -> List<Ranked> = { emptyList() },
) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    // the row whose question is up, by its key, kept through a turn of the
    // screen or a fold, which make the screen anew (the pkfold emulator,
    // 2026-10-30: the question went, Manage models stayed)
    var asking by rememberSaveable { mutableStateOf<String?>(null) }
    // the row whose details are open, by its key
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    var editing by rememberSaveable { mutableStateOf(false) }
    val langs = Models.languages.ifEmpty { listOf("en") }
    val ranked = remember(langs, offers) { rank(langs) }
    val ownBytes = remember(own) { own?.length() ?: 0L }
    val rows = buildList {
        for (r in ranked) {
            val o = offers.find { it.name == r.name } ?: continue
            val label = Models.label(res, o.key)
            val d = download?.takeIf { it.name == o.name }
            if (retired != null && retired.retiredBy == o.name) {
                val inUse = own == null && o.name == model
                add(
                    Row(
                        "retired:${retired.name}",
                        Models.label(res, retired.key),
                        sizeOf(res, retired.taken),
                        note = retired.name,
                        offer = retired,
                        on = inUse,
                        ask = ask(res, offers, model, retired, inUse, o.name),
                        delete = { a.delete(retired) },
                        enabled = !(running && (inUse || retired.files.any { it.path == loaded })),
                        bytes = retired.taken,
                    )
                )
                if (!o.have && d == null)
                    add(
                        Row(
                            "better:${o.name}",
                            res.getString(R.string.manage_better),
                            note = res.getString(R.string.manage_better_text, sizeOf(res, o.bytes)),
                            act = res.getString(R.string.manage_get),
                            onAct = { a.faster(o) },
                            under = true,
                        )
                    )
            }
            when {
                o.have -> {
                    val inUse = own == null && o.name == model
                    add(
                        Row(
                            "have:${o.name}",
                            label,
                            sizeOf(res, o.taken),
                            ranked = r,
                            offer = o,
                            on = inUse,
                            choose = { a.use(o) },
                            ask = ask(res, offers, model, o, inUse, o.name),
                            delete = { a.delete(o) },
                            enabled = !(running && (inUse || o.files.any { it.path == loaded })),
                            bytes = o.taken,
                        )
                    )
                    if (o.faster > 0 || o.update > 0) add(more(context, o, label, d, a))
                }
                // the NPU refused it, and the CPU's edition, its whole file, isn't
                // here: the slim file's row, to delete, the setup screen's Download
                // being for the whole one
                o.refused != null && d == null && o.partial == 0L && o.taken > 0 ->
                    add(
                        Row(
                            "refused:${o.name}",
                            label,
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
                            label,
                            sizeOf(res, o.bytes),
                            note =
                                res.getString(
                                    R.string.manage_downloading,
                                    sizeOf(res, d.got),
                                    sizeOf(res, d.total),
                                ),
                            act = res.getString(R.string.stop),
                            onAct = a.stop,
                            bytes = d.got,
                        )
                    )
                d != null || o.partial > 0 -> {
                    val got = d?.got ?: o.partial
                    add(
                        Row(
                            "part:${o.name}",
                            label,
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
    val speakerRow = speakers?.let { speakerRow(res, it, download, speakersHeld, a) }
    val all = rows + listOfNotNull(speakerRow)
    val panel =
        @Composable { edge: Dp ->
            Column(
                Modifier.fillMaxWidth().scrolls().padding(start = edge, end = edge, bottom = 24.dp)
            ) {
                SheetTitle(stringResource(R.string.manage_title))
                Row(
                    Modifier.fillMaxWidth().padding(top = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        stringResource(R.string.setup_your_langs, listOfLanguages(res, langs)),
                        style = Type.small,
                        color = p.inkMuted,
                        modifier = Modifier.weight(1f),
                    )
                    LinkButton(
                        stringResource(R.string.setup_change),
                        { editing = true },
                        Modifier.padding(start = 12.dp),
                    )
                }
                GroupLabel(
                    stringResource(
                        Editions.kind(
                            context,
                            R.string.manage_here_phone,
                            R.string.manage_here_tablet,
                            R.string.manage_here_computer,
                        )
                    ),
                    // the sheet's parts 24 apart (space-4), each heading 8 over
                    // its list (space-2), rows joined 2 apart, a list's link
                    // 16 under it (space-3); here 24 less the languages line's 4
                    // under its letters: 24 ink to ink
                    Modifier.padding(top = Space.space4 - 4.dp),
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
                        Line(speakerRow, false, onOpen = {}, onAsk = { asking = speakerRow.key })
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
    return res.getString(R.string.manage_ask_title, Models.label(res, o.key)) to text
}

/**
 * A row: its radio where it is a choice, its name and size, the line under it, its details where
 * they are open; at its end its menu (⋯: Details, Delete…), or the button its offer or download
 * has. The chosen one on the ground in an ink ring, the others on surface.
 */
@Composable
private fun Line(r: Row, open: Boolean, onOpen: () -> Unit, onAsk: () -> Unit) {
    val p = pk
    var menu by remember { mutableStateOf(false) }
    val choose = r.choose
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
            // one node to a reader, its name, size and dots with its state; the menu its own
            .then(
                if (choose != null || r.on)
                    Modifier.semantics(mergeDescendants = true) { selected = r.on }
                else Modifier
            )
            .padding(
                start = if (r.under) 42.dp else 14.dp,
                end = 4.dp,
                top = Space.space3,
                bottom = Space.space3,
            ),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (choose != null || r.on) Box(Modifier.padding(top = 4.dp)) { ChoiceRadio(r.on) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    r.title,
                    style =
                        if (r.under) Type.ui.copy(fontSize = 15.sp)
                        else Type.body.copy(fontSize = 16.sp, fontWeight = FontWeight.W700),
                    color = p.ink,
                    maxLines = 1,
                    overflow = TextOverflow.MiddleEllipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Spacer(Modifier.weight(1f).widthIn(min = 10.dp))
                if (r.size.isNotEmpty())
                    Text(r.size, style = Type.stamp, color = p.inkMuted, maxLines = 1)
            }
            if (r.ranked != null) LanguageDots(r.ranked, tag = false)
            else if (r.note.isNotEmpty()) Text(r.note, style = Type.small, color = p.inkMuted)
            if (open && r.offer != null) ModelDetails(r.offer, Modifier.padding(top = 10.dp))
        }
        if (r.act != null)
            PkButton(r.act, r.onAct, Modifier.widthIn(min = 72.dp).padding(end = 10.dp))
        else if (r.offer != null || r.ask != null)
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
    a: ManageActions,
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
                act = res.getString(R.string.stop),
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
        // comes, asked for here
        s.some ->
            Row(
                "more:${s.name}",
                title,
                note = res.getString(R.string.manage_speakers_more, sizeOf(res, s.bytes)),
                act = res.getString(R.string.manage_update_get),
                onAct = a.updateSpeakers,
            )
        else -> null
    }
}

/**
 * What Manage models offers for a model here (Offer.get): on the CPU, its NPU's edition, the slim
 * file and the graph, which take the whole file's place once the NPU runs the graph (Offer.faster):
 * Faster on this phone (or tablet, or computer: Editions.kind); or the catalog's newer build of a
 * file of the edition that runs (Offer.update), which takes the older one's place once no
 * transcription has the model (Transcriber.model). Its download's size, then how the download goes,
 * with Stop; what a download of it that stopped kept is the model row's, counted and deleted with
 * the rest of the model's files.
 */
private fun more(context: Context, o: Offer, label: String, d: Download?, a: ManageActions): Row {
    val res = context.resources
    val update = o.update > 0
    val title =
        if (update) res.getString(R.string.manage_update)
        else
            res.getString(
                Editions.kind(
                    context,
                    R.string.manage_faster_phone,
                    R.string.manage_faster_tablet,
                    R.string.manage_faster_computer,
                )
            )
    val bytes = if (update) o.update else o.faster
    val kept = o.get?.kept ?: 0
    val key = "${if (update) "update" else "faster"}:${o.name}"
    val get = { a.faster(o) }
    return when {
        d != null && d.going ->
            Row(
                key,
                title,
                note =
                    res.getString(
                        R.string.manage_downloading,
                        sizeOf(res, d.got),
                        sizeOf(res, d.total),
                    ),
                act = res.getString(R.string.stop),
                onAct = a.stop,
                under = true,
            )
        d != null && d.step == "failed" ->
            Row(
                key,
                title,
                note = words(res, d.problem?.key, d.problem?.host ?: ""),
                act = res.getString(R.string.download_try_again),
                onAct = get,
                under = true,
            )
        d != null || kept > 0 ->
            Row(
                key,
                title,
                note =
                    res.getString(
                        R.string.manage_paused,
                        sizeOf(res, d?.got ?: kept),
                        sizeOf(res, bytes),
                    ),
                act = res.getString(R.string.download_resume),
                onAct = get,
                under = true,
            )
        update ->
            Row(
                key,
                title,
                note = res.getString(R.string.manage_update_text, label, sizeOf(res, bytes)),
                act = res.getString(R.string.manage_update_get),
                onAct = get,
                under = true,
            )
        else ->
            Row(
                key,
                title,
                note = res.getString(R.string.manage_faster_text, label, sizeOf(res, bytes)),
                act = res.getString(R.string.manage_get),
                onAct = get,
                under = true,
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
 * person's languages, the models not on the phone as choices, the recommended one chosen where it
 * isn't here yet, those that are under On this phone, not choices; Download, which returns to
 * Manage models, where the new model shows how its download goes and is then the one in use; and a
 * model file of one's own.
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
) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    val langs = Models.languages.ifEmpty { listOf("en") }
    val list = remember(langs, offers) { rank(langs) }
    val offer = { r: Ranked -> offers.find { it.name == r.name } }
    val missing = list.filter { offer(it)?.have == false }
    val here = list.filter { offer(it)?.have == true }
    var choice by rememberSaveable(langs) { mutableStateOf("") }
    var editing by rememberSaveable { mutableStateOf(false) }
    val pick =
        missing.find { it.name == choice }
            ?: missing.find { it.recommended }
            ?: missing.firstOrNull()
    val title = stringResource(R.string.add_title)
    BoxWithConstraints(Modifier.fillMaxSize().semantics { paneTitle = title }) {
        val edge = if (maxWidth < 600.dp) 16.dp else 40.dp
        Column(
            Modifier.fillMaxSize()
                .scrolls()
                .padding(start = edge, end = edge, top = Space.space2, bottom = Space.space4)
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
            Row(
                Modifier.fillMaxWidth().padding(top = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    stringResource(R.string.add_ranked, listOfLanguages(res, langs)),
                    style = Type.small,
                    color = p.inkMuted,
                    modifier = Modifier.weight(1f),
                )
                LinkButton(
                    stringResource(R.string.setup_change),
                    { editing = true },
                    Modifier.padding(start = 12.dp),
                )
            }
            Column(
                // as setup's list: the heading line 8 over the cards (space-2),
                // the cards 8 apart, the next heading 24 under them (space-4),
                // the button 24 under the cards and its link 16 under it
                Modifier.padding(top = Space.space2).selectableGroup(),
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
                        LanguageDots(r)
                    }
                }
            }
            if (here.isNotEmpty()) {
                GroupLabel(
                    stringResource(
                        Editions.kind(
                            context,
                            R.string.models_kept_phone,
                            R.string.models_kept_tablet,
                            R.string.models_kept_computer,
                        )
                    ),
                    // 24 less the cards' 2 under their edge: 24 ink to ink
                    Modifier.padding(top = Space.space4 - 2.dp),
                )
                Column(
                    Modifier.padding(top = Space.space2),
                    verticalArrangement = Arrangement.spacedBy(Space.space2),
                ) {
                    for (r in here) {
                        val o = offer(r) ?: continue
                        ModelChoice(o, here = true) { LanguageDots(r) }
                    }
                }
            }
            val o = pick?.let(offer)
            if (o != null)
                PkButton(
                    if (o.partial > 0)
                        stringResource(
                            R.string.setup_download_rest,
                            sizeOf(res, o.bytes - o.partial),
                        )
                    else stringResource(R.string.setup_download, sizeOf(res, o.bytes)),
                    { onDownload(o) },
                    Modifier.fillMaxWidth().padding(top = Space.space4),
                    kind = Kind.Primary,
                    large = true,
                    enabled = download == null,
                    leading = Icons.download,
                )
            LinkButton(
                stringResource(R.string.models_open_file),
                onOwnFile,
                // 16 less the link's line over its letters: 17.5 under the button
                Modifier.align(Alignment.CenterHorizontally).padding(top = 13.dp),
            )
        }
    }
    if (editing)
        LanguagesDialog(offers, langs, { Models.setLanguages(context, it) }, { editing = false })
}

/** What a 48 target stands beyond the Add a model row's 22 circle, above it and below. */
private val AddSlack = (48.dp - 22.dp) / 2
