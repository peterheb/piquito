package net.piquito.app.ui

import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.fromHtml
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import java.text.DateFormat
import java.text.SimpleDateFormat
import java.util.Locale
import net.piquito.app.Editions
import net.piquito.app.Engine
import net.piquito.app.Models
import net.piquito.app.Offer
import net.piquito.app.R
import net.piquito.app.Ranked
import net.piquito.app.Redo
import org.json.JSONArray
import org.json.JSONObject

/**
 * A model as setup, Add a model and Transcribe again show it (the 1.0 review's card; iOS's
 * ModelChoice): its radio where it is one of several, its name and its size (or that it is here),
 * who made it and its id, then one line of what it does for the person (its dots in each of their
 * languages, or the languages it covers, given by the caller), and its details where they are open.
 * The chosen one on the ground in an ink ring, the others on surface; one that is here, in Add a
 * model, on no ground in a thin ring, its radio faint, not a choice.
 */
@Composable
fun ModelChoice(
    o: Offer,
    on: Boolean = false,
    radio: Boolean = true,
    here: Boolean = false,
    /** what stands where the size does: the size, or that it is here */
    size: String? = null,
    open: Boolean = false,
    /** a Details link under it, which opens it (setup's one card, Add a model's) */
    details: Boolean = false,
    enabled: Boolean = true,
    onTap: (() -> Unit)? = null,
    line: @Composable () -> Unit,
) {
    val p = pk
    val res = LocalResources.current
    var shown by rememberSaveable(o.name) { mutableStateOf(false) }
    val isOpen = open || shown
    val ground =
        when {
            here -> Color.Transparent
            on -> p.ground
            else -> p.surface
        }
    Row(
        Modifier.fillMaxWidth()
            .then(
                when {
                    here -> Modifier.border(1.dp, p.sunk, Corner)
                    on -> Modifier.border(2.dp, p.ink, Corner)
                    else -> Modifier
                }
            )
            .then(
                if (onTap != null && !here)
                    Modifier.control(
                        Corner,
                        ground,
                        enabled = enabled,
                        role = if (radio) Role.RadioButton else Role.Button,
                        onClick = onTap,
                    )
                else Modifier.background(ground, Corner)
            )
            .then(if (radio && !here) Modifier.semantics { selected = on } else Modifier)
            // 16 round (space-3); under a Details link 8, its target's 8 under
            // its words making the 16, so the foot is as deep as the top
            .padding(
                start = Space.space3,
                end = Space.space3,
                top = Space.space3,
                bottom = if (details && !isOpen) Space.space3 - Space.space2 else Space.space3,
            )
    ) {
        if (radio) {
            Box(Modifier.padding(top = Space.space1).alpha(if (here) 0.35f else 1f)) {
                ChoiceRadio(on)
            }
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            NameAndSize(
                { Text(Models.label(res, o.key), style = ChoiceName, color = p.ink) },
                {
                    Text(
                        size
                            ?: if (o.have) stringResource(R.string.models_downloaded)
                            else sizeOf(res, o.bytes),
                        style = Type.stamp,
                        color = p.inkMuted,
                        maxLines = 1,
                    )
                },
            )
            Text(
                byLine(o),
                style = Type.small,
                color = p.inkMuted,
                // the name's line under its letters makes the rest: 11 ink to ink,
                // as the byline to the dots
                modifier = Modifier.padding(top = 2.dp),
            )
            // the card's lines 4 apart (space-1), its details 8 under them (space-2)
            Box(Modifier.padding(top = Space.space1)) { line() }
            // why its download is the CPU's edition: the NPU refused it here
            // (Offer.refused), not a model never downloaded
            if (!o.have && o.refused != null)
                Text(
                    Editions.cpuGetWords(LocalContext.current, o.bytes),
                    style = Type.small,
                    color = p.inkMuted,
                    modifier = Modifier.padding(top = Space.space1),
                )
            if (isOpen) ModelDetails(o, Modifier.padding(top = Space.space2))
            else if (details)
                Text(
                    stringResource(R.string.setup_details),
                    style = Type.small.copy(textDecoration = TextDecoration.Underline),
                    color = p.ink,
                    modifier =
                        Modifier.align(Alignment.End)
                            .control(CornerSm, onClick = { shown = true })
                            .padding(horizontal = 4.dp, vertical = 8.dp),
                )
        }
    }
}

/** A model's name on its card: 17/700, the card's .nm. */
private val ChoiceName =
    TextStyle(
        fontFamily = Fonts.sans,
        fontWeight = FontWeight.W700,
        fontSize = 17.sp,
        lineHeight = 1.3.em,
        lineHeightStyle = CssLine,
        letterSpacing = (-0.01).em,
    )

/**
 * A name and its size on one line, the size at the line's end, while the two fit 12 dp apart; else
 * the size under the name: at twice the text size a phone's card has no room for both.
 */
@Composable
private fun NameAndSize(name: @Composable () -> Unit, size: @Composable () -> Unit) {
    Layout({
        name()
        size()
    }) { ms, c ->
        val gap = 12.dp.roundToPx()
        val loose = c.copy(minWidth = 0, minHeight = 0)
        val n = ms[0].measure(loose)
        val s = ms[1].measure(loose)
        if (n.width + gap + s.width <= c.maxWidth) {
            val h = maxOf(n.height, s.height)
            layout(c.maxWidth, h) {
                n.place(0, 0)
                // on the name's baseline, give or take: the two faces' feet level
                s.place(c.maxWidth - s.width, (n.height - s.height) / 2)
            }
        } else
            layout(c.maxWidth, n.height + s.height) {
                n.place(0, 0)
                s.place(0, n.height)
            }
    }
}

/**
 * Who made a model and its id, the id in the mono face: "by Cohere, cohere-transcribe-2.0-nano".
 */
@Composable
fun byLine(o: Offer): AnnotatedString {
    val text = stringResource(R.string.setup_by, o.by, o.name)
    return remember(text, o.name) {
        buildAnnotatedString {
            append(text)
            val at = text.lastIndexOf(o.name)
            if (at >= 0)
                addStyle(
                    SpanStyle(fontFamily = Fonts.mono, fontSize = 12.sp),
                    at,
                    at + o.name.length,
                )
        }
    }
}

/**
 * What a model does in the person's languages, its card's line (app.js, rankHtml): the ones it
 * alone is offered for in words ("The only model for Kazakh"), where a meter would compare it with
 * nothing; its accuracy meter in each of the others it is offered for, named (only the name where
 * it has no rate there); those it lacks together ("Lacks Chinese"); its speed here in bolts, where
 * it is offered for one of them, since a model that transcribes none of them is no choice for them
 * however fast; and the Recommended tag at the end, with why it is the one under the line where the
 * line does not say it already.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RankLine(r: Ranked, tag: Boolean = true) {
    val p = pk
    val context = LocalContext.current
    val res = LocalResources.current
    val words = Type.small.copy(fontSize = 14.sp)
    val tagged = tag && r.recommended
    val why = if (tagged) whyLine(context, r, inList = true) else ""
    Column {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            if (r.only.isNotEmpty())
                Text(
                    stringResource(R.string.models_only, listOfLanguages(res, r.only)),
                    style = words,
                    color = p.inkMuted,
                )
            for ((lang, n) in r.dots) {
                if (n == null || lang in r.only) continue
                val name = Redo.name(lang)
                val said = if (n > 0) stringResource(R.string.models_accuracy_in, name, n) else name
                Row(
                    Modifier.clearAndSetSemantics { contentDescription = said },
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (n > 0) Meter(n)
                    Text(name, style = words, color = p.inkMuted)
                }
            }
            if (r.lacks.isNotEmpty())
                Text(
                    stringResource(R.string.models_lacks, listOfLanguages(res, r.lacks)),
                    style = words,
                    color = p.inkMuted,
                )
            if (r.dots.any { it.second != null }) Bolts(r.bolts)
            if (tagged)
                Text(
                    stringResource(R.string.models_recommended),
                    style = Type.ui.copy(fontSize = 13.sp),
                    color = p.ink,
                    modifier =
                        Modifier.background(p.sunk, RoundedCornerShape(999.dp))
                            .padding(horizontal = 9.dp, vertical = 1.dp),
                )
        }
        // the card's lines 4 apart (space-1), as the line under the byline
        if (why.isNotEmpty())
            Text(
                why,
                style = Type.small,
                color = p.inkMuted,
                modifier = Modifier.padding(top = Space.space1),
            )
    }
}

/**
 * Why the recommended model is the one, in a sentence (app.js, whyLine): that none covers all of
 * the person's languages, where none does; else the rule's reason (editions.rs, Why), said of the
 * languages of theirs it covers, or of this phone where its speed here decided it. In a list
 * (inList), nothing where the card's line says it already ("The only model for Kazakh"). "" where
 * the core gave no reason.
 */
fun whyLine(context: Context, r: Ranked, inList: Boolean): String {
    val res = context.resources
    val codes = r.dots.filter { it.second != null }.map { it.first }
    val has = listOfLanguages(res, codes)
    if (r.lacks.isNotEmpty()) return res.getString(R.string.setup_why_most)
    // with several languages each reason holds among the models that cover them all (editions.rs,
    // recommend), and the sentence says so: "The most accurate model for Russian and English" read
    // as the most accurate in each, where GigaAM has 4 units in English and nano 5 (app.js,
    // whyLine)
    val many = codes.size > 1
    return when (r.why) {
        "only" ->
            // the card's line names the languages only it takes, so the sentence adds nothing where
            // those are all of them; with Kazakh and English it says it covers both (app.js,
            // whyLine)
            if (inList && codes.all { it in r.only }) ""
            else
                res.getString(
                    if (many) R.string.setup_why_only_many else R.string.setup_why_only,
                    has,
                )
        "runs_well" ->
            if (many)
                res.getString(
                    Editions.kind(
                        context,
                        R.string.setup_why_runs_well_many_phone,
                        R.string.setup_why_runs_well_many_tablet,
                        R.string.setup_why_runs_well_many_computer,
                    ),
                    has,
                )
            else
                res.getString(
                    Editions.kind(
                        context,
                        R.string.setup_why_runs_well_phone,
                        R.string.setup_why_runs_well_tablet,
                        R.string.setup_why_runs_well_computer,
                    )
                )
        "fastest" ->
            if (many)
                res.getString(
                    Editions.kind(
                        context,
                        R.string.setup_why_fastest_many_phone,
                        R.string.setup_why_fastest_many_tablet,
                        R.string.setup_why_fastest_many_computer,
                    ),
                    has,
                )
            else
                res.getString(
                    Editions.kind(
                        context,
                        R.string.setup_why_fastest_phone,
                        R.string.setup_why_fastest_tablet,
                        R.string.setup_why_fastest_computer,
                    )
                )
        "accurate" ->
            res.getString(
                if (many) R.string.setup_why_accurate_many else R.string.setup_why_accurate,
                has,
            )
        "faster" ->
            if (many) res.getString(R.string.setup_why_faster_many, has)
            else res.getString(R.string.setup_why_faster)
        "smaller" ->
            if (many) res.getString(R.string.setup_why_smaller_many, has)
            else res.getString(R.string.setup_why_smaller)
        else -> ""
    }
}

/**
 * A meter's and the bolts' unlit parts (app.css, --unlit): ink-muted half into the ground, so that
 * each says how many of how many, on a card's surface as on the ground.
 */
@Composable private fun unlit() = lerp(pk.ground, pk.inkMuted, 0.5f)

/**
 * Accuracy as five units, n lit (app.css, .pk-meter): blocks wider than tall, the ▰ of a level
 * meter, 3 apart so that five lit read as five, not a dashed line; as large as the words beside it
 * are (withText), at twice the text size as at its own. Silent: its row says it in words
 * (models_accuracy_in).
 */
@Composable
fun Meter(n: Int, modifier: Modifier = Modifier) {
    val p = pk
    val off = unlit()
    val unit = RoundedCornerShape(1.5.dp.withText())
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(3.dp.withText())) {
        for (i in 1..5) Box(
            Modifier.size(9.dp.withText(), 6.dp.withText())
                .background(if (i <= n) p.ink else off, unit)
        )
    }
}

/**
 * Speed on this phone as three bolts, n lit (app.css, .pk-bolts), as large as the words beside them
 * (withText), read as "Speed: fast" where said; the help sheet's drawing is silent.
 */
@Composable
fun Bolts(n: Int, said: Boolean = true) {
    val p = pk
    val off = unlit()
    val words =
        stringResource(
            when (n) {
                3 -> R.string.models_speed_3
                2 -> R.string.models_speed_2
                else -> R.string.models_speed_1
            }
        )
    Row(Modifier.clearAndSetSemantics { if (said) contentDescription = words }) {
        for (i in 1..3) Icon(
            Icons.bolt,
            null,
            Modifier.size(14.dp.withText()),
            tint = if (i <= n) p.ink else off,
        )
    }
}

/** How do I select a model?, a link under a list of models, which opens RankHelp. */
@Composable
fun RankHelpLink(onClick: () -> Unit, modifier: Modifier = Modifier) =
    LinkButton(stringResource(R.string.models_how), onClick, modifier)

/**
 * How do I select a model? (app.js, openRankHelp): how the list is ranked, accuracy and speed each
 * beside its drawing so that the sheet shows which is which, then what the recommendation is. A
 * bottom sheet on a phone's width, the floating panel of a wider screen (PkSheet).
 */
@Composable
fun RankHelp(onClose: () -> Unit) {
    val p = pk
    val compact = LocalConfiguration.current.screenWidthDp < 600
    val text = Type.ui.copy(fontWeight = FontWeight.W400)
    // the drawings on the first line's middle, a line of the words tall
    val line = with(LocalDensity.current) { (14 * 1.4).sp.toDp() }
    val accuracy = stringResource(R.string.models_how_accuracy)
    val speed = stringResource(R.string.models_how_speed)
    PkSheet(compact, onClose) { edge ->
        Column(
            Modifier.fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(start = edge, end = edge, bottom = Space.space4)
        ) {
            SheetTitle(stringResource(R.string.models_how))
            // 16 under the title (space-3), as Transcribe again's parts; the
            // paragraphs 12 apart and the list's items 8, the desktop's
            Text(
                stringResource(R.string.models_how_ranked),
                style = text,
                color = p.ink,
                modifier = Modifier.padding(top = Space.space3),
            )
            val column = 57.dp.withText()
            val floor = wordsFloor()
            for ((said, mark) in
                listOf<Pair<String, @Composable () -> Unit>>(
                    accuracy to { Meter(4) },
                    speed to { Bolts(2, said = false) },
                )) {
                val words =
                    @Composable { m: Modifier ->
                        Text(
                            remember(said) { AnnotatedString.fromHtml(said) },
                            style = text,
                            color = p.ink,
                            modifier = m,
                        )
                    }
                // the drawing in a column as wide as the meter, 12 from the
                // words; over them where that would leave the words less than
                // their floor, as at twice the text size on a phone
                BoxWithConstraints(Modifier.padding(top = Space.space2)) {
                    if (maxWidth - column - 12.dp >= floor)
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Box(
                                Modifier.width(column).height(line),
                                contentAlignment = Alignment.CenterStart,
                            ) {
                                mark()
                            }
                            words(Modifier.weight(1f))
                        }
                    else
                        Column(verticalArrangement = Arrangement.spacedBy(Space.space1)) {
                            mark()
                            words(Modifier)
                        }
                }
            }
            Text(
                stringResource(R.string.models_how_recommended),
                style = text,
                color = p.ink,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
    }
}

/**
 * What a model is, under its card once it is open, or under its row in Manage models: every
 * language it transcribes, when it came out, its license and its page (Engine.credits).
 */
@Composable
fun ModelDetails(o: Offer, modifier: Modifier = Modifier) {
    val p = pk
    // none where the engine isn't loaded (the JVM's tests): its license and page left out
    val credit =
        remember(o.name) {
            runCatching { JSONArray(Engine.credits()) }
                .getOrNull()
                ?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } }
                ?.find { it.getString("name") == o.name }
        }
    val label = Type.ui.copy(fontSize = 13.sp)
    val value = Type.small
    val labels =
        listOfNotNull(
            stringResource(R.string.details_languages),
            if (o.released.isNotEmpty()) stringResource(R.string.details_released) else null,
            if (credit != null) stringResource(R.string.details_license) else null,
            if (credit != null) stringResource(R.string.details_source) else null,
        )
    val measurer = rememberTextMeasurer()
    val floor = wordsFloor()
    BoxWithConstraints(modifier) {
        // the labels' column as wide as the widest label whole, the values beside it while that
        // leaves them the words' floor, else each label over its value, as iOS's (Choices.swift,
        // ModelDetails): at 2.0 a 76 dp column left a language a line
        val column =
            with(LocalDensity.current) {
                labels.maxOf { measurer.measure(it, label, softWrap = false).size.width }.toDp()
            }
        val beside = maxWidth - column - 8.dp >= floor
        val row =
            @Composable { k: String, v: @Composable () -> Unit ->
                if (beside)
                    Row(Modifier.padding(vertical = 2.dp)) {
                        Text(k, style = label, color = p.ink, modifier = Modifier.width(column))
                        Spacer(Modifier.width(8.dp))
                        Box(Modifier.weight(1f)) { v() }
                    }
                else
                    Column(Modifier.padding(vertical = 4.dp)) {
                        Text(k, style = label, color = p.ink)
                        v()
                    }
            }
        DetailsRows(o, credit, row, value)
    }
}

/** ModelDetails' rule and rows, each by row, beside or stacked as ModelDetails chose. */
@Composable
private fun DetailsRows(
    o: Offer,
    credit: JSONObject?,
    row: @Composable (String, @Composable () -> Unit) -> Unit,
    value: TextStyle,
) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    Column {
        Box(Modifier.fillMaxWidth().height(1.dp).background(p.sunk))
        Spacer(Modifier.height(Space.space2))
        row(stringResource(R.string.details_languages)) {
            Text(
                listOfLanguages(res, o.languages.sortedBy { Redo.name(it) }),
                style = value,
                color = p.inkMuted,
            )
        }
        if (o.released.isNotEmpty())
            row(stringResource(R.string.details_released)) {
                Text(released(o.released), style = value, color = p.inkMuted)
            }
        if (credit != null) {
            row(stringResource(R.string.details_license)) {
                Text(credit.getString("license"), style = value, color = p.inkMuted)
            }
            val source = credit.getString("source")
            val host = runCatching { java.net.URI(source).host }.getOrNull() ?: source
            row(stringResource(R.string.details_source)) {
                Row(
                    Modifier.control(CornerSm, role = Role.Button, label = source) {
                        runCatching {
                            context.startActivity(
                                android.content.Intent(
                                    android.content.Intent.ACTION_VIEW,
                                    android.net.Uri.parse(source),
                                )
                            )
                        }
                    },
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        host,
                        style = value.copy(textDecoration = TextDecoration.Underline),
                        color = p.ink,
                    )
                    Icon(Icons.external, null, tint = p.ink, modifier = Modifier.size(12.dp))
                }
            }
        }
    }
}

/** "2026-12-07" as the person's calendar says a day, "December 7, 2026"; a month alone as one. */
private fun released(s: String): String {
    val day = runCatching { SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).parse(s) }.getOrNull()
    if (day != null) return DateFormat.getDateInstance(DateFormat.LONG).format(day)
    val month = runCatching { SimpleDateFormat("yyyy-MM", Locale.ROOT).parse(s) }.getOrNull()
    if (month != null)
        return android.icu.text.DateFormat.getInstanceForSkeleton("yMMMM").format(month)
    return s
}

/** A radio button in ink, 16 dp across. */
@Composable
fun ChoiceRadio(on: Boolean) {
    val p = pk
    Box(
        Modifier.size(16.dp).border(1.5.dp, if (on) p.ink else p.inkMuted, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (on) Box(Modifier.size(8.dp).background(p.ink, CircleShape))
    }
}

/**
 * A choice of two, as Material's segmented button, the platform's control for it, in the app's
 * colours: the one on raised on the ground in ink, the other muted on the sunk track, as the
 * desktop's switch (app.css, .pk-switch). Setup's Recommended | All models and Transcribe again's
 * passage | whole recording both are one, so the app has one switch.
 *
 * Side by side where each half holds its longest word whole, else the halves stacked, the first
 * over the second, full width (out-of-space rule 5: two choices side by side stack, words whole):
 * at font scale 2.0 on a 360 dp phone "Recommended" broke as "Recommend/ed" in its half.
 */
@Composable
fun TwoWay(
    first: String,
    second: String,
    secondOn: Boolean,
    onPick: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    description: String? = null,
) {
    val p = pk
    val colors =
        SegmentedButtonDefaults.colors(
            activeContainerColor = p.ground,
            activeContentColor = p.ink,
            activeBorderColor = p.inkMuted,
            inactiveContainerColor = p.sunk,
            inactiveContentColor = p.inkMuted,
            inactiveBorderColor = p.inkMuted,
            disabledActiveContainerColor = p.ground,
            disabledActiveContentColor = p.ink,
            disabledActiveBorderColor = p.inkMuted,
            disabledInactiveContainerColor = p.sunk,
            disabledInactiveContentColor = p.inkMuted,
            disabledInactiveBorderColor = p.inkMuted,
        )
    val described =
        if (description == null) Modifier
        else Modifier.semantics { contentDescription = description }
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    // the least a half takes with its longest word whole: the word, Material's 12 of padding each
    // side, and the check (18) and its 8 that the chosen half shows
    val need =
        remember(first, second, density) {
            listOf(first, second)
                .flatMap { it.split(' ', '\u00A0') }
                .maxOf { measurer.measure(it, Type.ui, softWrap = false).size.width } +
                with(density) { (2 * 12 + 18 + 8 + 2).dp.roundToPx() }
        }
    // stacked by the width it is given, measured once laid out (Transcribe again sizes its
    // Verbatim | Clean to its words, IntrinsicSize.Max, which a BoxWithConstraints can't answer)
    var stacked by remember { mutableStateOf(false) }
    Layout(
        content = {
            if (!stacked)
                // its 48 to a finger 4 over and under the 40 it draws, outside it (bleed):
                // the bands over and under it to its edge (setup's 29 and 19.8 with them);
                // disabled, its colours dimmed as Transcribe again's language chip is
                // while it works (0.45)
                SingleChoiceSegmentedButtonRow(
                    Modifier.fillMaxWidth()
                        .bleed(vertical = 4.dp)
                        .alpha(if (enabled) 1f else 0.45f)
                        .then(described)
                ) {
                    for ((i, on) in listOf(false, true).withIndex()) SegmentedButton(
                        selected = secondOn == on,
                        onClick = { onPick(on) },
                        shape = SegmentedButtonDefaults.itemShape(i, 2),
                        enabled = enabled,
                        colors = colors,
                        label = { Text(if (on) second else first, style = Type.ui) },
                    )
                }
            else {
                // stacked, each half drawn as tall as the 48 a finger needs, so it keeps no room
                // outside what it draws and the two join on one border (the second's 1 over it)
                CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 0.dp) {
                    Column(
                        Modifier.fillMaxWidth()
                            .selectableGroup()
                            .alpha(if (enabled) 1f else 0.45f)
                            .then(described)
                    ) {
                        for (on in listOf(false, true)) SingleChoiceSegmentedButtonRow(
                            Modifier.fillMaxWidth()
                                .then(if (on) Modifier.bleed(top = 1.dp) else Modifier)
                        ) {
                            SegmentedButton(
                                selected = secondOn == on,
                                onClick = { onPick(on) },
                                shape =
                                    if (on)
                                        RoundedCornerShape(bottomStart = 24.dp, bottomEnd = 24.dp)
                                    else RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
                                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                                enabled = enabled,
                                colors = colors,
                                label = { Text(if (on) second else first, style = Type.ui) },
                            )
                        }
                    }
                }
            }
        },
        modifier.fillMaxWidth().onSizeChanged { stacked = it.width / 2 < need },
        remember(need) { WideEnough(2 * need) },
    )
}

/**
 * TwoWay's one child, laid out as given, which says it is at least least wide: Transcribe again
 * sizes its Verbatim | Clean to its words (IntrinsicSize.Max), and Material's answer, the check
 * beside the chosen half's words alone, left the other half too narrow for its own and the switch
 * stacked at the default text size.
 */
private class WideEnough(val least: Int) : MeasurePolicy {
    override fun MeasureScope.measure(
        measurables: List<Measurable>,
        constraints: Constraints,
    ): MeasureResult {
        val p = measurables.first().measure(constraints)
        return layout(p.width, p.height) { p.place(0, 0) }
    }

    override fun IntrinsicMeasureScope.maxIntrinsicWidth(
        measurables: List<IntrinsicMeasurable>,
        height: Int,
    ) = maxOf(least, measurables.first().maxIntrinsicWidth(height))
}

/**
 * The person's languages and Change, as setup, Add a model and Manage models begin: a part of the
 * screen of its own (design/README.md, Vertical rhythm), space-4 (24) to whatever follows it, ink
 * to ink. The band is drawn here, not by each screen, so that no screen's drifts from the others'
 * (setup and Add a model had 8 under it, Manage models 24, in rc.3).
 */
@Composable
fun LanguagesLine(text: String, onChange: () -> Unit) =
    LanguagesLine(text, chip = false) {
        LinkButton(stringResource(R.string.setup_change), onChange)
    }

/**
 * The languages line with a control of its own at its end: Transcribe again's language and its
 * menu, a chip taller than the words, whose edge is the line's ink (chip). The words' line keeps
 * its 2 over and under its letters outside the row (bleed), as GroupLabel's, and the 1 left under
 * their descenders comes off the 24: 23.6 to Add a model's first card, 24.0 to setup's switch, 25.5
 * to Manage models' group label, and from the chip 25.9 to Transcribe again's (rc4 shots, the Pixel
 * 9 emulator).
 */
@Composable
fun LanguagesLine(text: String, chip: Boolean, control: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .padding(bottom = if (chip) Space.space4 else Space.space4 - 1.dp)
            .then(if (chip) Modifier else Modifier.bleed(vertical = 2.dp)),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(text, style = Type.small, color = pk.inkMuted, modifier = Modifier.weight(1f))
        control()
    }
}

/** A group's label in a sheet or a page: 13/500, muted. */
@Composable
fun GroupLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        style = Type.ui.copy(fontSize = 13.sp),
        color = pk.inkMuted,
        // its line's 2 over and under its letters outside it: 9.5 from its
        // ink to its list's edge
        modifier = modifier.bleed(vertical = 2.dp).semantics { heading() },
    )
}

/**
 * A sheet's title as Material places one (the 1.0 review's sheet frames): start-aligned, 22/700,
 * under the drag handle. Closed by back, a swipe down or a tap outside; no close button.
 */
@Composable
fun SheetTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        style =
            TextStyle(
                fontFamily = Fonts.sans,
                fontWeight = FontWeight.W700,
                fontSize = 22.sp,
                lineHeight = 1.25.em,
                lineHeightStyle = CssLine,
                letterSpacing = (-0.01).em,
            ),
        color = pk.ink,
        modifier = modifier.widthIn(min = 0.dp).semantics { heading() },
    )
}
