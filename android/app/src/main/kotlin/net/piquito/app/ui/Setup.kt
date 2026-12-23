package net.piquito.app.ui

import android.content.res.Resources
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import net.piquito.app.Copy
import net.piquito.app.Download
import net.piquito.app.Downloads
import net.piquito.app.Models
import net.piquito.app.Offer
import net.piquito.app.R
import net.piquito.app.Ranked
import net.piquito.app.Redo
import net.piquito.app.Speakers
import net.piquito.app.automatic
import net.piquito.app.mbIn
import net.piquito.app.percent
import net.piquito.app.progress
import net.piquito.app.widestProgress
import net.piquito.app.words

/** What the setup screen does with what it is asked. */
class SetupActions(
    /** Download a model and those that come with it, or go on with their download. */
    val download: (Offer, List<Offer>) -> Unit,
    /** Use a model that is here. */
    val use: (Offer) -> Unit,
    val pause: () -> Unit,
    val cancel: () -> Unit,
    val retry: () -> Unit,
    /** A model file of one's own, from the system's picker. */
    val ownFile: () -> Unit,
    val link: (String) -> Unit,
    val about: () -> Unit,
)

/**
 * The setup screen (ui/app.js, renderSetup): choose a speech model and download it, or use a model
 * file of one's own, in the desktop's modes, the choice, a download under way or paused, one that
 * failed; and one of Android's own, a model file of one's own being copied in (Models.open).
 * waiting counts the recordings opened or shared before there was a model, which are transcribed
 * once there is.
 */
@Composable
fun Setup(
    offers: List<Offer>,
    download: Download?,
    copying: Copy?,
    waiting: Int,
    /** What the speaker models still take, which the first download brings; 0 with them here. */
    speakers: Long,
    a: SetupActions,
    /** The catalog ranked for languages (Models.ranked). */
    rank: (List<String>) -> List<Ranked>,
) {
    when {
        copying != null -> Copying(copying, a)
        download == null -> Choose(offers, waiting, speakers, a, rank)
        download.step == "failed" -> Failed(download, a)
        // a page of its own for each download, the speaker models' after the
        // model's: its bar starts empty, not drawn back from full
        // setup's models and the speaker models after them one view (Downloads.shown)
        else ->
            key(Downloads.titled(LocalContext.current, download.name)) {
                Downloading(offers, download, waiting, a)
            }
    }
}

/** .pk-text: 400 15/1.5 */
private val Text15 = Type.body.copy(fontSize = 15.sp)

/**
 * The screen's frame (app.css, .pk-center > .pk-screen): a column 640 dp wide at most, 16 dp in
 * from a narrow window's sides, as every screen on a phone (it was 20; the layout audit,
 * 2026-11-01), and 40 from a wider one's, at least 520 tall where the window has that, in the
 * middle of the window; what it says at its top, 24 apart, and its foot at its bottom, 24 under
 * them at the least: the scale's step, as the start screen's (it was 20; the layout audit,
 * 2026-11-01). Taller than the window, it scrolls, a phone's foot staying in sight (Footed).
 */
@Composable
private fun Screen(
    top: @Composable ColumnScope.() -> Unit,
    foot: @Composable ColumnScope.() -> Unit,
) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // a phone's box the window's height, its foot where a thumb is, as
        // iOS's: 520 in the middle left a 200 dp band over the wordmark
        if (maxWidth < 600.dp) {
            Footed(
                fill = true,
                foot = {
                    Column(
                        Modifier.padding(horizontal = 16.dp)
                            .padding(top = Space.space3, bottom = Space.space4),
                        content = foot,
                    )
                },
            ) {
                Column(
                    // the wordmark on the start screen's line (SetupWordmark),
                    // the parts 24 apart, the foot at least that under them, 16
                    // of them its own
                    Modifier.padding(horizontal = 16.dp).padding(top = 11.dp, bottom = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(Space.space4),
                    content = top,
                )
            }
            return@BoxWithConstraints
        }
        val least = minOf(maxHeight, 520.dp)
        Box(
            Modifier.fillMaxSize().scrolls(),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier.widthIn(max = 640.dp)
                    .fillMaxWidth()
                    .heightIn(min = least)
                    // the wordmark on the start screen's line (SetupWordmark),
                    // the parts 24 apart, the foot at least that under them
                    // and 24 from the bottom (space-4)
                    .padding(start = 40.dp, end = 40.dp, top = 11.dp, bottom = Space.space4),
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(Space.space4), content = top)
                Column(Modifier.padding(top = Space.space4), content = foot)
            }
        }
    }
}

/**
 * The wordmark where the start screen's top row has it (Ready: 11 dp down, in the middle of the
 * model button's 40), so that it stays where it is as setup gives way to the start screen: 24 dp
 * down, setup's had sat 3 dp lower (the Robolectric shots, setup and ready, 2026-12-21). Its line
 * ends with the wordmark, so that the parts under it keep their 24.
 */
@Composable
private fun SetupWordmark(onAbout: () -> Unit) {
    Layout({ WordmarkButton(onAbout) }) { ms, c ->
        val w = ms[0].measure(c.copy(minHeight = 0))
        val down = maxOf(0, (40.dp.roundToPx() - w.height) / 2)
        layout(w.width, down + w.height) { w.place(0, down) }
    }
}

/** The screen's heading, and the words under it (.pk-intro). */
@Composable
private fun Intro(title: String, text: String? = null) {
    // the title's line, 6 over and under its letters, outside the 24 the
    // screen's parts stand apart: 24 from the wordmark's ink to its ink
    Column(Modifier.bleed(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // balanced, as the desktop's lead is (app.css, .pk-lead, text-wrap:
        // balance): a phone left "model" alone on the second line of
        // "Downloading the English model", and of "Choose a speech model" at
        // twice the text size (2026-11-01)
        Text(
            title,
            style = Type.lead.copy(lineBreak = LineBreak.Heading),
            color = pk.ink,
            modifier = Modifier.semantics { heading() },
        )
        if (text != null) Text(text, style = Text15, color = pk.ink)
    }
}

/**
 * Two things on a line, one at its start and one at its end, 16 dp apart at the least, else the
 * second under the first (.pk-spread, which wraps); on a line, their middles level, or their feet
 * where bottom is. Where widest is given, the two at their widest (drawn by it, never shown) decide
 * it: a download's line, beside its figure, went under it as the speed and time left came, and back
 * as they went (the Android sweep, 2026-12-07).
 */
@Composable
private fun Spread(
    bottom: Boolean = false,
    modifier: Modifier = Modifier,
    widest: @Composable () -> Unit = {},
    content: @Composable () -> Unit,
) {
    Layout(listOf(content, widest), modifier.fillMaxWidth()) { (ms, wide), c ->
        val gap = 16.dp.roundToPx()
        val free = c.copy(minWidth = 0, minHeight = 0)
        val ps = ms.map { it.measure(free) }
        val most = wide.map { it.measure(free) }.sumOf { it.width }
        val w = c.maxWidth
        if (ps.size < 2 || maxOf(ps.sumOf { it.width }, most) + gap <= w) {
            val h = ps.maxOfOrNull { it.height } ?: 0
            layout(w, h) {
                ps.forEachIndexed { i, p ->
                    val y = if (bottom) h - p.height else (h - p.height) / 2
                    p.place(if (i == 0) 0 else w - p.width, y)
                }
            }
        } else {
            layout(w, ps[0].height + gap + ps[1].height) {
                ps[0].place(0, 0)
                ps[1].place(0, ps[0].height + gap)
            }
        }
    }
}

/**
 * The choice (the 1.0 review's setup): the person's languages, with Change, and one card, the model
 * the core recommends on this phone for them (Models.ranked), with the languages of theirs it
 * covers and its details, then why it is the one; its button says what choosing it does. Where the
 * core recommends a model of one of their languages beside it (Ranked.beside), a card for each, a
 * sentence that says which transcribes what, and one button for them all. The switch over it,
 * Recommended or All models, lists every model, ranked for the person's languages, as a radio card
 * with its accuracy in each of them and its speed here (RankLine), the recommended one chosen and
 * open, with the way to a model file of one's own. Under either, How do I select a model? opens the
 * sheet that says how the list is ranked (RankHelp). A change of languages takes the choice back to
 * the recommendation for them.
 */
@Composable
private fun Choose(
    offers: List<Offer>,
    waiting: Int,
    speakers: Long,
    a: SetupActions,
    rank: (List<String>) -> List<Ranked>,
) {
    val res = LocalResources.current
    val context = LocalContext.current
    val langs = Models.languages.ifEmpty { listOf("en") }
    // less the models that take none of their languages (Ranked.takes)
    val list =
        remember(langs, offers, rank) {
            rank(langs).let { ranked -> ranked.filter { it.takes }.ifEmpty { ranked } }
        }
    val rec = list.firstOrNull { it.recommended } ?: list.firstOrNull() ?: return
    val beside =
        list
            .filter { it.beside != null }
            .mapNotNull { r -> offers.find { it.name == r.name }?.let { r to it } }
    var all by rememberSaveable { mutableStateOf(false) }
    var choice by rememberSaveable(langs) { mutableStateOf("") }
    var picking by rememberSaveable { mutableStateOf(false) }
    var helping by rememberSaveable { mutableStateOf(false) }
    val pick = if (all) list.find { it.name == choice } ?: rec else rec
    val chosen = offers.find { it.name == pick.name } ?: return
    // what the button downloads: the one chosen in the list, or the recommended one and those
    // beside it
    val with = if (all) emptyList() else beside.map { it.second }
    val get = (listOf(chosen) + with).filter { !it.have }
    val legend = stringResource(R.string.setup_legend)
    Screen(
        top = {
            SetupWordmark(a.about)
            Intro(stringResource(R.string.setup_title))
            // the languages a part of their own (LanguagesLine's 24), the
            // switch between the recommendation and every model 16 over what
            // it shows (space-3), the cards 8 apart (space-2), the card's
            // note 16 under it
            Column {
                LanguagesLine(
                    stringResource(R.string.setup_your_langs, listOfLanguages(res, langs))
                ) {
                    picking = true
                }
                Show(
                    all,
                    {
                        all = it
                        choice = ""
                    },
                    Modifier.padding(bottom = Space.space3),
                )
                if (!all) {
                    Column(verticalArrangement = Arrangement.spacedBy(Space.space2)) {
                        for ((r, o) in listOf(rec to chosen) + beside) key(o.name) {
                            ModelChoice(o, on = true, radio = false, details = true) {
                                Text(covers(res, o, r, langs), style = Text14, color = pk.inkMuted)
                            }
                        }
                    }
                    val why =
                        if (beside.isEmpty()) whyLine(context, rec, inList = false)
                        else pairLine(res, chosen, beside)
                    if (why.isNotEmpty())
                        Text(
                            why,
                            style = Text14,
                            color = pk.inkMuted,
                            modifier =
                                Modifier.padding(
                                    start = 2.dp,
                                    end = 2.dp,
                                    // 16 from the card to its ink (space-3),
                                    // less the note's line over its letters
                                    // (17.1 at 12)
                                    top = 11.dp,
                                ),
                        )
                    // 16 under the note, ink to ink: less the note's line under
                    // its letters and the link's over its own
                    RankHelpLink(
                        { helping = true },
                        Modifier.padding(top = if (why.isNotEmpty()) 10.dp else 13.dp),
                    )
                } else {
                    Column(
                        Modifier.selectableGroup().semantics { contentDescription = legend },
                        verticalArrangement = Arrangement.spacedBy(Space.space2),
                    ) {
                        for (r in list) {
                            val o = offers.find { it.name == r.name } ?: continue
                            val on = r.name == pick.name
                            ModelChoice(o, on = on, open = on, onTap = { choice = r.name }) {
                                RankLine(r, pair = beside.isNotEmpty())
                            }
                        }
                    }
                    // 16 under the cards, less the link's line over its letters
                    RankHelpLink({ helping = true }, Modifier.padding(top = 13.dp))
                    // a model file of one's own under every model's list, as
                    // the desktop's, 16 under the words over it, ink to ink
                    LinkButton(
                        stringResource(R.string.models_open_file),
                        a.ownFile,
                        Modifier.padding(top = 10.dp),
                    )
                }
            }
        },
        foot = {
            val bytes = get.sumOf { it.bytes }
            val kept = get.sumOf { it.partial }
            val go =
                when {
                    get.isEmpty() ->
                        stringResource(R.string.setup_use, Models.label(res, chosen.key))
                    kept > 0 ->
                        stringResource(R.string.setup_download_rest, sizeOf(res, bytes - kept))
                    else -> stringResource(R.string.setup_download, sizeOf(res, bytes))
                }
            // the note and what waits 16 under the button and each other, ink
            // to ink: 16 less the line each has over its letters
            val note = get.isNotEmpty() && speakers > 0
            Column {
                PkButton(
                    go,
                    { if (get.isEmpty()) a.use(chosen) else a.download(chosen, with) },
                    Modifier.fillMaxWidth(),
                    kind = Kind.Primary,
                    large = true,
                    leading = if (get.isEmpty()) Icons.check else Icons.download,
                )
                // what else the button downloads, said where it does (the desktop's
                // go-note): a line of its own, as a file waiting has the row below
                if (note)
                    Text(
                        stringResource(R.string.setup_then_speakers, mbIn(res, speakers)),
                        style = Type.small,
                        color = pk.inkMuted,
                        modifier = Modifier.padding(top = 12.dp),
                    )
                if (waiting > 0)
                    Text(
                        pluralStringResource(R.plurals.setup_waiting, waiting, waiting),
                        style = Type.small,
                        color = pk.inkMuted,
                        modifier =
                            Modifier.align(Alignment.End).padding(top = if (note) 9.dp else 13.dp),
                    )
            }
        },
    )
    if (picking)
        LanguagesDialog(offers, langs, { Models.setLanguages(context, it) }, { picking = false })
    if (helping) RankHelp { helping = false }
}

/**
 * Recommended or All models, over what it shows: the one card the core recommends, or every model
 * ranked for the person's languages, the recommended one chosen.
 */
@Composable
private fun Show(all: Boolean, onShow: (Boolean) -> Unit, modifier: Modifier = Modifier) =
    TwoWay(
        stringResource(R.string.setup_show_recommended),
        stringResource(R.string.setup_show_all),
        secondOn = all,
        onPick = onShow,
        modifier = modifier,
    )

/** The card's line and the note under it: .pk-text at 14. */
private val Text14 = Type.body.copy(fontSize = 14.sp)

/**
 * The recommended model and those beside it in a sentence, which transcribes what (app.js,
 * pairLine): "Piquito uses Haas for recordings in Japanese, and Cohere nano for the rest."
 */
private fun pairLine(res: Resources, general: Offer, beside: List<Pair<Ranked, Offer>>): String =
    res.getString(
        R.string.setup_why_pair,
        listOfNames(beside.map { Models.label(res, it.second.key) }),
        listOfLanguages(res, beside.mapNotNull { it.first.beside }),
        Models.label(res, general.key),
    )

/**
 * The languages of the person's a model covers, then how many more, and those it lacks: "Covers
 * English, Chinese and 12 more languages." The person's languages are listed with commas, the
 * sentence's own "and" before the count. A model beside the recommended one is for its own language
 * (pairLine), and the others are no lack of it.
 */
private fun covers(res: Resources, o: Offer, r: Ranked, langs: List<String>): String {
    val covered = langs.filter { it in o.languages }
    val more = o.languages.size - covered.size
    val line =
        if (more > 0 && covered.isNotEmpty())
            res.getQuantityString(
                R.plurals.setup_covers_more,
                more,
                covered.joinToString(", ") { Redo.name(it) },
                more,
            )
        else
            res.getString(
                R.string.setup_covers,
                listOfLanguages(res, covered.ifEmpty { o.languages }),
            )
    return if (r.lacks.isEmpty() || r.beside != null) line
    else line + " " + res.getString(R.string.setup_lacks, listOfLanguages(res, r.lacks))
}

/**
 * A download under way (app.js, downloadHtml): the model's, from where, how far in a figure and in
 * megabytes, at what speed and how long is left, its bar, and the buttons to pause it or let it go.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Downloading(offers: List<Offer>, d: Download, waiting: Int, a: SetupActions) {
    val p = pk
    val res = LocalResources.current
    // setup's models and the speaker models after them as one download, under their title
    val context = LocalContext.current
    val shown = Downloads.shown(context, d)
    // the files it brings: setup's several together, the speaker models after them on their own
    val files = Downloads.titled(context, d.name).takeIf { d.name in it } ?: listOf(d.name)
    val done = if (shown.total > 0) shown.got.toDouble() / shown.total else 0.0
    val paused = d.step == "paused"
    Screen(
        top = {
            SetupWordmark(a.about)
            Intro(
                Downloads.title(context, d.name, offers),
                stringResource(
                    R.string.download_from,
                    listOfNames(files),
                    d.host.ifEmpty { "models.piquito.net" },
                ),
            )
            Column(
                Modifier.padding(top = 8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Spread(
                    bottom = true,
                    widest = {
                        // measured and never placed, nor read out; from the
                        // totals the line shows, the speaker models' or a
                        // job's with the model's, which can have a digit more
                        // than its own (Copilot's review of PR #26)
                        Row(Modifier.clearAndSetSemantics {}) {
                            Figure(100)
                            Text(widestProgress(res, shown), style = Type.stamp)
                        }
                    },
                ) {
                    // how much has come, while a file is checked as well: an
                    // edition's first file checked read 100% before the next
                    // took it back to its share (nano's slim .pkf, 27% of the
                    // S25's edition; Peter's S25, rc.3)
                    Figure(percent(done))
                    Text(
                        progress(res, shown),
                        style = Type.stamp,
                        color = p.inkMuted,
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                }
                Bar(done, stopped = d.step != "downloading", stringResource(R.string.download_bar))
            }
        },
        foot = {
            FlowRow(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                PkButton(
                    stringResource(
                        if (paused) R.string.download_resume else R.string.download_pause
                    ),
                    if (paused) a.retry else a.pause,
                    kind = if (paused) Kind.Primary else Kind.Default,
                    large = true,
                    enabled = d.step != "checking",
                )
                PkButton(
                    stringResource(R.string.download_cancel),
                    a.cancel,
                    kind = Kind.Ghost,
                    large = true,
                )
                if (waiting > 0)
                    Text(
                        pluralStringResource(R.plurals.setup_waiting, waiting, waiting),
                        style = Type.small,
                        color = p.inkMuted,
                        textAlign = TextAlign.End,
                        modifier = Modifier.weight(1f),
                    )
            }
        },
    )
}

/**
 * A download that stopped (app.js, failedHtml): what stopped it in a few words, what it has kept,
 * whether it is trying again by itself, the particulars folded away, and the ways on: try again, a
 * model file of one's own, or let it go.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Failed(download: Download, a: SetupActions) {
    val p = pk
    val res = LocalResources.current
    val d = Downloads.shown(LocalContext.current, download)
    val done = if (d.total > 0) d.got.toDouble() / d.total else 0.0
    Screen(
        top = {
            SetupWordmark(a.about)
            Intro(words(res, d.problem?.key, d.problem?.host ?: ""))
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Bar(done, stopped = true, stringResource(R.string.download_bar_stopped))
                Spread {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(Icons.alert, null, tint = p.err, modifier = Modifier.size(16.dp))
                        Text(
                            if (d.got > 0)
                                stringResource(
                                    R.string.download_stopped_at,
                                    mbIn(res, d.got),
                                    mbIn(res, d.total),
                                )
                            else stringResource(R.string.download_nothing_yet),
                            style = Type.small,
                            color = p.err,
                        )
                    }
                    if (d.retry && !d.trying)
                        Text(
                            stringResource(R.string.download_retrying),
                            style = Type.small,
                            color = p.inkMuted,
                        )
                }
            }
            val detail = d.problem?.detail ?: ""
            if (detail.isNotEmpty()) Details(detail)
        },
        foot = {
            FlowRow(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PkButton(
                    stringResource(
                        if (d.trying) R.string.download_trying else R.string.download_try_again
                    ),
                    a.retry,
                    kind = Kind.Primary,
                    large = true,
                    enabled = !d.trying,
                )
                // a model file of one's own is no way on for the speaker models
                if (d.name != Speakers.offer?.name)
                    PkButton(stringResource(R.string.models_open_file), a.ownFile, large = true)
                PkButton(
                    stringResource(R.string.download_cancel),
                    a.cancel,
                    kind = Kind.Ghost,
                    large = true,
                )
            }
        },
    )
}

/**
 * A failure's particulars, folded away under Details (.pk-details), in mono, to select and copy.
 */
@Composable
private fun Details(detail: String) {
    val p = pk
    var open by rememberSaveable { mutableStateOf(false) }
    Column(
        Modifier.fillMaxWidth()
            .background(p.sunk, Corner)
            .padding(horizontal = 14.dp, vertical = 12.dp)
    ) {
        Row(
            Modifier.bleed(6.dp, 6.dp)
                .control(CornerSm) { open = !open }
                .semantics {
                    if (open)
                        collapse {
                            open = false
                            true
                        }
                    else
                        expand {
                            open = true
                            true
                        }
                }
                .padding(6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                Icons.down,
                null,
                tint = p.ink,
                modifier = Modifier.size(16.dp).rotate(if (open) 0f else -90f),
            )
            Text(stringResource(R.string.download_details), style = Type.ui, color = p.ink)
        }
        if (open)
            SelectionContainer {
                Text(
                    detail,
                    style = Type.stamp,
                    color = p.ink,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }
    }
}

/**
 * A model file of one's own on its way in (Models.open), as a download is shown: Android's own
 * step, where the desktop uses a file where it is.
 */
@Composable
private fun Copying(c: Copy, a: SetupActions) {
    val p = pk
    val res = LocalResources.current
    val done = if (c.checking) 1.0 else if (c.total > 0) c.got.toDouble() / c.total else 0.0
    Screen(
        top = {
            SetupWordmark(a.about)
            Intro(stringResource(R.string.copy_title), c.name)
            Column(
                Modifier.padding(top = 8.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Spread(bottom = true) {
                    Figure(percent(done))
                    Text(
                        when {
                            c.checking -> res.getString(R.string.download_checking)
                            c.total > 0 ->
                                res.getString(
                                    R.string.download_progress,
                                    mbIn(res, c.got),
                                    mbIn(res, c.total),
                                )
                            else -> res.getString(R.string.setup_size, mbIn(res, c.got))
                        },
                        style = Type.stamp,
                        color = p.inkMuted,
                        modifier = Modifier.padding(bottom = 4.dp),
                    )
                }
                Bar(done, stopped = false, stringResource(R.string.copy_title))
            }
        },
        foot = {
            Row {
                PkButton(
                    stringResource(R.string.download_cancel),
                    a.cancel,
                    kind = Kind.Ghost,
                    large = true,
                    enabled = !c.checking,
                )
            }
        },
    )
}

/** How far, as the desktop's figure is set (.pk-figure, 700 64/0.9, its digits tabular). */
@Composable
private fun Figure(percent: Int) {
    val style = Type.figure.copy(fontFeatureSettings = "tnum")
    Text("$percent%", style = style, color = pk.ink, modifier = Modifier.cssLine(style))
}

/**
 * A download's bar (.pk-bar): 6 dp on sunk, its fill the waveform's blue on the light theme and
 * plume on the dark (their contrast with the track, app.css), ink-muted while it is stopped, moving
 * as the desktop's does.
 */
@Composable
private fun Bar(done: Double, stopped: Boolean, label: String) {
    val p = pk
    val shown by animateFloatAsState(done.toFloat().coerceIn(0f, 1f), tween(300), label = "bar")
    Box(
        Modifier.fillMaxWidth()
            .height(6.dp)
            .clip(RoundedCornerShape(Radius.radiusDot))
            .background(p.sunk)
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(done.toFloat().coerceIn(0f, 1f), 0f..1f)
            }
    ) {
        Box(
            Modifier.fillMaxHeight()
                .fillMaxWidth(shown)
                .background(if (stopped) p.inkMuted else if (p === Dark) p.plume else p.wave)
        )
    }
}

/**
 * The model in use on the start screen's top edge, a ghost button whose menu is the desktop's
 * (app.js, modelMenu), with the models here that take a language's recordings from it, "Cohere nano
 * + Haas" (Models.inUse): what the model in use is asked, the models here to choose from, and
 *   Manage models. First the Transcript choice, Verbatim or Clean, where the model in use writes
 *   both (Offer.clean), one choice for every such model (Models.clean). Then Automatic, where
 *   models here divide the languages between them, and which it uses for which (automatic); and
 *   each model here, and the one in use, by its full name, the one in use checked, under it that it
 *   is for every recording, or its one language, where Automatic is offered; a model file of one's
 *   own while it is in use. Then Manage models, where what each is for, the others to download and
 *   Open a model file are (Manage, AddModel), with room to say so, and where what they take is
 *   deleted, as the desktop's Store edition has it in place of Show in File Explorer: the app's
 *   storage is no folder the person can open.
 */
@Composable
fun ModelButton(
    offers: List<Offer>,
    model: String?,
    own: String?,
    /** the Transcript choice (Models.clean) */
    clean: Boolean,
    /** a model chosen, or null, Automatic (Models.choose) */
    onPick: (Offer?) -> Unit,
    onClean: (Boolean) -> Unit,
    onManage: () -> Unit,
    /** the one in use is for every recording (Models.alone) */
    alone: Boolean = false,
) {
    val p = pk
    val res = LocalResources.current
    var open by remember { mutableStateOf(false) }
    val label = own ?: Models.inUse(res, offers, model, alone)
    val auto = automatic(offers, model)
    val onAuto = own == null && !alone && auto?.general?.name == model
    val check =
        @Composable { Icon(Icons.check, null, tint = p.ink, modifier = Modifier.size(16.dp)) }
    // what the model in use writes: a file of one's own is never a known
    // catalog model here, as the desktop's may be (model_file_is), since a
    // byte-for-byte copy of one becomes that model as it comes in (Models.take)
    val writesClean = own == null && offers.find { it.name == model }?.clean == true
    // its chevron's ink on the column's edge, as the desktop's
    // (#ready-model): its padding, 12, outside it, and the 3.3 dp the ink
    // stands in the chevron's 16 dp box (Feather's down, from 5 of 24 with
    // its stroke); at 12 the ink stood 3.2 in (the layout audit, 2026-11-01)
    val hang = 12.dp + 16.dp * 5 / 24
    Box {
        PkButton(
            label,
            { open = true },
            Modifier.offset(x = hang),
            kind = Kind.Ghost,
            trailing = Icons.down,
            file = own != null,
            held = open,
            // "Model: Cohere 2B, drop-down list": the name alone said nothing of what it was
            label = stringResource(R.string.model_label, label),
            role = Role.DropdownList,
        )
        // the menu's end on the button's, not on the box it hangs past (it
        // stood 15.3 dp in from the button's on rc.3)
        Menu(open, { open = false }, shift = hang) {
            if (writesClean) {
                MenuHead(stringResource(R.string.models_transcript))
                for (c in listOf(false, true)) Item(
                    stringResource(if (c) R.string.models_clean else R.string.models_verbatim),
                    null,
                    hint = if (c == clean) check else null,
                    selected = c == clean,
                ) {
                    open = false
                    if (c != clean) onClean(c)
                }
                MenuLine()
            }
            // the models here: a menu of what can be chosen now. A retired
            // model in use is its successor's row (Models.model), and is here.
            if (auto != null) {
                val langs = Models.languages.ifEmpty { listOf("en") }
                Item(
                    stringResource(R.string.models_auto),
                    null,
                    hint = if (onAuto) check else null,
                    selected = onAuto,
                    note = AnnotatedString(Models.automaticLine(res, auto, langs, offers)),
                ) {
                    open = false
                    if (!onAuto) onPick(null)
                }
            }
            for (o in offers) {
                val on = own == null && !onAuto && o.name == model
                if (!o.have && !on) continue
                val its =
                    when {
                        auto == null -> null
                        o.languages.size == 1 -> Models.about(res, o.key)
                        else -> stringResource(R.string.models_for_all)
                    }
                Item(
                    Models.full(res, o.key),
                    null,
                    hint = if (on) check else null,
                    selected = on,
                    note = its?.let(::AnnotatedString),
                ) {
                    open = false
                    if (!on) onPick(o)
                }
            }
            if (own != null) Item(own, null, hint = check, selected = true) { open = false }
            MenuLine()
            Item(stringResource(R.string.models_manage), null) {
                open = false
                onManage()
            }
        }
    }
}
