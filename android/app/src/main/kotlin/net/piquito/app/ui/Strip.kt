package net.piquito.app.ui

import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt
import net.piquito.app.R

/**
 * The strip's text, all of it term-ink: which label leads is said by where it is (app.css,
 * .pk-tstamp).
 */
private val Tstamp = Type.stamp.copy(lineHeight = 1.em, fontFeatureSettings = "tnum")

/**
 * What the strip's speed and speaker say and do: playback's (Player's), kept between runs by the
 * screen.
 */
class Sound(
    val speed: Double,
    val speeds: List<Double>,
    val volume: Double,
    val muted: Boolean,
    val setSpeed: (Double) -> Unit,
    /** a level moved to, and whether it is let go there, to be kept */
    val setVolume: (Double, Boolean) -> Unit,
    val mute: () -> Unit,
)

/** A speed as the desktop writes it: 0.75×, 1×, 1.5× (app.js, speedMenu). */
fun rate(s: Double): String = (if (s == floor(s)) s.toInt().toString() else s.toString()) + "×"

/**
 * The speed d steps from now among speeds, held at the ends (app.js, stepSpeed): Slower, Faster, <
 * and >.
 */
fun stepped(speeds: List<Double>, now: Double, d: Int): Double =
    speeds[(speeds.indexOf(now) + d).coerceIn(0, speeds.size - 1)]

/** The speaker bar last shown, for it to fade out once it has gone (Strip). */
private class Held {
    var bar: (@Composable (Modifier) -> Unit)? = null
}

/**
 * The file's strip, on term in both themes (app.css, .pk-strip): play, the speed under it on the
 * times' line, or at work the progress in play's place and size, so that the waveform keeps its
 * width when the transcript finishes; the waveform the rest of the width; under its two ends, the
 * time, which chooses how times are written, and the length, and after the time the speaker and its
 * volume. At work the waveform fills to the playhead as the transcript does, and the time's place
 * says the step or the pace. A finished transcript whose recording does not play (why) has no play,
 * its waveform the whole width, and why in the times' place, with Locate… where the file can be
 * found again; a tap on the waveform still moves the playhead ("Just no play button").
 *
 * A finger's strip (byFinger: no keyboard, so no trackpad, as on a phone or a tablet) is a thumb's:
 * play 48 dp, Android's least target, to the desktop's 40; no speaker or slider, as the device's
 * volume keys set the level (Player.keysOnly); the ticks' lane 24 dp, 32 with ticks, where the
 * times' line had taken a thumb's taps under its 15 (the S25's mute, 2026-10-26); and a drag on the
 * waveform or the lane moves the playhead and the time with the thumb, seeking where it is let go.
 * 143 dp tall to the desktop's 134, each with the speaker bar's place (lead).
 */
@Composable
fun Strip(
    peaks: ByteArray?,
    review: Boolean,
    done: Double,
    playing: Boolean,
    playable: Boolean,
    position: Double,
    duration: Double,
    left: String,
    right: String,
    playLabel: String,
    onPlay: () -> Unit,
    onSeek: (Double) -> Unit,
    /** each place a thumb dragging the playhead has it, 0 to 1, until it lets go */
    onScrub: (Double) -> Unit = {},
    sound: Sound,
    base: Timebase,
    onBase: (Timebase) -> Unit,
    modifier: Modifier = Modifier,
    ticks: List<Double> = emptyList(),
    tickAt: Int = -1,
    onTick: (Int) -> Unit = {},
    why: String? = null,
    locate: (() -> Unit)? = null,
    /**
     * the speaker bar (SpeakerBar), where the speakers show: 10 dp over the waveform, 8 above it
     */
    bar: (@Composable (Modifier) -> Unit)? = null,
) {
    val p = pk
    val silent = review && why != null
    val finger = byFinger()
    val button = if (finger) 48.dp else 40.dp
    // while a search has ticks the waveform gives 8 dp to the gaps round them,
    // 7 a side for 3, as the desktop's does (app.css, #strip.has-ticks): at 3
    // the current tick, 3 dp longer each way than the others, met the bars
    // above and the times' line below, and the desktop's lane read as crowded.
    // The strip keeps its height, and play keeps to the
    // waveform's middle.
    val gap = if (ticks.isEmpty()) 3.dp else 7.dp
    // The strip is one height with the speaker bar or without (turning speakers on moved the switch
    // out from under the
    // pointer that had turned it on): the bar has the lane's top 18 dp, and
    // without it the waveform reaches up into them, 82 dp tall to the bar's
    // 64 (74 and 56 with ticks). Play and the ring keep to the waveform's
    // middle, so they move 9 dp with it, in the desktop's 0.15 s (app.css,
    // #strip.spk).
    val lead by animateDpAsState(if (bar != null) 18.dp else 0.dp, tween(150), label = "bar")
    val wave = (if (ticks.isEmpty()) 64.dp else 56.dp) + 18.dp - lead
    // the bar last shown, which fades out once it has gone
    val held = remember { Held() }
    if (bar != null) held.bar = bar
    val seen by animateFloatAsState(if (bar != null) 1f else 0f, tween(150), label = "bar seen")
    // where a thumb dragging on the waveform or the lane has the playhead, 0 to 1, until it lets go
    var scrub by remember { mutableStateOf<Double?>(null) }
    val seek by rememberUpdatedState(onSeek)
    val scrubbed by rememberUpdatedState(onScrub)
    LaunchedEffect(Unit) { snapshotFlow { scrub }.collect { s -> s?.let { scrubbed(it) } } }
    val dragged =
        if (!finger || !review) Modifier
        else
            Modifier.pointerInput(Unit) {
                fun at(x: Float) = (x / size.width).toDouble().coerceIn(0.0, 1.0)
                detectHorizontalDragGestures(
                    onDragStart = { scrub = at(it.x) },
                    onDragEnd = {
                        scrub?.let { seek(it) }
                        scrub = null
                    },
                    onDragCancel = { scrub = null },
                ) { c, _ ->
                    scrub = at(c.position.x)
                }
            }
    Row(
        modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .testTag("strip")
            .background(p.term, Corner)
            .padding(horizontal = GUTTER, vertical = 12.dp),
        // one gutter before play, between it and the waveform and after the
        // waveform, the desktop's (app.css, #strip; 16, 24
        // and 16 read as uneven): 20, where the speed under play, wider than
        // it from 1.25×, keeps about 9 px from the time's (at 14 it came
        // within 3)
        horizontalArrangement = Arrangement.spacedBy(GUTTER),
    ) {
        if (review && !silent)
            // play, and the speed at the foot, on the times' line (app.css, .pk-transport)
            Column(
                Modifier.fillMaxHeight().padding(top = lead + (wave - button) / 2),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.SpaceBetween,
            ) {
                Box(
                    Modifier.alpha(if (playable) 1f else 0.45f)
                        .control(
                            Corner,
                            p.termLine,
                            onTerm = true,
                            enabled = playable,
                            label = playLabel,
                            onClick = onPlay,
                        )
                        .size(button),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (playing) Icons.pause else Icons.play,
                        null,
                        tint = p.termInk,
                        modifier = Modifier.size(if (finger) 24.dp else 20.dp),
                    )
                }
                Speed(sound, playable)
            }
        else if (!review)
            Box(Modifier.padding(top = lead + (wave - button) / 2)) { Ring(done, button) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(gap)) {
            val at = scrub ?: if (review) (if (duration > 0) position / duration else 0.0) else done
            // the waveform under the bar's place, a tap on which moves the playhead as one on
            // the waveform does (app.css, #strip.spk .pk-wavebtn); the bar in its top 10 dp, 8
            // over the waveform, fading in and out as the waveform gives its place and takes it
            // back (app.css, .pk-spkbar)
            // to a screen reader the waveform is the playhead's slider, Playback position, which a
            // swipe moves 5 seconds (the desktop's arrows on it, app.js); drawn as it is. Its place
            // is said in words, and while the audio plays in steps of 10 seconds, so that one
            // resting on it is not read a new time each second.
            val heard = if (playing) floor(position / 10) * 10 else position
            val placeLabel = stringResource(R.string.wave_position)
            val placeSaid = stringResource(R.string.wave_at, spoken(heard), spoken(duration))
            val placed =
                if (!review || duration <= 0) Modifier
                else
                    Modifier.semantics {
                        contentDescription = placeLabel
                        stateDescription = placeSaid
                        progressBarRangeInfo =
                            ProgressBarRangeInfo(
                                heard.toFloat().coerceIn(0f, duration.toFloat()),
                                0f..duration.toFloat(),
                                // TalkBack's swipe moves a step, a range over steps + 1
                                (duration / 5).toInt().coerceAtLeast(1) - 1,
                            )
                        if (playable)
                            setProgress { v ->
                                seek((v / duration).coerceIn(0.0, 1.0))
                                true
                            }
                    }
            Box {
                Waveform(
                    peaks,
                    at,
                    duration,
                    Modifier.testTag("wave")
                        .then(placed)
                        .alpha(if (review && !playable && !silent) 0.45f else 1f)
                        .then(
                            if (review)
                                Modifier.pointerInput(Unit) {
                                    detectTapGestures { o ->
                                        seek((o.x / size.width).toDouble().coerceIn(0.0, 1.0))
                                    }
                                }
                            else Modifier
                        )
                        .then(dragged)
                        .padding(top = lead),
                    wave,
                )
                if (seen > 0f) held.bar?.invoke(Modifier.alpha(seen))
            }
            // the desktop's lane for a search's ticks, 9 dp, which keeps the strip its 134; a
            // finger's, 18
            Ticks(ticks, tickAt, onTick, finger, gap, if (finger && review) seek else null, dragged)
            if (silent) Why(why!!, locate)
            else
                TimesLine(
                    time = {
                        // a dragged playhead's time, where the thumb would let it go
                        if (review)
                            Time(
                                scrub?.let { base.at(it * duration) } ?: left,
                                base,
                                position,
                                onBase,
                            )
                        else Text(left, style = Tstamp, color = p.termInk, maxLines = 1)
                    },
                    speaker = { if (review && !finger) Speaker(sound, playable) },
                    slider = {
                        if (review && !finger)
                            Level(
                                if (sound.muted) 0.0 else sound.volume,
                                playable,
                                stringResource(R.string.volume_label),
                                sound.setVolume,
                                Modifier.bleed(vertical = 6.dp).alpha(if (playable) 1f else 0.45f),
                            )
                    },
                    length = { Text(right, style = Tstamp, color = p.termInk, maxLines = 1) },
                )
        }
    }
}

/**
 * A search's ticks in the lane under the waveform (app.css, .pk-ticks), each match at its word's
 * time, 2 dp of plume; the current one term-ink, 3 dp, and 3 dp longer each way, so that its shape
 * tells it too, 4 clear of the bars and of the times' line in gaps of 7 (Strip). Drawn and touched
 * across the gaps, 23 dp, 15 with none to draw, and a tap goes to the nearest tick within 16 dp of
 * it, the earlier where two are as near, as a click on the desktop's does (f441c18): a tick is 9
 * wide there, and a finger is wider. Over the times' line in touch: its controls reach 6 dp up into
 * the lane (bleed), and the line, after the lane, took the lower half of each tick there; a tick
 * tapped there muted the speaker (Peter's S25, 2026-10-26; on the emulator, y 545 px of the lane's
 * 516 to 558). A finger's lane is 18 dp, at work too, so that the strip keeps its height, and
 * touched across 32, 24 with no ticks; in review a tap there with no tick near seeks there (miss),
 * as one on the waveform does, where the desktop's does nothing, and a drag along it is the thumb's
 * along the waveform (dragged): after the lane's own modifiers, so that it has all of the lane's
 * height, the bled gaps too, which lint's rule for a Modifier parameter, named modifier and first
 * in the chain, would take from it.
 */
@Suppress("ModifierParameter")
@Composable
private fun Ticks(
    ticks: List<Double>,
    at: Int,
    onTick: (Int) -> Unit,
    finger: Boolean,
    gap: Dp,
    miss: ((Double) -> Unit)?,
    dragged: Modifier,
) {
    val p = pk
    val tick by rememberUpdatedState(onTick)
    val missed by rememberUpdatedState(miss)
    Canvas(
        Modifier.zIndex(1f)
            .fillMaxWidth()
            .testTag("lane")
            .bleed(vertical = gap)
            .height((if (finger) 18.dp else 9.dp) + gap * 2)
            .then(
                if (ticks.isEmpty() && miss == null) Modifier
                else
                    Modifier.pointerInput(ticks) {
                        detectTapGestures { o ->
                            val k = ticks.indices.minByOrNull { abs(ticks[it] * size.width - o.x) }
                            if (k != null && abs(ticks[k] * size.width - o.x) <= 16.dp.toPx())
                                tick(k)
                            else missed?.invoke((o.x / size.width).toDouble().coerceIn(0.0, 1.0))
                        }
                    }
            )
            .then(dragged)
    ) {
        val g = gap.toPx()
        for ((k, t) in ticks.withIndex()) if (k != at)
            drawLine(
                p.plume,
                Offset(t.toFloat() * size.width, g),
                Offset(t.toFloat() * size.width, size.height - g),
                2.dp.toPx(),
            )
        ticks.getOrNull(at)?.let { t ->
            val out = g - 3.dp.toPx()
            drawLine(
                p.termInk,
                Offset(t.toFloat() * size.width, out),
                Offset(t.toFloat() * size.width, size.height - out),
                3.dp.toPx(),
            )
        }
    }
}

/**
 * The speed, a button on the times' line, its box 6 dp round its words and the line kept its height
 * (app.css, .pk-speed): on term-line when it is not 1×, as play is. Its menu: the speeds as chips,
 * then Slower and Faster, with their keys where there are keys, a step of which keeps the menu open
 * for the next.
 */
@Composable
private fun Speed(sound: Sound, enabled: Boolean) {
    val p = pk
    var open by remember { mutableStateOf(false) }
    val speeds = sound.speeds
    val step = { d: Int -> sound.setSpeed(stepped(speeds, sound.speed, d)) }
    val keys = hasKeys()
    Box {
        Text(
            rate(sound.speed),
            style = Tstamp,
            color = p.termInk,
            maxLines = 1,
            modifier =
                Modifier.bleed(6.dp, 6.dp)
                    .alpha(if (enabled) 1f else 0.45f)
                    .control(
                        CornerSm,
                        if (sound.speed != 1.0) p.termLine else Color.Transparent,
                        onTerm = true,
                        enabled = enabled,
                        label = stringResource(R.string.speed_label, rate(sound.speed).dropLast(1)),
                        held = open,
                    ) {
                        open = true
                    }
                    .padding(6.dp),
        )
        // 6 dp under its box, which reaches 6 under the line (app.js, openMenu)
        Menu(open, { open = false }, gap = 12.dp) {
            Rates(
                speeds.map { rate(it) to it },
                { it == sound.speed },
                stringResource(R.string.speed_group),
                top = 8.dp,
            ) {
                sound.setSpeed(it)
                open = false
            }
            MenuLine()
            Item(
                stringResource(R.string.speed_slower),
                null,
                hint = if (keys) ({ KeyCap("<") }) else null,
            ) {
                step(-1)
            }
            Item(
                stringResource(R.string.speed_faster),
                null,
                hint = if (keys) ({ KeyCap(">") }) else null,
            ) {
                step(1)
            }
        }
    }
}

/**
 * The time, a button on the times' line as the speed is (app.css, .pk-timebtn), where the times'
 * format is chosen (app.js, timeMenu): seconds and hundredths, or frames, each with the time now in
 * it, and under Frames the rates, a video's own first. A rate picked is a rate to count in; picked
 * over a video's own, it is the rate for every video.
 */
@Composable
private fun Time(text: String, base: Timebase, now: Double, onBase: (Timebase) -> Unit) {
    val p = pk
    var open by remember { mutableStateOf(false) }
    val pick = { b: Timebase ->
        onBase(b)
        open = false
    }
    // Material's menu, where it fits neither from the time's start nor its end, lies flush with
    // the window's edge, its margin there 0 (DropdownMenuPositionProvider, material3 1.4): on a
    // 411 dp phone the 357 dp menu touched the left edge (the Android sweep, 2026-12-18). Where
    // the menu at its widest would pass the window's 16 dp edge from the time's start, it starts
    // that far further back, on the page's edge at the least
    var left by remember { mutableIntStateOf(0) }
    val d = LocalDensity.current
    val window = LocalConfiguration.current.screenWidthDp.dp
    val widest = minOf(480.dp, window - 32.dp)
    val start = with(d) { left.toDp() }
    val back = if (start + widest > window - 16.dp) window - 16.dp - widest - start else 0.dp
    Box(Modifier.onGloballyPositioned { left = it.boundsInWindow().left.roundToInt() }) {
        Text(
            text,
            style = Tstamp,
            color = p.termInk,
            // "Recognizing speakers…" in the time's place: wrapped at 2.0x text
            // and cut to its first line, it read "Recognizing" (the Android
            // sweep, 2026-12-07); on one line it ends in an ellipsis
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
            modifier =
                Modifier.bleed(6.dp, 6.dp)
                    .control(
                        CornerSm,
                        onTerm = true,
                        // its time in words, and what a tap does after it: its label was
                        // "Seconds or frames", and never the time (iOS's, which Apple's
                        // accessibility audit found its digits not human-readable as)
                        label = spoken(now),
                        action = stringResource(R.string.times_action),
                        held = open,
                    ) {
                        open = true
                    }
                    .padding(6.dp),
        )
        Menu(open, { open = false }, gap = 12.dp, wide = true, shift = back) {
            val check =
                @Composable {
                    Icon(Icons.check, null, tint = p.ink, modifier = Modifier.size(16.dp))
                }
            Item(
                stringResource(R.string.times_seconds),
                stamp(now, base.duration),
                hint = if (!base.frames) check else null,
                selected = !base.frames,
            ) {
                pick(base.copy(frames = false))
            }
            Item(
                stringResource(R.string.times_frames),
                stringResource(
                    if (base.own) R.string.times_frames_at_video else R.string.times_frames_at,
                    timecode(now, base.rate),
                    rateLabel(base.rate),
                ),
                hint = if (base.frames) check else null,
                selected = base.frames,
            ) {
                pick(base.copy(frames = true))
            }
            // the video's own rate, a null among the rates
            val chips: List<Pair<String, Double?>> =
                (if (base.video > 0)
                    listOf(stringResource(R.string.times_video_rate, rateLabel(base.video)) to null)
                else emptyList()) + RATES.map { rateLabel(it) to it }
            Rates(
                chips,
                { r -> if (r == null) base.own else !base.own && abs(r - base.rate) < 0.001 },
                stringResource(R.string.times_rates),
                top = 2.dp,
            ) { r ->
                pick(
                    if (r == null) base.copy(frames = true, videoRate = true)
                    else
                        base.copy(
                            frames = true,
                            fps = r,
                            videoRate = if (base.video > 0) false else base.videoRate,
                        )
                )
            }
        }
    }
}

/**
 * The times' line (app.css, .pk-times): the time, the speaker 20 dp after it and the slider 8 after
 * that, and the length at the end. It keeps what fits, the times first and 12 dp before the length:
 * the slider gives way first, as a phone's volume keys stand in for it, then the speaker. At 411 dp
 * a phone had 283 for 292 in frames, and 360 dp or a large font leaves less; the desktop's window
 * is never under 480. Where even the two times do not fit, the length goes under the time, at the
 * line's end: a phone's pace and length met at 1.5 times the text size and overlapped at 2.0.
 */
@Composable
private fun TimesLine(
    time: @Composable () -> Unit,
    speaker: @Composable () -> Unit,
    slider: @Composable () -> Unit,
    length: @Composable () -> Unit,
) {
    // a box each, so that one with nothing in it is there at no size
    Layout(
        {
            Box { time() }
            Box { speaker() }
            Box { slider() }
            Box { length() }
        },
        measurePolicy = TimesPolicy,
    )
}

private object TimesPolicy : MeasurePolicy {
    override fun MeasureScope.measure(
        measurables: List<Measurable>,
        constraints: Constraints,
    ): MeasureResult {
        val (t, s, v, l) = measurables.map { it.measure(constraints.copy(minWidth = 0)) }
        val fits = { w: Int -> w + 12.dp.roundToPx() <= constraints.maxWidth }
        val speakerAt = t.width + 20.dp.roundToPx()
        val sliderAt = speakerAt + s.width + 8.dp.roundToPx()
        val withSpeaker = s.width > 0 && fits(speakerAt + s.width + l.width)
        val withSlider = withSpeaker && v.width > 0 && fits(sliderAt + v.width + l.width)
        val under = !fits(t.width + l.width)
        val h = maxOf(t.height, s.height, v.height, if (under) 0 else l.height)
        return layout(constraints.maxWidth, if (under) h + l.height else h) {
            t.place(0, (h - t.height) / 2)
            if (withSpeaker) s.place(speakerAt, (h - s.height) / 2)
            if (withSlider) v.place(sliderAt, (h - v.height) / 2)
            l.place(constraints.maxWidth - l.width, if (under) h else (h - l.height) / 2)
        }
    }

    // the strip takes its height from its parts' before it lays them out
    // (IntrinsicSize.Min), where Compose's own answer for a Layout measured
    // each part the line's whole width: two times that never fit, a line
    // under them at every size, and the strip that much taller
    override fun IntrinsicMeasureScope.minIntrinsicHeight(
        measurables: List<IntrinsicMeasurable>,
        width: Int,
    ): Int {
        val (t, s, v, l) = measurables
        val under =
            t.maxIntrinsicWidth(Constraints.Infinity) +
                l.maxIntrinsicWidth(Constraints.Infinity) +
                12.dp.roundToPx() > width
        val h =
            maxOf(
                t.minIntrinsicHeight(width),
                s.minIntrinsicHeight(width),
                v.minIntrinsicHeight(width),
            )
        val lh = l.minIntrinsicHeight(width)
        return if (under) h + lh else maxOf(h, lh)
    }

    override fun IntrinsicMeasureScope.maxIntrinsicHeight(
        measurables: List<IntrinsicMeasurable>,
        width: Int,
    ) = minIntrinsicHeight(measurables, width)
}

/**
 * Why the recording does not play, in the times' place, whose time, speed and volume mean nothing
 * without it: one quiet line in the strip's ink, more where a phone is too narrow, and Locate…
 * after it, a control as the speaker is, where the file can be found again; under the words, at the
 * line's end, where they would keep too little beside it (Beside), the dot left at their end: at
 * 1.5 times the text size Original not found broke in two beside it on a phone.
 */
@Composable
private fun Why(why: String, locate: (() -> Unit)?) {
    val p = pk
    val words = Tstamp.copy(lineHeight = 1.3.em)
    if (locate == null) {
        Text(why, style = words, color = p.termInk)
        return
    }
    val label = stringResource(R.string.play_locate)
    Beside(
        Modifier.fillMaxWidth(),
        gap = 0.dp,
        follow = true,
        words = { Text("$why\u00A0·", style = words, color = p.termInk) },
    ) {
        Box(
            Modifier.bleed(vertical = 6.dp)
                .control(CornerSm, onTerm = true, label = label, onClick = locate)
                .padding(6.dp)
        ) {
            Text(label, style = Tstamp, color = p.termInk)
        }
    }
}

/**
 * The speaker, after the time (app.css, .pk-volbtn): it mutes, or muted or at none brings the sound
 * back. 25 dp tall in the times' 13, as the slider is, so that their line stays as tall as at work,
 * where they are hidden. Silent, muted or at none, it is lit, its × in the strip's ground on the
 * beak's orange: at 16 dp its three icons are too alike to tell silence by, and a mute that went
 * unseen kept the S25 silent. The orange on the strip, and the × on it, 4.02:1 in light and 7.59 in
 * dark, past the 3:1 a control's state needs. Filled, where the × alone in orange passed as well: a
 * mute that is on deserves it, the one area the beak fills (design/tokens.json).
 */
@Composable
private fun Speaker(sound: Sound, enabled: Boolean) {
    val p = pk
    val silent = sound.muted || sound.volume == 0.0
    val v = if (sound.muted) 0.0 else sound.volume
    Box(
        Modifier.bleed(vertical = 6.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .control(
                CornerSm,
                if (silent) p.beak else Color.Transparent,
                onTerm = true,
                enabled = enabled,
                label =
                    stringResource(if (silent) R.string.volume_unmute else R.string.volume_mute),
                onClick = sound.mute,
            )
            .padding(start = 6.dp, end = 6.dp, top = 4.dp, bottom = 5.dp)
    ) {
        Icon(
            when {
                silent -> Icons.volX
                v < 0.5 -> Icons.vol1
                else -> Icons.vol2
            },
            null,
            tint = if (silent) p.term else p.termInk,
            modifier = Modifier.size(16.dp),
        )
    }
}

/**
 * The volume's slider (app.css, .pk-vol-range): 64 by 25 dp, a 4 dp track in the strip's line,
 * filled to the level in the played waveform's colour, its knob 12 dp in term-ink; in steps of
 * 0.05, as the desktop's.
 */
@Composable
private fun Level(
    v: Double,
    enabled: Boolean,
    label: String,
    onChange: (Double, Boolean) -> Unit,
    modifier: Modifier,
) {
    val p = pk
    val change by rememberUpdatedState(onChange)
    val knob = with(LocalDensity.current) { 12.dp.toPx() }
    fun level(x: Float, width: Float) =
        (((x - knob / 2) / (width - knob)).coerceIn(0f, 1f) / 0.05f).roundToInt() * 0.05
    Canvas(
        modifier
            .size(64.dp, 25.dp)
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(v.toFloat(), 0f..1f, 19)
                if (enabled)
                    setProgress {
                        change(it.toDouble(), true)
                        true
                    }
            }
            .then(
                if (enabled)
                    Modifier.pointerInput(Unit) {
                            detectTapGestures { o ->
                                change(level(o.x, size.width.toFloat()), true)
                            }
                        }
                        .pointerInput(Unit) {
                            var last = 0.0
                            detectHorizontalDragGestures(onDragEnd = { change(last, true) }) { c, _
                                ->
                                last = level(c.position.x, size.width.toFloat())
                                change(last, false)
                            }
                        }
                else Modifier
            )
    ) {
        val track = 4.dp.toPx()
        val y = size.height / 2
        val x = knob / 2 + (size.width - knob) * v.toFloat()
        drawRoundRect(
            p.termLine,
            Offset(0f, y - track / 2),
            Size(size.width, track),
            CornerRadius(track / 2),
        )
        drawRoundRect(
            p.wavePlayed,
            Offset(0f, y - track / 2),
            Size(x, track),
            CornerRadius(track / 2),
        )
        drawCircle(p.termInk, knob / 2, Offset(x, y))
    }
}

/**
 * The progress, in play's place and size: a ring that fills with the waveform's played colour from
 * the top, and the percent inside it (app.css, .pk-prog). The percent grows with the text size as
 * far as 100% fits in the ring 3 dp clear of it, then stays there: at 2.0 a thumb's 48 dp ring
 * wrapped its 11 sp, 22 dp, onto a second line, out of the ring.
 */
@Composable
private fun Ring(done: Double, side: Dp) {
    val p = pk
    val d = done.toFloat().coerceIn(0f, 1f)
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val style =
        remember(side, measurer, density) {
            val s =
                TextStyle(
                    fontFamily = Fonts.sans,
                    fontWeight = FontWeight.W700,
                    fontSize = 11.sp,
                    lineHeight = 1.em,
                    lineHeightStyle = CssLine,
                    letterSpacing = (-0.02).em,
                    fontFeatureSettings = "tnum",
                )
            with(density) {
                val room = (side - 12.dp).toPx()
                val full = measurer.measure("100%", s, softWrap = false).size.width
                if (full <= room) s
                else s.copy(fontSize = (s.fontSize.toDp() * (room / full)).toSp())
            }
        }
    Box(
        Modifier.size(side).drawBehind {
            val r = Radius.radiusUi.toPx()
            val inset = 3.dp.toPx()
            val sweep =
                Brush.sweepGradient(
                    0f to p.wavePlayed,
                    d to p.wavePlayed,
                    d to p.termLine,
                    1f to p.termLine,
                    center = center,
                )
            // a sweep starts at three o'clock, CSS's conic at twelve
            rotate(-90f) { drawRoundRect(sweep, cornerRadius = CornerRadius(r)) }
            drawRoundRect(
                p.term,
                Offset(inset, inset),
                Size(size.width - 2 * inset, size.height - 2 * inset),
                CornerRadius(r - inset),
            )
        },
        contentAlignment = Alignment.Center,
    ) {
        Text("${(d * 100).toInt()}%", style = style, color = p.termInk, softWrap = false)
    }
}

/**
 * The range a waveform draws an outline in (ui/app.js, rangeOf), its slices 0 to 255 over the 48 dB
 * under the loudest (audio.rs): from the outline's own 10th percentile to its 99.5th, which even
 * narration leaves room between, and 16 (3 dB) at the least. A recording quieter for minutes at a
 * time put more than a tenth of it under that floor, where it drew as silence: AliceBench's 12
 * chapters as one file (2:58:51) have chapter 4, 11% of it, 13 dB under the rest. So the floor goes
 * 3 dB under the quietest stretch of the file where that is lower: each stretch a tenth of the file
 * or 5 minutes of a recording seconds long, whichever is longer, by its median, leaving out
 * stretches more than 36 dB under the top (64), which are silence and drew right. A file at one
 * level keeps its floor (chapter 1 alone, 10:40, as before). Of the part read so far, while a
 * recording is read: the outline up to its last slice over 0, the ones still to come being 0, which
 * held the floor at 0 and the bars near the top until nine tenths were read (Peter's iPhone,
 * 2026-12-05).
 */
internal fun rangeOf(all: ByteArray, seconds: Double): Pair<Double, Double> {
    val read = all.indexOfLast { it.toInt() != 0 } + 1
    if (read == 0) return 0.0 to 255.0
    val peaks = if (read < all.size) all.copyOf(read) else all
    val part = seconds * read / all.size
    val v = IntArray(peaks.size) { peaks[it].toInt() and 0xff }
    val s = v.sorted()
    var lo = s[(s.size * 0.1).toInt()].toDouble()
    val hi = s[minOf(s.size - 1, (s.size * 0.995).toInt())].toDouble()
    val n = v.size
    val half = maxOf(n / 20.0, if (part > 0) 150.0 * n / part else 0.0).toInt()
    var c = half
    while (half > 0 && 2 * half < n && c + half <= n) {
        val median = v.copyOfRange(c - half, c + half).apply { sort() }[half]
        if (median > 64) lo = minOf(lo, median - 16.0)
        c += maxOf(1, half / 5)
    }
    return lo to maxOf(hi, lo + 16)
}

/**
 * The waveform the strip's width (ui/app.js, drawWave): bars 2 dp wide a dp apart, each the mean of
 * the outline's slices under it, in its range for a recording seconds long (rangeOf), kept while
 * the outline is as the playhead moves; the bars before the playhead in the played colour, the
 * playhead the beak's, a dp wider each side and alone reaching the top. No outline yet: the empty
 * strip's bars, 3 dp each.
 */
@Composable
fun Waveform(
    peaks: ByteArray?,
    at: Double,
    seconds: Double,
    modifier: Modifier = Modifier,
    height: Dp = 64.dp,
) {
    val p = pk
    val range =
        remember(peaks, seconds) {
            if (peaks == null || peaks.isEmpty()) 0.0 to 255.0 else rangeOf(peaks, seconds)
        }
    Canvas(modifier.fillMaxWidth().height(height)) {
        val bar = 2.dp.toPx()
        val gap = 1.dp.toPx()
        val n = maxOf(1, floor((size.width + gap) / (bar + gap)).toInt())
        val top = size.height
        val k = (at * n).toInt().coerceIn(0, n - 1)
        val (lo, hi) = range
        for (i in 0 until n) {
            var v = 0.0
            if (peaks != null && peaks.isNotEmpty()) {
                val a = i * peaks.size / n
                val b = maxOf(a + 1, (i + 1) * peaks.size / n)
                var sum = 0.0
                for (j in a until b) sum += peaks[j].toInt() and 0xff
                v = ((sum / (b - a) - lo) / (hi - lo)).coerceIn(0.0, 1.0)
            }
            val x = i * (bar + gap)
            val h = 3.dp.toPx() + (v * (top - 7.dp.toPx())).roundToInt()
            val c =
                when {
                    peaks == null -> p.termLine
                    i < k -> p.wavePlayed
                    else -> p.wave
                }
            drawRect(c, Offset(x, (top - h) / 2), Size(bar, h))
        }
        // the playhead centred on its time, as a match's tick and a speaker's turn found are
        // (Ticks, SpeakerBar): on the bar it fell in, from that bar's edge, it stood up to 1.5 dp
        // off the tick of the same time (Peter, the S25, 2026-11-18)
        val w = bar + 2 * gap
        val x = (at * size.width).toFloat().coerceIn(w / 2, size.width - w / 2)
        drawRect(p.beak, Offset(x - w / 2, 0f), Size(w, top))
    }
}

/** The strip's one gutter: before play, between it and the waveform, after the waveform. */
private val GUTTER = 20.dp
