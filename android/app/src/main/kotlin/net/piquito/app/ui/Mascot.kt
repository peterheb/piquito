package net.piquito.app.ui

import android.animation.ValueAnimator
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.os.Build
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onVisibilityChanged
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.unit.Constraints
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.acos
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.random.Random
import net.piquito.app.Chirp
import net.piquito.app.R

/**
 * The scene on About: Piquito's budgie at its birdhouse in a hand-drawn garden, as the desktop
 * draws it (ui/mascot.js), with a tree, a daisy, a bug, the sun or the moon and stars, and clouds.
 * Garden follows mascot.js function by function, with its constants, its seeded random numbers and
 * its story's steps, so that a frame at the same seed, time and stage shape is the desktop's
 * (GardenTest draws such frames, and checks the story against mascot.js's).
 *
 * It draws only while About is up and on screen, no sheet over it, and the app in front: a frame at
 * each of the display's, its step from their clock as mascot.js's is from requestAnimationFrame's.
 * About is shown and hidden as the desktop's is: the first time in a run the bird flies home from
 * the meadow, and it is home again whenever About closes or a sheet opens over it, but not when
 * Android makes the screen again for a turn of the phone, as a resized window keeps the desktop's
 * where it is. Under Remove animations it holds mascot.js's frame for prefers-reduced-motion: the
 * bird home with its dashed trail and nothing moving. A tap is the desktop's click, and TalkBack's
 * double tap chirps, as Enter does there. Neither the desktop's glance at a pointer nor its keys: a
 * phone has neither, and a tablet's mouse is left out.
 *
 * The canvas is the stage's box and, past it, reach: where About puts the stage against the
 * window's edges, the bars and the camera's cutout there. The view is chosen for the stage's box
 * and the canvas only shows more of the world, as mascot.js draws a canvas larger than its stage:
 * the meadow, its hill and its grass run on under the bars, and the sky, the bug and the bird keep
 * to the stage.
 */
@Composable
fun Mascot(
    modifier: Modifier = Modifier,
    resting: Boolean = false,
    reach: WindowInsets = NoReach,
    onL: () -> Unit = {},
) {
    val p = pk
    val garden = Garden.here
    val label = stringResource(R.string.about_mascot)
    val activity = LocalActivity.current
    // Remove animations (an animator duration scale of 0), the desktop's
    // prefers-reduced-motion: read again when the app comes back, as the
    // setting is changed in Settings, and as it changes from Android 13,
    // which says when it does
    var calm by remember { mutableStateOf(!ValueAnimator.areAnimatorsEnabled()) }
    LifecycleResumeEffect(Unit) {
        calm = !ValueAnimator.areAnimatorsEnabled()
        onPauseOrDispose {}
    }
    if (Build.VERSION.SDK_INT >= 33)
        DisposableEffect(Unit) {
            val l = ValueAnimator.DurationScaleChangeListener { calm = it == 0f }
            ValueAnimator.registerDurationScaleChangeListener(l)
            onDispose { ValueAnimator.unregisterDurationScaleChangeListener(l) }
        }
    val drawn by rememberUpdatedState(onL)
    // on screen: a phone scrolls the stage away under the words
    var seen by remember { mutableStateOf(true) }
    // what the drawing reads, so that each step draws it again
    var frame by remember { mutableLongStateOf(0L) }
    DisposableEffect(Unit) {
        garden.onChirp = Chirp::sing
        onDispose {
            if (activity?.isChangingConfigurations != true) {
                garden.hide()
                Chirp.hush()
            }
        }
    }
    LaunchedEffect(calm, resting, seen) {
        garden.calm = calm
        if (resting) garden.hide() else garden.show()
        frame++
        if (calm || resting || !seen) return@LaunchedEffect
        // mascot.js's tick: each step at most 0.05 s, so a frame that comes
        // late (the app back in front) moves the story on by no more
        var last = withInfiniteAnimationFrameNanos { it }
        while (true) withInfiniteAnimationFrameNanos { now ->
            garden.update(min(0.05, max(0.001, (now - last) / 1e9)))
            last = now
            frame = now
        }
    }
    Spacer(
        modifier
            // the canvas, larger than the stage's box by reach, and placed
            // so that the stage's box stays where About lays it
            .layout { m, c ->
                val l = reach.getLeft(this, layoutDirection)
                val t = reach.getTop(this)
                val r = reach.getRight(this, layoutDirection)
                val b = reach.getBottom(this)
                if (l + t + r + b == 0 || !c.hasBoundedWidth || !c.hasBoundedHeight) {
                    val canvas = m.measure(c)
                    layout(canvas.width, canvas.height) { canvas.place(0, 0) }
                } else {
                    val canvas =
                        m.measure(Constraints.fixed(c.maxWidth + l + r, c.maxHeight + t + b))
                    layout(c.maxWidth, c.maxHeight) { canvas.place(-l, -t) }
                }
            }
            .onVisibilityChanged { seen = it }
            // an L drawn on the garden (Garden.drewL). Read before the
            // screen's scroll and the tap take a finger's moves, neither of
            // which it keeps them from, but for the lift that ends the L,
            // which is no tap
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(false, PointerEventPass.Initial)
                    val path = mutableListOf(down.position)
                    while (true) {
                        // two fingers draw nothing
                        val finger =
                            awaitPointerEvent(PointerEventPass.Initial).changes.singleOrNull {
                                it.id == down.id
                            } ?: break
                        path += finger.position
                        if (finger.pressed) continue
                        if (garden.drewL(path)) {
                            finger.consume()
                            drawn()
                        }
                        break
                    }
                }
            }
            .pointerInput(Unit) {
                detectTapGestures { garden.tap(it.x.toDouble(), it.y.toDouble()) }
            }
            .clearAndSetSemantics {
                contentDescription = label
                role = Role.Image
                if (!calm)
                    onClick {
                        garden.chirp()
                        true
                    }
            }
            // a canvas's edges: the scene draws past the canvas, its meadow 24
            // units beyond each edge and its clouds up to 84 (mascot.js,
            // drawMeadow and the clouds' wrap margin)
            .clipToBounds()
            .drawBehind {
                frame
                garden.palette(p)
                val l = reach.getLeft(this, layoutDirection).toDouble()
                val t = reach.getTop(this).toDouble()
                val w = size.width.toDouble()
                val h = size.height.toDouble()
                val stage =
                    Garden.Box(
                        l,
                        t,
                        w - l - reach.getRight(this, layoutDirection),
                        h - t - reach.getBottom(this),
                    )
                drawIntoCanvas { garden.draw(it.nativeCanvas, w, h, stage) }
            }
    )
}

/** no reach: the canvas is the stage's box */
private val NoReach = WindowInsets(0)

/* ------------------------------------------------------------------ helpers -- */

private fun clamp(v: Double, a: Double, b: Double) = min(b, max(a, v))

private fun lerp(a: Double, b: Double, t: Double) = a + (b - a) * t

private fun smoothstep(t: Double): Double {
    val c = clamp(t, 0.0, 1.0)
    return c * c * (3 - 2 * c)
}

private fun easeOutCubic(t: Double) = 1 - (1 - clamp(t, 0.0, 1.0)).pow(3)

private fun easeInOutCubic(t: Double): Double {
    val c = clamp(t, 0.0, 1.0)
    return if (c < 0.5) 4 * c * c * c else 1 - (-2 * c + 2).pow(3) / 2
}

private fun easeOutBack(t: Double): Double {
    val c = clamp(t, 0.0, 1.0)
    val c1 = 1.70158
    val c3 = c1 + 1
    return 1 + c3 * (c - 1).pow(3) + c1 * (c - 1).pow(2)
}

/* ----------------------------------------------------------- theme & colors -- */

/**
 * mixHex: p of a and the rest of b, each channel rounded as JavaScript's Math.round does, half up
 * (Kotlin's round() takes half to even, which would give other colours than the desktop's)
 */
private fun mixHex(a: Int, p: Double, b: Int): Int {
    fun ch(s: Int) = floor(((a shr s) and 255) * p + ((b shr s) and 255) * (1 - p) + 0.5).toInt()
    return (0xFF shl 24) or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
}

/** rgbaHex: the colour at alpha a, in the 8 bits a canvas keeps */
private fun rgba(c: Int, a: Double) = (floor(a * 255 + 0.5).toInt() shl 24) or (c and 0xFFFFFF)

/**
 * buildPalette: the app's tokens (Tokens.kt, design/tokens.json), which mascot.js copies as hex
 * (the same values, light and dark), and the scene's colours mixed from them as piquito.net mixes
 * its drawings' washes into the surface.
 */
private class Inks(val tokens: Palette) {
    val isDark = tokens === Dark
    val surface = tokens.surface.toArgb()
    val ground = tokens.ground.toArgb()
    private val inkToken = tokens.ink.toArgb()
    val inkMuted = tokens.inkMuted.toArgb()
    private val wave = tokens.wave.toArgb()
    val plume = tokens.plume.toArgb()
    val plumePress = tokens.plumePress.toArgb()
    val beak = tokens.beak.toArgb()
    // The birdhouse's hole: term in light. In dark, darker than term
    // (#141e33), which is lighter than the dark surface and would read as
    // a lid, not an opening.
    val hole = if (isDark) 0xFF080E1A.toInt() else tokens.term.toArgb()
    private val leaf = tokens.speaker7.toArgb()
    // the scene's own, for the sun, the moon and the stars
    private val gold = if (isDark) 0xFFF3D47C.toInt() else 0xFFE6B434.toInt()
    private val rose = tokens.speaker8.toArgb()

    // In dark mode, soften outlines from stark ink into a cool twilight
    // slate-blue mixed from ink-muted and wave (environment) and a brighter
    // moonlight tier from ink and plume for focal elements (bird, chirp
    // bubble, moon and stars). Light mode uses crisp ink throughout.
    val ink = if (isDark) mixHex(wave, 0.22, inkMuted) else inkToken
    val heroInk = if (isDark) mixHex(plume, 0.14, mixHex(inkToken, 0.62, inkMuted)) else inkToken

    val birdBody = mixHex(plume, 0.38, surface)
    val birdWing = mixHex(plume, 0.12, surface)
    val houseWall = mixHex(beak, 0.1, surface)
    val housePost = mixHex(beak, 0.14, surface)
    val treeCanopy = mixHex(leaf, if (isDark) 0.22 else 0.19, surface)
    val treeTrunk = mixHex(beak, if (isDark) 0.15 else 0.13, surface)
    val meadowWash = mixHex(leaf, 0.06, surface)
    val hillLine = rgba(inkMuted, if (isDark) 0.22 else 0.2)
    val cloudFill = if (isDark) mixHex(inkToken, 0.08, surface) else ground
    val cloudStroke = rgba(ink, if (isDark) 0.54 else 0.62)
    val cloudFine = rgba(ink, if (isDark) 0.28 else 0.32)
    val sunFill = mixHex(gold, if (isDark) 0.28 else 0.32, surface)
    val sunRay = if (isDark) rgba(heroInk, 0.55) else rgba(beak, 0.68)
    val petalMain = if (isDark) mixHex(inkToken, 0.18, surface) else ground
    val petalSmall = mixHex(rose, if (isDark) 0.28 else 0.22, surface)
    val flowerCenter = mixHex(beak, if (isDark) 0.78 else 0.72, gold)
    val leafFill = mixHex(leaf, if (isDark) 0.26 else 0.22, surface)
    val bugBody = if (isDark) mixHex(inkToken, 0.24, surface) else mixHex(gold, 0.62, surface)
    val bugWing = if (isDark) rgba(inkToken, 0.24) else rgba(ground, 0.88)
    val bubbleFill = if (isDark) mixHex(inkToken, 0.07, surface) else ground
    val inkFine = rgba(ink, 0.5)
    val heroInkFine = rgba(heroInk, 0.52)
    val inkWood = rgba(ink, 0.26)
    val trail = rgba(inkMuted, 0.58)
}

/**
 * mascot.js's drawMascot, its closure a class: the world's geometry, the scene's state and its
 * simulation (update), the camera for the stage's shape, the drawing and the taps. Coordinates are
 * the scene's, about 420 by 250 with the ground at 212, as mascot.js's; the camera fits them to the
 * stage's pixels, so a phone's density changes nothing but sharpness.
 */
internal class Garden(seed: Int = Random.nextInt()) {
    companion object {
        /** one per run, as the desktop keeps its drawMascot from the first time About opens */
        val here by lazy { Garden() }
    }

    /* ------------------------------------------------------------- scene's parts -- */

    private class Pt(var x: Double, var y: Double)

    private class Flower(
        val x: Double,
        val baseY: Double,
        val height: Double,
        val lean: Double,
        val petals: Int,
        val petalLen: Double,
        val petalW: Double,
        val centerR: Double,
        val main: Boolean,
        var angle: Double,
        var vel: Double,
        val phase: Double,
    )

    /** where the bird's feet stand, and the way it faces there */
    private class Perch(var x: Double, val y: Double, val facing: Double, val kind: String)

    private class Tuft(val x: Double, val scale: Double, val blades: Int, val phase: Double)

    private class Star(
        val x: Double,
        val y: Double,
        val r: Double,
        val phase: Double,
        val speed: Double,
        val sparkle: Boolean,
    )

    private class Cam {
        var scale = 1.0
        var ox = 0.0
        var oy = 0.0
        var visLeft = 0.0
        var visRight = 420.0
        var visTop = 0.0
        var visBottom = 250.0
        var actLeft = 0.0
        var actRight = 420.0
        var wide = false
        var skyLift = 0.0
    }

    /** a box in the canvas's pixels: the stage's, where the canvas is larger (Scene.frame) */
    class Box(val x: Double, val y: Double, val w: Double, val h: Double)

    private class Cloud(
        var x: Double,
        val y: Double,
        val scale: Double,
        val speed: Double,
        val variant: Int,
    )

    private class Leaf(
        var x: Double,
        var y: Double,
        var vx: Double,
        var vy: Double,
        var rot: Double,
        val swayPhase: Double,
        val swayAmp: Double,
        val size: Double,
        var age: Double,
        val dur: Double,
    )

    private class Pollen(
        var x: Double,
        var y: Double,
        val vx: Double,
        var vy: Double,
        val r: Double,
        var age: Double,
        val dur: Double,
    )

    private class Ripple(val x: Double, val y: Double, var age: Double, val dur: Double)

    private class Bubble(
        val x: Double,
        val y: Double,
        val dir: Double,
        var age: Double,
        val dur: Double,
        val seed: Double,
    )

    /** a point of a trail, a bug's or a flight's, and when it was left */
    private class Mark(val x: Double, val y: Double, val born: Double)

    private class Tick(val x: Double, val y: Double, var age: Double)

    private class Flight(
        val destKey: String,
        val dest: Perch,
        val p0: Pt,
        val p1: Pt,
        val p2: Pt,
        val p3: Pt,
        val dur: Double,
        val loop: Boolean,
        val loopStart: Double,
        val loopEnd: Double,
        val loopR: Double,
        val loopDir: Double,
        var prevX: Double,
        var prevY: Double,
        var trailReady: Boolean,
        val stroke: ArrayList<Mark>,
    )

    private class Hop(
        val sx: Double,
        val sy: Double,
        val ex: Double,
        val ey: Double,
        val height: Double,
        val facing: Double,
        val onDone: String?,
    )

    /** The bug: a bee in light, a firefly in dark. */
    private class Bug(var glowPhase: Double) {
        var x = 212.0
        var y = 156.0
        var vx = 14.0
        var vy = -6.0
        var targetX = 204.0
        var targetY = 164.0
        var holdTimer = 1.2
        var scaredTimer = 0.0
        var wingPhase = 0.0
        val history = ArrayList<Mark>()
    }

    /** Piquito, from the meadow beside the daisy, where it is first seen. */
    private class Bird(var x: Double, var y: Double, var blinkTimer: Double) {
        var perch = "ground"
        var facing = 1.0
        var pitch = 0.0
        var squashX = 1.0
        var squashY = 1.0
        var hopY = 0.0
        var wingFlap = 0.0
        var wingFlutter = 0.0
        var beakOpen = 0.0
        var headTilt = 0.0
        var targetHeadTilt = 0.0
        var gazeX = 0.0
        var gazeY = 0.0
        var tailWag = 0.0
        var blinkDur = 0.0
        var doubleBlink = false

        var state = "idle"
        var stateAge = 0.0
        var stateDur = 0.75
        var nextActionTimer = 0.75
        var actionsDone = 0
        var lastAction = ""
        var introDone = false
        var queuedAction: String? = null

        var flight: Flight? = null
        var hop: Hop? = null
        var peckCount = 0
        var peckTotal = 3
        var peckHitDone = false
        val peckTicks = ArrayList<Tick>()
        var peekLook = -1.0
        var peekTargetLook = -1.0
        var peekChirpDone = false
        var peekDepth = 0.0
    }

    // Deterministic PRNG (mulberry32), 32-bit as mascot.js's Math.imul and
    // >>> make it: the same seed gives the desktop's numbers
    private var rngState = seed

    private fun rand(): Double {
        rngState += 0x6d2b79f5
        var t = (rngState xor (rngState ushr 15)) * (1 or rngState)
        t = (t + (t xor (t ushr 7)) * (61 or t)) xor t
        return ((t xor (t ushr 14)).toLong() and 0xFFFFFFFFL) / 4294967296.0
    }

    private fun randRange(a: Double, b: Double) = a + (b - a) * rand()

    private fun <T> pick(arr: List<T>) = arr[floor(rand() * arr.size).toInt()]

    private var P = Inks(Light)

    /** under Remove animations: mascot.js's isCalmNow() */
    var calm = false

    /** the theme's palette, from the app's tokens */
    fun palette(tokens: Palette) {
        if (P.tokens !== tokens) P = Inks(tokens)
    }

    /* -------------------------------------------------------- world geometry -- */

    private fun groundY(x: Double): Double {
        val y = 212 + sin((x - 170) * 0.0085) * 3.0 + cos(x * 0.021) * 1.3
        // Past the garden's left (where nothing stands: the first tuft is at
        // x = -72, the tree at 80), a canvas larger than its stage rolls the
        // meadow in low swells; x is tested first, so the calls made before S
        // exists, all at x >= 64, never read it.
        return if (x < -40 && S.cam.wide) y - swell(x) else y
    }

    // 11 units high, about 600 apart, eased in over the 180 left of x = -40
    private fun swell(x: Double): Double {
        val t = clamp((-40 - x) / 180, 0.0, 1.0)
        return 11 * t * t * (3 - 2 * t) * (0.5 - 0.5 * cos((x + 40) * 0.0105))
    }

    private class Tree(var x: Double, var baseY: Double, val branchTip: Pt, val perch: Pt)

    // The tree is drawn about x = 80 (TREE_X0); TREE.x and the points below
    // are where it stands now, which placeTree() moves right in a narrow stage.
    private val TREE_X0 = 80.0
    private val TREE = Tree(TREE_X0, groundY(TREE_X0), Pt(133.0, 135.0), Pt(117.0, 138.0))

    // Roomier birdhouse matching piquito.net/privacy proportions, with clean
    // clearance between the dark round hole and the perch peg underneath
    private class House(val baseY: Double) {
        val x = 320.0
        val wallLeft = 285.0
        val wallRight = 355.0
        val wallTop = 100.0
        val wallBottom = 178.0
        val roofPeakY = 56.0
        val eaveLeft = 270.0
        val eaveRight = 370.0
        val eaveY = 105.0
        val holeX = 320.0
        val holeY = 123.0
        val holeR = 11.2
        val perchY = 162.0
        val perchLeft = 290.0
        val perchRight = 324.0
    }

    private val HOUSE = House(groundY(320.0))

    private val FLOWERS =
        listOf(
            // height 34 reaches Piquito's beak, for pecking
            Flower(196.0, groundY(196.0), 34.0, -4.0, 6, 7.4, 4.4, 4.1, true, 0.0, 0.0, 0.4),
            Flower(222.0, groundY(222.0), 22.0, 3.5, 5, 5.3, 3.3, 3.0, false, 0.0, 0.0, 1.9),
        )

    // Bird perch coordinates (feet contact point and natural facing
    // direction), in mascot.js's order, which availablePerches() keeps
    private val PERCHES =
        linkedMapOf(
            "perch" to Perch(303.0, HOUSE.perchY - 0.5, -1.0, "house"),
            "roof" to Perch(HOUSE.x, HOUSE.roofPeakY + 0.5, -1.0, "roof"),
            "branch" to Perch(TREE.perch.x, TREE.perch.y, 1.0, "tree"),
            "ground" to Perch(150.0, groundY(150.0), 1.0, "ground"),
        )

    // Close-up spot beside the main daisy reached by a single hop before pecking
    private val PECK_SPOT = Pt(172.0, groundY(172.0))

    private val GRASS_TUFTS =
        listOf(
            Tuft(64.0, 0.9, 3, 0.1),
            Tuft(96.0, 0.8, 2, 1.2),
            Tuft(130.0, 0.72, 2, 2.3),
            Tuft(185.0, 0.82, 3, 0.7),
            Tuft(236.0, 0.75, 2, 1.8),
            Tuft(303.0, 0.88, 3, 2.9),
            Tuft(337.0, 0.82, 2, 0.5),
            // the strip a wide stage adds
            Tuft(-72.0, 0.78, 2, 0.8),
            Tuft(-18.0, 0.85, 3, 1.4),
            Tuft(24.0, 0.7, 2, 2.6),
            Tuft(392.0, 0.85, 3, 0.9),
            Tuft(448.0, 0.75, 2, 2.0),
            Tuft(512.0, 0.8, 2, 1.1),
        )

    private val STARS =
        listOf(
            Star(148.0, 34.0, 4.0, 0.3, 1.2, true),
            Star(244.0, 27.0, 3.4, 1.8, 1.5, true),
            Star(268.0, 54.0, 1.4, 3.1, 1.1, false),
            Star(46.0, 36.0, 3.3, 4.5, 1.3, true),
            Star(386.0, 38.0, 3.1, 2.4, 1.2, true),
            Star(112.0, 21.0, 1.3, 5.2, 1.7, false),
            Star(-24.0, 42.0, 3.0, 1.1, 1.4, true),
            Star(-82.0, 28.0, 1.4, 3.8, 1.3, false),
            Star(454.0, 32.0, 3.2, 2.9, 1.5, true),
            Star(506.0, 52.0, 1.3, 0.9, 1.2, false),
        )

    /* ----------------------------------------------------------- scene state -- */

    private val BIRD_SCALE = 0.79

    // mascot.js's S, its fields in its order: the three drawn at random are
    // drawn in that order, breezeTimer, the bug's glowPhase, then the bird's
    // blinkTimer, as there
    private inner class Scene {
        var t = 0.0
        val cam = Cam()

        // The stage's box within the canvas, in the canvas's pixels, where
        // the canvas is larger (draw())
        var frame: Box? = null

        // Environment physics
        var breeze = 0.0
        var breezeTimer = randRange(11.0, 18.0)
        var breezeActive = 0.0
        var breezeDur = 2.6
        var treeSway = 0.0
        var treeVel = 0.0
        var houseWiggle = 0.0
        var houseVel = 0.0
        var sunPulse = 0.0

        // Drifting clouds (a third distant one for the widest stages)
        val clouds =
            listOf(
                Cloud(252.0, 49.0, 0.92, 4.2, 0),
                Cloud(48.0, 34.0, 0.7, 2.9, 1),
                Cloud(432.0, 42.0, 0.78, 3.4, 1),
            )

        // Particles & transient story marks
        val leaves = ArrayList<Leaf>()
        val pollen = ArrayList<Pollen>()
        val ripples = ArrayList<Ripple>()
        var chirpBubble: Bubble? = null

        // Live flight trails, a stroke each
        val trails = ArrayList<ArrayList<Mark>>()
        var staticTrail = true

        val bug = Bug(randRange(0.0, PI * 2))
        val bird =
            Bird(
                PERCHES.getValue("ground").x,
                PERCHES.getValue("ground").y,
                randRange(2.0, 4.2),
            )
    }

    private val S = Scene()

    /* ---------------------------------------------------- Bezier flight paths -- */

    private fun sampleFlightPath(f: Flight, u: Double): Pt {
        val t = clamp(u, 0.0, 1.0)
        val mt = 1 - t
        var x =
            mt * mt * mt * f.p0.x +
                3 * mt * mt * t * f.p1.x +
                3 * mt * t * t * f.p2.x +
                t * t * t * f.p3.x
        var y =
            mt * mt * mt * f.p0.y +
                3 * mt * mt * t * f.p1.y +
                3 * mt * t * t * f.p2.y +
                t * t * t * f.p3.y

        if (f.loop) {
            // piquito.net's loop-de-loop: +sin(theta) moves forward on entry
            // and exit and curls backward across the top, so the path
            // crosses itself
            val lu = (t - f.loopStart) / (f.loopEnd - f.loopStart)
            if (lu > 0 && lu < 1) {
                val env = sin(PI * lu)
                val theta = lu * PI * 2
                val r = f.loopR * env.pow(0.78)
                x += sin(theta) * r * f.loopDir * 1.15
                y += (cos(theta) - 1) * r * 0.96
            }
        }
        return Pt(x, y)
    }

    private fun startFlightTo(
        destKey: String,
        forceLoop: Boolean? = null,
        fromLeft: Boolean = false,
    ) {
        val b = S.bird
        val dest = PERCHES[destKey] ?: return

        val startX = if (fromLeft) max(S.cam.actLeft + 18, 22.0) else b.x
        val startY = if (fromLeft) 158.0 else b.y - 12
        val endX = dest.x
        val endY = dest.y - 11
        val dx = endX - startX
        val dist = hypot(dx, endY - startY)

        val doLoop = forceLoop ?: (dist > 95 && (fromLeft || rand() < 0.52))

        val midX = (startX + endX) * 0.5
        // Keep flight arc & loop cleanly below the sun (sun is at y ≈ 44)
        val sunClearY = 112 - S.cam.skyLift * 0.28
        val baseArcY =
            if (doLoop) clamp(min(startY, endY) - 6, sunClearY + 18, 156.0)
            else
                clamp(
                    min(startY, endY) - clamp(36 + dist * 0.14, 40.0, 72.0),
                    sunClearY - 10,
                    146.0,
                )

        val p0 = Pt(startX, startY)
        val p3 = Pt(endX, endY)
        val p1 = Pt(lerp(startX, midX, 0.7), baseArcY + (if (doLoop) 12 else 0))
        val p2 = Pt(lerp(midX, endX, 0.34), baseArcY - (if (doLoop) 2 else 6))

        val dur =
            clamp(dist / 122 + (if (doLoop) 0.72 else 0.25), if (fromLeft) 1.95 else 1.15, 2.45)

        // an independent trail stroke for this flight
        val stroke = ArrayList<Mark>()
        b.flight =
            Flight(
                destKey,
                dest,
                p0,
                p1,
                p2,
                p3,
                dur,
                loop = doLoop,
                loopStart = 0.2,
                loopEnd = 0.72,
                loopR = clamp(dist * 0.19, 25.0, 32.0),
                loopDir = if (dx >= 0) 1.0 else -1.0,
                prevX = startX,
                prevY = startY,
                trailReady = false,
                stroke = stroke,
            )

        S.staticTrail = false
        b.facing = if (dx >= 0) 1.0 else -1.0
        b.peekDepth = 0.0

        S.trails.add(stroke)
        if (S.trails.size > 3) S.trails.removeAt(0)

        if (fromLeft) {
            b.state = "fly"
            b.stateAge = 0.0
            b.x = startX
            b.y = startY
            stroke.add(Mark(startX - 18, startY + 8, S.t))
        } else {
            b.state = "crouch"
            b.stateAge = 0.0
            b.stateDur = 0.2
        }
    }

    /** true if it chirped: in the air, or on its way through the door, it can't */
    private fun triggerChirp(): Boolean {
        val b = S.bird
        if (b.state == "fly" || b.state == "peek_enter" || b.state == "peek_exit") return false
        if (b.state == "peek_in" || b.state == "peek_out") {
            S.chirpBubble = Bubble(HOUSE.holeX - 30, HOUSE.holeY - 16, -1.0, 0.0, 1.55, rand() * 10)
            b.beakOpen = 1.0
            S.houseVel += 2.2
            return true
        }
        b.state = "chirp"
        b.stateAge = 0.0
        b.stateDur = 1.45
        b.lastAction = "chirp"
        S.chirpBubble = Bubble(b.x + b.facing * 31, b.y - 38, b.facing, 0.0, 1.55, rand() * 10)
        return true
    }

    /** What gives a chirp someone asked for a voice; the bird's own chirps are silent. */
    var onChirp: () -> Unit = {}

    private fun chirpAsked() {
        if (triggerChirp()) onChirp()
    }

    private fun triggerHop(
        targetX: Double,
        targetY: Double,
        newFacing: Double?,
        height: Double = 14.0,
        dur: Double = 0.36,
        onDone: String? = null,
    ) {
        val b = S.bird
        b.state = "hop"
        b.stateAge = 0.0
        b.stateDur = dur
        b.hop = Hop(b.x, b.y, targetX, targetY, height, newFacing ?: b.facing, onDone)
        b.facing = newFacing ?: b.facing
    }

    private fun beginPeckStrokes() {
        val b = S.bird
        b.facing = 1.0
        b.x = PECK_SPOT.x
        b.y = PECK_SPOT.y
        b.state = "peck"
        b.stateAge = 0.0
        b.peckCount = 0
        b.peckTotal = 2 + floor(rand() * 2).toInt()
        b.peckHitDone = false
        b.lastAction = "peck"
    }

    private fun startPeckFlower() {
        val b = S.bird
        if (b.perch != "ground") {
            startFlightTo("ground", forceLoop = rand() < 0.4)
            b.queuedAction = "peck"
            return
        }
        b.lastAction = "peck"
        if (abs(b.x - PECK_SPOT.x) > 4) {
            // Hop forward from the meadow resting spot up to the daisy
            triggerHop(PECK_SPOT.x, PECK_SPOT.y, 1.0, height = 11.0, dur = 0.3, onDone = "peck")
        } else {
            beginPeckStrokes()
        }
    }

    private fun startPeekHouse() {
        val b = S.bird
        if (b.perch != "perch") {
            startFlightTo("perch", forceLoop = rand() < 0.45)
            b.queuedAction = "peek"
            return
        }
        b.facing = 1.0
        b.state = "peek_enter"
        b.stateAge = 0.0
        b.stateDur = 0.4
        b.peekDepth = 0.0
        b.peekChirpDone = false
        b.lastAction = "peek"
    }

    private fun spawnLeaves(count: Int, originX: Double, originY: Double) {
        repeat(count) {
            S.leaves.add(
                Leaf(
                    x = originX + randRange(-24.0, 20.0),
                    y = originY + randRange(-14.0, 10.0),
                    vx = randRange(-6.0, 12.0),
                    vy = randRange(12.0, 20.0),
                    rot = randRange(-0.8, 0.8),
                    swayPhase = randRange(0.0, PI * 2),
                    swayAmp = randRange(12.0, 22.0),
                    size = randRange(4.4, 6.2),
                    age = 0.0,
                    dur = randRange(2.8, 4.4),
                )
            )
        }
    }

    private fun spawnPollen(x: Double, y: Double, count: Int) {
        repeat(count) {
            val a = randRange(-PI * 0.9, -PI * 0.1)
            val sp = randRange(11.0, 26.0)
            S.pollen.add(
                Pollen(
                    x = x + randRange(-3.0, 3.0),
                    y = y + randRange(-3.0, 3.0),
                    vx = cos(a) * sp,
                    vy = sin(a) * sp - 4,
                    r = randRange(1.2, 1.9),
                    age = 0.0,
                    dur = randRange(0.9, 1.5),
                )
            )
        }
    }

    private fun spawnRipple(x: Double, y: Double) {
        S.ripples.add(Ripple(x, y, 0.0, 0.65))
    }

    private fun triggerBreeze() {
        S.breezeActive = 0.001
        S.breezeDur = randRange(2.2, 3.2)
        S.treeVel += 0.36
        for (fl in FLOWERS) fl.vel += randRange(0.7, 1.15)
        if (rand() < 0.7) spawnLeaves(1 + floor(rand() * 2).toInt(), TREE.x + 12, 92.0)
    }

    private fun spookBug(fromX: Double, fromY: Double) {
        val bug = S.bug
        val ang = atan2(bug.y - fromY, bug.x - fromX) + randRange(-0.6, 0.6)
        bug.vx = cos(ang) * 95
        bug.vy = sin(ang) * 75 - 25
        bug.scaredTimer = 1.4
        bug.holdTimer = 0.0
        bug.targetX = clamp(bug.x + cos(ang) * 110, S.cam.actLeft + 44, S.cam.actRight - 44)
        bug.targetY = clamp(bug.y + sin(ang) * 65 - 20, S.cam.visTop + 34, 162.0)
    }

    /* --------------------------------------------------- autonomous director -- */

    // Lively for the first 2-3 moments after opening About, then a calm,
    // unhurried cadence while it stays open.
    private fun nextIdleDelay(): Double {
        val n = S.bird.actionsDone
        if (n <= 2) return randRange(3.8, 5.6)
        if (n == 3) return randRange(6.5, 9.5)
        return randRange(9.5, 16.5)
    }

    private fun availablePerches(): List<String> {
        val keys = ArrayList<String>()
        for ((k, p) in PERCHES) {
            if (p.x >= S.cam.actLeft + 26 && p.x <= S.cam.actRight - 26) keys.add(k)
        }
        return if (keys.isNotEmpty()) keys else listOf("perch", "ground")
    }

    private fun chooseNextAction() {
        val b = S.bird
        b.actionsDone += 1

        // Opening story: right after About opens, Piquito takes off from the
        // meadow and flies piquito.net's loop-de-loop home to the birdhouse
        if (!b.introDone) {
            b.introDone = true
            b.lastAction = "fly"
            startFlightTo("perch", forceLoop = true)
            return
        }

        val perches = availablePerches()
        val otherPerches = perches.filter { it != b.perch }
        val bugDist = hypot(S.bug.x - b.x, S.bug.y - (b.y - 16))

        // A playful reaction whenever the bug buzzes right up to Piquito
        if (bugDist < 58 && b.lastAction != "bug") {
            b.lastAction = "bug"
            b.facing = if (S.bug.x >= b.x) 1.0 else -1.0
            triggerHop(b.x, b.y, b.facing)
            spookBug(b.x, b.y - 18)
            return
        }

        val actions = ArrayList<String>()
        if (otherPerches.isNotEmpty()) actions.addAll(listOf("fly", "fly", "fly"))
        actions.addAll(listOf("chirp", "hop"))
        if (b.perch == "perch") {
            actions.addAll(listOf("peek", "peek"))
        } else if (rand() < 0.35) {
            actions.add("peek")
        }
        if (b.perch == "ground") {
            actions.addAll(listOf("peck", "peck", "peck"))
        } else if (perches.contains("ground") && rand() < 0.45) {
            actions.add("peck")
        }

        val filtered = actions.filter { it != b.lastAction || it == "fly" }
        val chosen = pick(if (filtered.isNotEmpty()) filtered else actions)

        when (chosen) {
            "fly" -> {
                b.lastAction = "fly"
                startFlightTo(pick(otherPerches))
            }
            "peek" -> startPeekHouse()
            "peck" -> startPeckFlower()
            "chirp" -> triggerChirp()
            "hop" -> {
                b.lastAction = "hop"
                val base = PERCHES.getValue(b.perch)
                val flip = if (rand() < 0.6) -b.facing else b.facing
                var tx = b.x
                var ty = b.y
                if (b.perch == "ground") {
                    // Stay parked back from the daisy while idling on the meadow
                    tx = clamp(base.x + randRange(-12.0, 6.0), 136.0, 156.0)
                    ty = groundY(tx)
                } else if (b.perch == "branch") {
                    tx = clamp(base.x + randRange(-6.0, 7.0), base.x - 9, base.x + 9)
                    ty = base.y + (tx - base.x) * -0.1
                } else if (b.perch == "perch") {
                    tx =
                        clamp(
                            base.x + randRange(-5.0, 9.0),
                            HOUSE.perchLeft + 6,
                            HOUSE.perchRight - 6,
                        )
                    ty = HOUSE.perchY - 0.5
                }
                triggerHop(tx, ty, flip)
            }
        }
    }

    /* ------------------------------------------------------------ simulation -- */

    fun update(dt: Double) {
        S.t += dt
        val b = S.bird

        // 1. Breeze & plant spring physics
        S.breezeTimer -= dt
        if (S.breezeTimer <= 0) {
            triggerBreeze()
            S.breezeTimer = randRange(12.0, 20.0)
        }
        if (S.breezeActive > 0) {
            S.breezeActive += dt
            if (S.breezeActive >= S.breezeDur) {
                S.breezeActive = 0.0
                S.breeze = 0.0
            } else {
                S.breeze = sin(PI * (S.breezeActive / S.breezeDur))
            }
        }

        val treeTarget = S.breeze * 0.045 + sin(S.t * 0.75) * 0.006
        S.treeVel += ((treeTarget - S.treeSway) * 28 - S.treeVel * 4.5) * dt
        S.treeSway += S.treeVel * dt

        S.houseVel += ((0 - S.houseWiggle) * 75 - S.houseVel * 7.5) * dt
        S.houseWiggle += S.houseVel * dt

        for (fl in FLOWERS) {
            val target = S.breeze * 0.13 + sin(S.t * 1.15 + fl.phase) * 0.025
            fl.vel += ((target - fl.angle) * 34 - fl.vel * 4.2) * dt
            fl.angle += fl.vel * dt
        }

        if (S.sunPulse > 0) S.sunPulse = max(0.0, S.sunPulse - dt * 1.4)

        // 2. Drifting clouds
        val wrapMargin = 84
        val spanLeft = S.cam.actLeft - wrapMargin
        val spanRight = S.cam.actRight + wrapMargin
        for (c in S.clouds) {
            c.x += (c.speed + S.breeze * 7) * dt
            if (c.x > spanRight) c.x = spanLeft
        }

        // 3. The bug (organic buzzing steering)
        val bug = S.bug
        bug.wingPhase += dt * (if (bug.scaredTimer > 0) 78 else 48)
        bug.glowPhase += dt * 2.4
        if (bug.scaredTimer > 0) bug.scaredTimer = max(0.0, bug.scaredTimer - dt)

        val dxBug = bug.targetX - bug.x
        val dyBug = bug.targetY - bug.y
        val dBug = hypot(dxBug, dyBug)

        if (dBug < 10) {
            bug.holdTimer -= dt
            if (bug.holdTimer <= 0) {
                val r = rand()
                val left = S.cam.actLeft + 36
                val right = S.cam.actRight - 36
                val top = S.cam.visTop + 34
                if (r < 0.36) {
                    val fl = FLOWERS[if (rand() < 0.7) 0 else 1]
                    bug.targetX = fl.x + fl.lean + randRange(-8.0, 8.0)
                    bug.targetY = fl.baseY - fl.height - randRange(9.0, 18.0)
                    bug.holdTimer = randRange(2.2, 4.6)
                } else if (r < 0.58 && b.state == "idle") {
                    bug.targetX = clamp(b.x + b.facing * randRange(24.0, 46.0), left, right)
                    bug.targetY = clamp(b.y - randRange(14.0, 32.0), top, 182.0)
                    bug.holdTimer = randRange(1.6, 3.0)
                } else if (r < 0.78 && TREE.branchTip.x > left) {
                    bug.targetX = TREE.branchTip.x + randRange(-14.0, 18.0)
                    bug.targetY = TREE.branchTip.y + randRange(-26.0, 12.0)
                    bug.holdTimer = randRange(1.8, 3.4)
                } else {
                    bug.targetX = randRange(max(left, 110.0), min(right, 340.0))
                    bug.targetY = randRange(max(top, 58.0), 165.0)
                    bug.holdTimer = randRange(0.9, 1.9)
                }
            }
        }

        val steer = if (bug.scaredTimer > 0) 5.2 else 2.1
        val wobbleX = sin(S.t * 3.8) * 12 + cos(S.t * 1.9) * 8
        val wobbleY = cos(S.t * 4.6) * 10 + sin(S.t * 2.5) * 6
        bug.vx += (dxBug * steer + wobbleX - bug.vx) * min(1.0, dt * 3.2)
        bug.vy += (dyBug * steer + wobbleY - bug.vy) * min(1.0, dt * 3.2)
        val maxSp = if (bug.scaredTimer > 0) 115.0 else 34.0
        val sp = hypot(bug.vx, bug.vy)
        if (sp > maxSp) {
            bug.vx = (bug.vx / sp) * maxSp
            bug.vy = (bug.vy / sp) * maxSp
        }
        bug.x += bug.vx * dt
        bug.y += bug.vy * dt

        for (fl in FLOWERS) {
            val fx = fl.x + fl.lean
            val fy = fl.baseY - fl.height
            if (hypot(bug.x - fx, bug.y - fy) < 15) fl.vel += sin(S.t * 9) * 0.4 * dt
        }

        val lastBh = bug.history.lastOrNull()
        if (lastBh == null || hypot(bug.x - lastBh.x, bug.y - lastBh.y) > 7.5) {
            bug.history.add(Mark(bug.x, bug.y, S.t))
            if (bug.history.size > 9) bug.history.removeAt(0)
        }
        bug.history.removeAll { S.t - it.born >= 0.85 }

        // 4. Bird blinks, squash/stretch & gaze
        b.blinkTimer -= dt
        if (b.blinkDur > 0) {
            b.blinkDur = max(0.0, b.blinkDur - dt)
        } else if (b.blinkTimer <= 0) {
            b.blinkDur = 0.115
            if (b.doubleBlink) {
                b.doubleBlink = false
                b.blinkTimer = randRange(2.8, 5.6)
            } else if (rand() < 0.22) {
                b.doubleBlink = true
                b.blinkTimer = 0.23
            } else {
                b.blinkTimer = randRange(2.6, 5.4)
            }
        }

        val sqK = 1 - exp(-dt * 14)
        b.squashX += (1 - b.squashX) * sqK
        b.squashY += (1 - b.squashY) * sqK
        b.wingFlutter = max(0.0, b.wingFlutter - dt * 3.5)
        b.beakOpen = max(0.0, b.beakOpen - dt * 5.2)

        // what it looks at: the bug, near enough (the desktop looks at a
        // mouse's pointer first, which a phone has not)
        var lookTarget: Pt? = null
        if (b.state == "idle") {
            val bd = hypot(bug.x - b.x, bug.y - (b.y - 16))
            if (bd < 115) lookTarget = Pt(bug.x, bug.y)
        }
        if (lookTarget != null) {
            val lx = (lookTarget.x - b.x) * b.facing
            val ly = lookTarget.y - (b.y - 18)
            val ang = clamp(atan2(ly, max(18.0, abs(lx))), -0.42, 0.32)
            b.targetHeadTilt = ang * 0.38
            b.gazeX +=
                (clamp((lookTarget.x - b.x) / 90, -1.0, 1.0) * b.facing - b.gazeX) *
                    min(1.0, dt * 8)
            b.gazeY += (clamp(ly / 90, -1.0, 1.0) - b.gazeY) * min(1.0, dt * 8)
        } else {
            b.targetHeadTilt = sin(S.t * 0.6) * 0.04
            b.gazeX *= exp(-dt * 6)
            b.gazeY *= exp(-dt * 6)
        }
        b.headTilt += (b.targetHeadTilt - b.headTilt) * min(1.0, dt * 9)

        // 5. Bird behavior state machine
        b.stateAge += dt

        when (b.state) {
            "idle" -> {
                b.hopY = 0.0
                b.pitch += (0 - b.pitch) * min(1.0, dt * 10)
                b.tailWag = sin(S.t * 1.6) * 0.04
                b.nextActionTimer -= dt
                if (b.nextActionTimer <= 0) {
                    chooseNextAction()
                    b.nextActionTimer = nextIdleDelay()
                }
            }
            "crouch" -> {
                val u = clamp(b.stateAge / b.stateDur, 0.0, 1.0)
                b.squashX = lerp(1.0, 1.13, u)
                b.squashY = lerp(1.0, 0.85, u)
                b.pitch = lerp(0.0, 0.14, u)
                if (b.stateAge >= b.stateDur) {
                    b.state = "fly"
                    b.stateAge = 0.0
                    b.squashX = 0.92
                    b.squashY = 1.1
                    if (b.perch == "branch") S.treeVel -= 0.42
                    if (b.perch == "perch" || b.perch == "roof") S.houseVel += b.facing * 1.4
                }
            }
            "fly" -> {
                val f = b.flight!!
                val u = clamp(b.stateAge / f.dur, 0.0, 1.0)
                val e =
                    if (u < 0.82) (u / 0.82) * 0.86
                    else 0.86 + easeOutCubic((u - 0.82) / 0.18) * 0.14
                val pos = sampleFlightPath(f, e)
                val ahead = sampleFlightPath(f, min(1.0, e + 0.01))
                val vx = ahead.x - pos.x
                val vy = ahead.y - pos.y

                b.x = pos.x
                b.y = pos.y

                // facing the flight's overall direction, so it never snaps mid-loop
                b.facing = f.loopDir
                val rawAng = atan2(vy, max(0.25, vx * f.loopDir))
                val targetPitch = clamp(rawAng, -0.68, 0.62)
                b.pitch += (targetPitch - b.pitch) * min(1.0, dt * 14)

                val flapFreq = if (u > 0.84) 19.0 else 13.5
                b.wingFlap = sin(b.stateAge * flapFreq * PI * 2 * 0.28 + 0.6)

                // the trail, smooth, directly behind the bird along the path
                val trailPos = sampleFlightPath(f, max(0.0, e - 0.045))
                val tx = trailPos.x
                val ty = trailPos.y + 4
                val moved = hypot(tx - f.prevX, ty - f.prevY)
                if (!f.trailReady) {
                    if (e > 0.045) {
                        f.prevX = tx
                        f.prevY = ty
                        f.trailReady = true
                        f.stroke.add(Mark(tx, ty, S.t))
                    }
                } else if (moved > 3.0) {
                    f.stroke.add(Mark(tx, ty, S.t))
                    f.prevX = tx
                    f.prevY = ty
                }

                if (u >= 1) {
                    b.perch = f.destKey
                    b.x = f.dest.x
                    b.y = f.dest.y
                    b.facing = f.dest.facing
                    b.pitch = 0.0
                    b.squashX = 1.14
                    b.squashY = 0.86
                    b.wingFlutter = 0.5
                    b.flight = null

                    when (f.dest.kind) {
                        "tree" -> {
                            S.treeVel += 0.62
                            spawnLeaves(2, TREE.x + 18, 98.0)
                        }
                        "house",
                        "roof" -> S.houseVel += 2.6
                        "ground" -> FLOWERS[0].vel += 0.32
                    }

                    val q = b.queuedAction
                    b.queuedAction = null
                    if (q == "peck") {
                        startPeckFlower()
                    } else if (q == "peek") {
                        startPeekHouse()
                    } else {
                        b.state = "idle"
                        b.stateAge = 0.0
                        b.nextActionTimer = nextIdleDelay()
                    }
                }
            }
            "hop" -> {
                val h = b.hop!!
                val u = clamp(b.stateAge / b.stateDur, 0.0, 1.0)
                b.x = lerp(h.sx, h.ex, u)
                b.y = lerp(h.sy, h.ey, u)
                b.hopY = -sin(PI * u) * h.height
                b.pitch = sin(PI * u * 2) * -0.08
                b.wingFlutter = sin(PI * u) * 0.45
                if (u >= 1) {
                    b.x = h.ex
                    b.y = h.ey
                    b.hopY = 0.0
                    b.pitch = 0.0
                    b.squashX = 1.12
                    b.squashY = 0.88
                    val done = h.onDone
                    b.hop = null
                    if (done == "peck") {
                        beginPeckStrokes()
                    } else {
                        b.state = "idle"
                        b.stateAge = 0.0
                        b.nextActionTimer = nextIdleDelay()
                    }
                }
            }
            "chirp" -> {
                val u = clamp(b.stateAge / b.stateDur, 0.0, 1.0)
                val c1 = if (u < 0.34) sin((u / 0.34) * PI) else 0.0
                val c2 = if (u > 0.42 && u < 0.78) sin(((u - 0.42) / 0.36) * PI) else 0.0
                val pulse = max(c1, c2)
                b.beakOpen = pulse
                b.hopY = -c1 * 7.5 - c2 * 4.5
                b.pitch = -pulse * 0.13
                b.headTilt = -pulse * 0.15
                b.wingFlutter = pulse * 0.4
                b.tailWag = sin(b.stateAge * 18) * 0.12 * pulse
                if (u >= 1) {
                    b.hopY = 0.0
                    b.pitch = 0.0
                    b.state = "idle"
                    b.stateAge = 0.0
                    b.nextActionTimer = nextIdleDelay()
                }
            }
            "peck" -> {
                val peckCycle = 0.44
                val u = (b.stateAge % peckCycle) / peckCycle
                val count = floor(b.stateAge / peckCycle).toInt()
                if (count >= b.peckTotal) {
                    b.pitch = 0.0
                    b.hopY = 0.0
                    // One springy hop back to the resting spot away from the daisy
                    val g = PERCHES.getValue("ground")
                    triggerHop(g.x, g.y, 1.0, height = 11.0, dur = 0.32)
                } else {
                    if (count != b.peckCount) {
                        b.peckCount = count
                        b.peckHitDone = false
                    }
                    val strike =
                        if (u < 0.38) easeInOutCubic(u / 0.38)
                        else 1 - easeOutCubic((u - 0.38) / 0.62)
                    b.pitch = strike * 0.44
                    b.beakOpen = if (u > 0.24 && u < 0.46) 0.55 else 0.0
                    b.hopY = -sin(PI * strike) * 2.5
                    if (u >= 0.36 && !b.peckHitDone) {
                        b.peckHitDone = true
                        val fl = FLOWERS[0]
                        fl.vel += 2.4
                        val hitX = fl.x + fl.lean - 4
                        val hitY = fl.baseY - fl.height
                        spawnPollen(hitX, hitY - 2, 3)
                        b.peckTicks.add(Tick(hitX - 4, hitY - 1, 0.0))
                    }
                }
            }
            "peek_enter" -> {
                val u = clamp(b.stateAge / b.stateDur, 0.0, 1.0)
                val perch = PERCHES.getValue("perch")
                b.x = lerp(perch.x, HOUSE.holeX, easeInOutCubic(u))
                b.y = lerp(perch.y, HOUSE.holeY + 12, easeInOutCubic(u))
                b.hopY = -sin(PI * u) * 7
                if (u >= 1) {
                    b.state = "peek_in"
                    b.stateAge = 0.0
                    b.stateDur = randRange(0.85, 1.3)
                    b.hopY = 0.0
                    S.houseVel += 3.0
                }
            }
            "peek_in" -> {
                b.peekDepth = 0.0
                if (b.stateAge >= b.stateDur) {
                    b.state = "peek_out"
                    b.stateAge = 0.0
                    b.stateDur = randRange(2.2, 3.0)
                    b.peekLook = -1.0
                    b.peekTargetLook = -1.0
                    S.houseVel -= 1.6
                }
            }
            "peek_out" -> {
                val popIn = easeOutBack(clamp(b.stateAge / 0.36, 0.0, 1.0))
                val popOut =
                    if (b.stateAge > b.stateDur - 0.3)
                        1 - smoothstep((b.stateAge - (b.stateDur - 0.3)) / 0.3)
                    else 1.0
                b.peekDepth = popIn * popOut
                b.peekTargetLook = if (b.stateAge > 0.78 && b.stateAge < 1.55) 1.0 else -1.0
                b.peekLook += (b.peekTargetLook - b.peekLook) * min(1.0, dt * 8)
                if (b.stateAge > 1.15 && !b.peekChirpDone) {
                    b.peekChirpDone = true
                    b.beakOpen = 0.9
                    S.chirpBubble =
                        Bubble(HOUSE.holeX - 32, HOUSE.holeY - 16, -1.0, 0.0, 1.35, rand() * 10)
                }
                if (b.stateAge >= b.stateDur) {
                    b.state = "peek_exit"
                    b.stateAge = 0.0
                    b.stateDur = 0.36
                    b.peekDepth = 0.0
                    S.houseVel += 2.2
                }
            }
            "peek_exit" -> {
                val u = clamp(b.stateAge / b.stateDur, 0.0, 1.0)
                val perch = PERCHES.getValue("perch")
                b.x = lerp(HOUSE.holeX, perch.x, easeOutCubic(u))
                b.y = lerp(HOUSE.holeY + 12, perch.y, easeOutCubic(u))
                b.hopY = -sin(PI * u) * 8
                b.facing = -1.0
                if (u >= 1) {
                    b.x = perch.x
                    b.y = perch.y
                    b.hopY = 0.0
                    b.squashX = 1.14
                    b.squashY = 0.86
                    b.state = "idle"
                    b.stateAge = 0.0
                    b.nextActionTimer = nextIdleDelay()
                }
            }
        }

        // 6. Trails & particles expiry (each stroke shortened in place, so
        // the flight under way keeps its own)
        for (i in S.trails.indices.reversed()) {
            val st = S.trails[i]
            while (st.isNotEmpty() && S.t - st[0].born >= 3.4) st.removeAt(0)
            if (st.isEmpty() && b.flight?.stroke !== st) S.trails.removeAt(i)
        }
        S.chirpBubble?.let {
            it.age += dt
            if (it.age >= it.dur) S.chirpBubble = null
        }
        for (lf in S.leaves) {
            lf.age += dt
            lf.x += (lf.vx + S.breeze * 22 + sin(lf.age * 3.2 + lf.swayPhase) * lf.swayAmp) * dt
            lf.y += lf.vy * dt
            lf.rot += cos(lf.age * 3.2 + lf.swayPhase) * 1.4 * dt
            val gy = groundY(lf.x)
            if (lf.y > gy - 1) {
                lf.y = gy - 1
                lf.vx *= 0.8
                lf.vy = 0.0
            }
        }
        S.leaves.removeAll { it.age >= it.dur }

        for (pl in S.pollen) {
            pl.age += dt
            pl.x += (pl.vx + S.breeze * 16) * dt
            pl.y += pl.vy * dt
            pl.vy += 18 * dt
        }
        S.pollen.removeAll { it.age >= it.dur }

        for (rp in S.ripples) rp.age += dt
        S.ripples.removeAll { it.age >= it.dur }

        for (tk in b.peckTicks) tk.age += dt
        b.peckTicks.removeAll { it.age >= 0.28 }
    }

    /* ---------------------------------------------------- responsive framing -- */

    // The tree's world position for the stage's shape: the drawing, its hit
    // area, the branch perch and the bug's branch target move together, and
    // a bird resting on the branch moves with it.
    private fun placeTree(dx: Double) {
        val x = TREE_X0 + dx
        val step = x - TREE.x
        if (step == 0.0) return
        TREE.x = x
        TREE.baseY = groundY(x)
        TREE.branchTip.x += step
        TREE.perch.x += step
        PERCHES.getValue("branch").x = TREE.perch.x
        val b = S.bird
        if (b.perch == "branch" && b.state != "fly") b.x += step
    }

    private fun computeCamera(cw: Double, ch: Double) {
        // The view is chosen for the stage's box (f); the canvas around it, if
        // About made it larger, only shows more of the world.
        val f = S.frame ?: Box(0.0, 0.0, cw, ch)
        val w = f.w
        val h = f.h
        val aspect = w / max(1.0, h)
        val scale: Double
        val cx: Double
        val groundScreenY: Double
        var treeDx = 0.0

        if (aspect >= 1.55) {
            scale = h / 238
            cx = 205.0
            groundScreenY = h * 0.875
        } else if (aspect >= 1.15) {
            scale = min(w / 374, h / 242)
            cx = 204.0
            groundScreenY = h * 0.85
        } else {
            // Narrow: the house keeps its right margin (the view's right edge
            // at 379..391), and the view reaches left to 55..17 rather than
            // 85..17, while the tree steps right by up to 26, so the canopy
            // (its left edge at 39 + dx) keeps 10 units clear of the edge
            // down to aspect 0.65 and below (the view only scales from
            // there), at a scale 9% smaller at most.
            val t = clamp((aspect - 0.65) / 0.5, 0.0, 1.0)
            val targetW = lerp(324.0, 374.0, t)
            scale = w / targetW
            cx = lerp(379.0, 391.0, t) - targetW / 2
            groundScreenY = h * lerp(0.76, 0.85, t)
            treeDx = lerp(26.0, 0.0, t)
        }
        placeTree(treeDx)

        val c = S.cam
        c.scale = scale
        c.ox = f.x + w * 0.5 - cx * scale
        c.oy = f.y + groundScreenY - 212 * scale
        c.visLeft = -c.ox / scale
        c.visRight = (cw - c.ox) / scale
        c.visTop = -c.oy / scale
        c.visBottom = (ch - c.oy) / scale
        // the stage's part of the world, all of it unless the canvas is larger
        c.actLeft = (f.x - c.ox) / scale
        c.actRight = (f.x + w - c.ox) / scale
        c.wide = f.w < cw - 1 || f.h < ch - 1
        c.skyLift = clamp(((c.oy - f.y) / scale) * 0.42, 0.0, 56.0)
    }

    /* ------------------------------------------------------- drawing helpers -- */

    private val ctx = Ctx()

    private fun strokeStyle(color: Int, width: Double = 1.5) {
        ctx.strokeStyle = color
        ctx.lineWidth = width
    }

    /* ------------------------------------------------ drawing: sky & ground -- */

    private fun drawSkyElements() {
        val skyY = 44 - S.cam.skyLift
        val sunX = 196.0

        ctx.save()
        if (!P.isDark) {
            // Hand-drawn sun with warm honey wash and gently breathing rays
            val pulse = 1 + S.sunPulse * 0.14
            ctx.translate(sunX, skyY)
            ctx.scale(pulse, pulse)

            ctx.beginPath()
            ctx.arc(0.0, 0.0, 14.2, 0.0, PI * 2)
            ctx.fillStyle = P.sunFill
            ctx.fill()
            strokeStyle(P.ink, 1.38)
            ctx.stroke()

            val rot = S.t * 0.04
            strokeStyle(P.sunRay, 1.35)
            val rayLengths = doubleArrayOf(8.2, 5.2, 7.6, 5.8, 8.6, 5.0, 7.8, 5.5, 7.2)
            for (i in 0 until 9) {
                val a = rot + (i / 9.0) * PI * 2 + (if (i % 2 == 0) 0.04 else -0.03)
                val r0 = 18.8
                val breathe = sin(S.t * 1.35 + i * 1.15) * 1.05
                val r1 = r0 + rayLengths[i] + breathe + S.sunPulse * 3.5
                ctx.beginPath()
                ctx.moveTo(cos(a) * r0, sin(a) * r0)
                ctx.lineTo(cos(a) * r1, sin(a) * r1)
                ctx.stroke()
            }
        } else {
            // Dark mode: storybook 4-point sparkle stars & tiny night dots
            for (st in STARS) {
                val sx = st.x
                val sy = st.y - S.cam.skyLift * 0.85
                if (sx < S.cam.actLeft - 12 || sx > S.cam.actRight + 12) continue
                val tw = 0.45 + 0.55 * (0.5 + 0.5 * sin(S.t * st.speed + st.phase))
                ctx.save()
                ctx.translate(sx, sy)
                ctx.globalAlpha = 0.38 + 0.58 * tw
                if (st.sparkle) {
                    val r = st.r * (0.85 + 0.25 * tw)
                    val q = r * 0.24
                    ctx.beginPath()
                    ctx.moveTo(0.0, -r)
                    ctx.quadraticCurveTo(q * 0.6, -q * 0.6, r, 0.0)
                    ctx.quadraticCurveTo(q * 0.6, q * 0.6, 0.0, r)
                    ctx.quadraticCurveTo(-q * 0.6, q * 0.6, -r, 0.0)
                    ctx.quadraticCurveTo(-q * 0.6, -q * 0.6, 0.0, -r)
                    ctx.closePath()
                    ctx.fillStyle = P.sunFill
                    ctx.fill()
                    strokeStyle(P.heroInk, 0.9)
                    ctx.stroke()
                } else {
                    ctx.beginPath()
                    ctx.arc(0.0, 0.0, st.r * (0.85 + 0.2 * tw), 0.0, PI * 2)
                    ctx.fillStyle = P.heroInk
                    ctx.fill()
                }
                ctx.restore()
            }

            // A geometric crescent moon
            val pulse = 1 + S.sunPulse * 0.14
            ctx.translate(sunX, skyY)
            ctx.scale(pulse, pulse)
            ctx.rotate(-0.18 + sin(S.t * 0.48) * 0.03)
            // Two intersecting circles, outer (0, 0, R = 14.5) and inner
            // (6.2, -2.6, r = 12.2), and the angles where they cross
            val bigR = 14.5
            val cx = 6.2
            val cy = -2.6
            val r = 12.2
            val d = hypot(cx, cy)
            val baseAng = atan2(cy, cx)
            val cosA = clamp((bigR * bigR + d * d - r * r) / (2 * bigR * d), -1.0, 1.0)
            val alpha = acos(cosA)
            val p1x = cos(baseAng + alpha) * bigR
            val p1y = sin(baseAng + alpha) * bigR
            val p2x = cos(baseAng - alpha) * bigR
            val p2y = sin(baseAng - alpha) * bigR
            val innerA1 = atan2(p1y - cy, p1x - cx)
            val innerA2 = atan2(p2y - cy, p2x - cx)

            ctx.beginPath()
            ctx.arc(0.0, 0.0, bigR, baseAng + alpha, baseAng - alpha + PI * 2, false)
            ctx.arc(cx, cy, r, innerA2, innerA1, true)
            ctx.closePath()
            ctx.fillStyle = P.sunFill
            ctx.fill()
            strokeStyle(P.heroInk, 1.38)
            ctx.stroke()
        }
        ctx.restore()

        // Drifting hand-drawn clouds
        for (c in S.clouds) {
            val cy = c.y - S.cam.skyLift * (if (c.variant == 0) 0.55 else 0.8)
            ctx.save()
            // On a canvas larger than its stage, the clouds' span ends in
            // view, so a cloud fades in at its left end and out at its right.
            if (S.cam.wide) {
                val span = 84
                ctx.globalAlpha =
                    min(
                        clamp((c.x - (S.cam.actLeft - span)) / 70, 0.0, 1.0),
                        clamp((S.cam.actRight + span - c.x) / 70, 0.0, 1.0),
                    )
            }
            drawCloud(c.x, cy, c.scale, c.variant)
            ctx.restore()
        }
    }

    private fun drawCloud(x: Double, y: Double, s: Double, variant: Int) {
        ctx.save()
        ctx.translate(x, y)
        ctx.scale(s, s)
        ctx.beginPath()
        if (variant == 0) {
            ctx.moveTo(-22.0, 8.0)
            ctx.bezierCurveTo(-30.0, 8.0, -31.0, -3.0, -22.0, -4.0)
            ctx.bezierCurveTo(-22.0, -14.0, -8.0, -18.0, -1.0, -10.0)
            ctx.bezierCurveTo(6.0, -16.0, 20.0, -12.0, 20.0, -2.0)
            ctx.bezierCurveTo(29.0, -1.0, 29.0, 8.0, 20.0, 8.0)
            ctx.quadraticCurveTo(0.0, 9.5, -22.0, 8.0)
        } else {
            ctx.moveTo(-17.0, 6.0)
            ctx.bezierCurveTo(-24.0, 6.0, -24.0, -3.0, -15.0, -4.0)
            ctx.bezierCurveTo(-13.0, -13.0, 1.0, -14.0, 5.0, -5.0)
            ctx.bezierCurveTo(15.0, -7.0, 22.0, -1.0, 18.0, 6.0)
            ctx.quadraticCurveTo(0.0, 7.2, -17.0, 6.0)
        }
        ctx.closePath()
        ctx.fillStyle = P.cloudFill
        ctx.fill()
        strokeStyle(P.cloudStroke, 1.25)
        ctx.stroke()

        // A soft inner puff line
        ctx.beginPath()
        if (variant == 0) {
            ctx.moveTo(-14.0, 4.5)
            ctx.quadraticCurveTo(0.0, 5.8, 13.0, 4.2)
        } else {
            ctx.moveTo(-9.0, 3.0)
            ctx.quadraticCurveTo(1.0, 4.0, 10.0, 2.8)
        }
        strokeStyle(P.cloudFine, 0.85)
        ctx.stroke()
        ctx.restore()
    }

    private fun drawMeadow() {
        val left = S.cam.visLeft - 24
        val right = S.cam.visRight + 24
        val bottom = S.cam.visBottom + 24

        // A distant rolling hill's line
        ctx.save()
        ctx.beginPath()
        var x = left
        while (x <= right) {
            val y = 198 + sin(x * 0.0065 + 1.4) * 7 + cos(x * 0.013) * 3
            if (x == left) ctx.moveTo(x, y) else ctx.lineTo(x, y)
            x += 14
        }
        strokeStyle(P.hillLine, 1.05)
        ctx.stroke()
        ctx.restore()

        // The meadow's wash below the ground line
        ctx.save()
        ctx.beginPath()
        ctx.moveTo(left, bottom)
        x = left
        while (x <= right) {
            ctx.lineTo(x, groundY(x))
            x += 10
        }
        ctx.lineTo(right, groundY(right))
        ctx.lineTo(right, bottom)
        ctx.closePath()
        ctx.fillStyle = P.meadowWash
        ctx.fill()

        // The ground line
        ctx.beginPath()
        x = left
        while (x <= right) {
            val y = groundY(x)
            if (x == left) ctx.moveTo(x, y) else ctx.lineTo(x, y)
            x += 10
        }
        ctx.lineTo(right, groundY(right))
        strokeStyle(P.ink, 1.45)
        ctx.stroke()
        ctx.restore()

        // Grass wisps along the ground
        strokeStyle(P.ink, 1.12)
        for (g in GRASS_TUFTS) {
            if (g.x < left || g.x > right) continue
            val gy = groundY(g.x)
            val sway = S.breeze * 3.2 + sin(S.t * 1.4 + g.phase) * 0.8
            ctx.save()
            ctx.translate(g.x, gy + 0.5)
            ctx.scale(g.scale, g.scale)
            ctx.beginPath()
            ctx.moveTo(0.0, 0.0)
            ctx.quadraticCurveTo(-2 + sway * 0.5, -5.0, -4.5 + sway, -9.2)
            ctx.moveTo(1.5, 0.0)
            ctx.quadraticCurveTo(2 + sway * 0.6, -6.0, 3.5 + sway, -10.5)
            if (g.blades == 3) {
                ctx.moveTo(3.0, 0.0)
                ctx.quadraticCurveTo(5 + sway * 0.5, -4.0, 7.2 + sway * 0.8, -7.2)
            }
            ctx.stroke()
            ctx.restore()
        }

        if (S.cam.wide) drawLongMeadow(left, right)
    }

    // A canvas larger than its stage shows the meadow far past the garden:
    // tufts on as GRASS_TUFTS leave off, spaced by a fixed hash of their
    // number (the seeded rand() would shift every later draw of the scene),
    // and now and then a small flower, smaller than the garden's daisies.
    private fun hash01(k: Double): Double {
        val v = sin(k * 127.1 + 311.7) * 43758.5453
        return v - floor(v)
    }

    private fun drawLongMeadow(left: Double, right: Double) {
        val sway = S.breeze * 3.2
        for (dir in intArrayOf(-1, 1)) {
            var x = if (dir < 0) -108.0 else 548.0
            var k = 1
            while (if (dir < 0) x > left else x < right) {
                val h = hash01((k * dir).toDouble())
                val gy = groundY(x)
                val wave = sway + sin(S.t * 1.4 + h * 6.3) * 0.8
                if (k % 5 == 3) {
                    drawSmallFlower(x, gy, h, wave)
                } else {
                    val sc = 0.68 + 0.22 * hash01(k * dir + 0.5)
                    ctx.save()
                    ctx.translate(x, gy + 0.5)
                    ctx.scale(sc, sc)
                    strokeStyle(P.ink, 1.12)
                    ctx.beginPath()
                    ctx.moveTo(0.0, 0.0)
                    ctx.quadraticCurveTo(-2 + wave * 0.5, -5.0, -4.5 + wave, -9.2)
                    ctx.moveTo(1.5, 0.0)
                    ctx.quadraticCurveTo(2 + wave * 0.6, -6.0, 3.5 + wave, -10.5)
                    if (h > 0.45) {
                        ctx.moveTo(3.0, 0.0)
                        ctx.quadraticCurveTo(5 + wave * 0.5, -4.0, 7.2 + wave * 0.8, -7.2)
                    }
                    ctx.stroke()
                    ctx.restore()
                }
                x += dir * (40 + 46 * h)
                k++
            }
        }
    }

    private fun drawSmallFlower(x: Double, gy: Double, h: Double, wave: Double) {
        val height = 13 + 7 * h
        val tipX = wave * 0.9 + (h - 0.5) * 4
        val tipY = -height
        ctx.save()
        ctx.translate(x, gy + 0.5)
        strokeStyle(P.ink, 1.1)
        ctx.beginPath()
        ctx.moveTo(0.0, 0.0)
        ctx.quadraticCurveTo(tipX * 0.2, tipY * 0.55, tipX, tipY)
        ctx.stroke()
        drawLeaf(tipX * 0.12, tipY * 0.4, if (h > 0.5) -0.5 else PI + 0.5, 0.55)
        ctx.translate(tipX, tipY)
        ctx.fillStyle = if (h > 0.5) P.petalSmall else P.petalMain
        strokeStyle(P.ink, 1.0)
        for (i in 0 until 5) {
            ctx.save()
            ctx.rotate(i / 5.0 * PI * 2 - PI / 2 + h)
            ctx.beginPath()
            ctx.ellipse(4.1, 0.0, 2.6, 1.8)
            ctx.fill()
            ctx.stroke()
            ctx.restore()
        }
        ctx.beginPath()
        ctx.arc(0.0, 0.0, 2.1, 0.0, PI * 2)
        ctx.fillStyle = P.flowerCenter
        ctx.fill()
        ctx.stroke()
        ctx.restore()
    }

    /* ---------------------------------------------------- drawing: the tree -- */

    private fun drawTree() {
        if (TREE.branchTip.x + 14 < S.cam.visLeft) return

        // drawn about TREE_X0, standing at TREE.x
        ctx.save()
        ctx.translate(TREE.x, TREE.baseY)
        ctx.rotate(S.treeSway)
        ctx.translate(-TREE_X0, -TREE.baseY)

        // 1. Trunk & curved perching branch
        ctx.beginPath()
        ctx.moveTo(71.5, TREE.baseY + 1)
        ctx.quadraticCurveTo(77.0, 178.0, 78.0, 128.0)
        ctx.lineTo(88.0, 128.0)
        ctx.quadraticCurveTo(88.0, 141.0, 90.0, 146.0)
        ctx.quadraticCurveTo(108.0, 141.5, 132.5, 134.5)
        ctx.quadraticCurveTo(134.0, 136.0, 132.0, 138.2)
        ctx.quadraticCurveTo(109.0, 146.0, 90.0, 154.0)
        ctx.quadraticCurveTo(90.0, 182.0, 95.5, TREE.baseY + 1)
        ctx.closePath()
        ctx.fillStyle = P.treeTrunk
        ctx.fill()

        // Trunk & branch outline
        ctx.beginPath()
        ctx.moveTo(71.5, TREE.baseY)
        ctx.quadraticCurveTo(77.0, 178.0, 78.0, 128.0)
        ctx.moveTo(88.0, 128.0)
        ctx.quadraticCurveTo(88.0, 141.0, 90.0, 146.0)
        ctx.quadraticCurveTo(108.0, 141.5, 132.5, 134.5)
        ctx.moveTo(132.0, 138.2)
        ctx.quadraticCurveTo(109.0, 146.0, 90.0, 154.0)
        ctx.quadraticCurveTo(90.0, 182.0, 95.5, TREE.baseY)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // A twig's fork, fine bark lines and a knot
        ctx.beginPath()
        ctx.moveTo(123.0, 138.2)
        ctx.quadraticCurveTo(125.5, 133.0, 129.0, 130.5)
        strokeStyle(P.ink, 1.15)
        ctx.stroke()

        ctx.beginPath()
        ctx.moveTo(82.5, 197.0)
        ctx.quadraticCurveTo(82.0, 178.0, 83.5, 162.0)
        strokeStyle(P.inkFine, 0.85)
        ctx.stroke()

        ctx.beginPath()
        ctx.ellipse(84.2, 173.0, 1.8, 3.0, 0.08)
        strokeStyle(P.inkFine, 0.85)
        ctx.stroke()

        // Two little leaves at the branch's tip
        drawLeaf(132.5, 135.0, -0.45, 0.95)
        drawLeaf(128.5, 130.8, -1.05, 0.78)

        // 2. The scalloped canopy
        ctx.beginPath()
        ctx.moveTo(54.0, 130.0)
        ctx.bezierCurveTo(36.0, 128.0, 34.0, 104.0, 48.0, 97.0)
        ctx.bezierCurveTo(42.0, 81.0, 56.0, 65.0, 72.0, 68.0)
        ctx.bezierCurveTo(78.0, 55.0, 102.0, 56.0, 106.0, 71.0)
        ctx.bezierCurveTo(123.0, 71.0, 130.0, 89.0, 118.0, 102.0)
        ctx.bezierCurveTo(126.0, 116.0, 114.0, 133.0, 96.0, 130.0)
        ctx.bezierCurveTo(85.0, 135.0, 66.0, 135.0, 54.0, 130.0)
        ctx.closePath()
        ctx.fillStyle = P.treeCanopy
        ctx.fill()
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // Foliage curls inside it
        ctx.beginPath()
        ctx.moveTo(64.0, 91.0)
        ctx.quadraticCurveTo(72.0, 84.0, 81.0, 89.0)
        ctx.moveTo(88.0, 109.0)
        ctx.quadraticCurveTo(97.0, 103.0, 104.0, 109.0)
        ctx.moveTo(73.0, 114.0)
        ctx.quadraticCurveTo(64.0, 112.0, 60.0, 118.0)
        strokeStyle(P.inkFine, 0.92)
        ctx.stroke()

        ctx.restore()
    }

    private fun drawLeaf(x: Double, y: Double, angle: Double, scale: Double = 1.0) {
        ctx.save()
        ctx.translate(x, y)
        ctx.rotate(angle)
        ctx.scale(scale, scale)
        ctx.beginPath()
        ctx.moveTo(0.0, 0.0)
        ctx.quadraticCurveTo(4.5, -4.0, 9.5, 0.0)
        ctx.quadraticCurveTo(4.5, 4.0, 0.0, 0.0)
        ctx.closePath()
        ctx.fillStyle = P.leafFill
        ctx.fill()
        strokeStyle(P.ink, 1.1)
        ctx.stroke()
        ctx.restore()
    }

    /* ------------------------------------------------------ drawing: flowers -- */

    private fun drawFlowers() {
        for (fl in FLOWERS) {
            ctx.save()
            ctx.translate(fl.x, fl.baseY)

            val bend = fl.angle * fl.height
            val tipX = fl.lean + bend
            val tipY = -fl.height + abs(bend) * 0.14
            val cpX = fl.lean * 0.35 + bend * 0.45
            val cpY = -fl.height * 0.52

            ctx.beginPath()
            ctx.moveTo(0.0, 0.5)
            ctx.quadraticCurveTo(cpX, cpY, tipX, tipY)
            strokeStyle(P.ink, 1.35)
            ctx.stroke()

            val lx1 = lerp(0.0, cpX, 0.62)
            val ly1 = lerp(0.0, cpY, 0.62)
            drawLeaf(lx1, ly1, -0.45 + fl.angle * 0.5, if (fl.main) 0.9 else 0.7)
            if (fl.main) {
                val lx2 = lerp(0.0, cpX, 0.9)
                val ly2 = lerp(0.0, cpY, 0.9)
                drawLeaf(lx2, ly2, PI + 0.5 + fl.angle * 0.5, 0.82)
            }

            ctx.translate(tipX, tipY)
            ctx.rotate(fl.angle * 0.9)

            ctx.fillStyle = if (fl.main) P.petalMain else P.petalSmall
            strokeStyle(P.ink, 1.2)
            for (i in 0 until fl.petals) {
                val a = (i.toDouble() / fl.petals) * PI * 2 - PI / 2
                ctx.save()
                ctx.rotate(a)
                ctx.beginPath()
                ctx.ellipse(
                    fl.centerR + fl.petalLen * 0.44,
                    0.0,
                    fl.petalLen * 0.54,
                    fl.petalW * 0.52,
                )
                ctx.fill()
                ctx.stroke()
                ctx.restore()
            }

            ctx.beginPath()
            ctx.arc(0.0, 0.0, fl.centerR, 0.0, PI * 2)
            ctx.fillStyle = P.flowerCenter
            ctx.fill()
            strokeStyle(P.ink, 1.2)
            ctx.stroke()

            ctx.restore()
        }
    }

    /* ---------------------------------------------------- drawing: birdhouse -- */

    private fun drawBirdhouse() {
        ctx.save()
        ctx.translate(HOUSE.x, HOUSE.baseY)
        ctx.rotate(S.houseWiggle * 0.022)
        ctx.translate(-HOUSE.x, -HOUSE.baseY)

        // 1. Post (as piquito.net/privacy's)
        ctx.beginPath()
        ctx.rect(HOUSE.x - 6, HOUSE.wallBottom, 12.0, HOUSE.baseY - HOUSE.wallBottom + 1)
        ctx.fillStyle = P.housePost
        ctx.fill()
        ctx.beginPath()
        ctx.moveTo(HOUSE.x - 6, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.x - 6, HOUSE.baseY)
        ctx.moveTo(HOUSE.x + 6, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.x + 6, HOUSE.baseY)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // 2. Walls and the gable's wash
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop)
        ctx.lineTo(HOUSE.x, HOUSE.roofPeakY + 4)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom)
        ctx.closePath()
        ctx.fillStyle = P.houseWall
        ctx.fill()

        // Open-top walls (piquito.net/privacy's gesture)
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop)
        ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom)
        ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop)
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // Faint board lines
        ctx.beginPath()
        ctx.moveTo(HOUSE.wallLeft + 15, HOUSE.wallTop + 14)
        ctx.lineTo(HOUSE.wallLeft + 15, HOUSE.wallBottom - 6)
        ctx.moveTo(HOUSE.wallRight - 15, HOUSE.wallTop + 14)
        ctx.lineTo(HOUSE.wallRight - 15, HOUSE.wallBottom - 6)
        strokeStyle(P.inkWood, 0.8)
        ctx.stroke()

        // 3. The overhanging V roof
        ctx.beginPath()
        ctx.moveTo(HOUSE.eaveLeft, HOUSE.eaveY)
        ctx.lineTo(HOUSE.x, HOUSE.roofPeakY)
        ctx.lineTo(HOUSE.eaveRight, HOUSE.eaveY)
        strokeStyle(P.ink, 1.65)
        ctx.stroke()

        // 4. The round dark entrance
        ctx.beginPath()
        ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR, 0.0, PI * 2)
        ctx.fillStyle = P.hole
        ctx.fill()
        strokeStyle(P.ink, 1.5)
        ctx.stroke()

        // 5. The budgie's head out of the doorway
        if (S.bird.state == "peek_out" && S.bird.peekDepth > 0.02) {
            drawPeekingBird(S.bird.peekDepth, S.bird.peekLook)
        }

        // 6. The perch peg below the hole, with headroom
        ctx.beginPath()
        ctx.moveTo(HOUSE.perchLeft, HOUSE.perchY)
        ctx.lineTo(HOUSE.perchRight, HOUSE.perchY)
        strokeStyle(P.ink, 2.2)
        ctx.stroke()

        ctx.restore()
    }

    private fun drawPeekingBird(depth: Double, lookDir: Double) {
        val b = S.bird
        val face = if (lookDir >= 0) 1.0 else -1.0
        ctx.save()
        // Clipped at the hole's lower rim, open above and in front
        ctx.beginPath()
        ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR - 0.5, 0.0, PI, false)
        ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY)
        ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY - 28)
        ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY - 28)
        ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY)
        ctx.closePath()
        ctx.clip()

        val rise = lerp(13.0, -1.6, depth)
        ctx.translate(HOUSE.holeX + face * 2.2, HOUSE.holeY + 2 + rise)
        ctx.scale(face * 0.92, 0.92)

        // The head
        ctx.beginPath()
        ctx.arc(0.0, 2.0, 10.2, 0.0, PI * 2)
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.38)
        ctx.stroke()

        // The beak, past the rim
        drawBeakAt(9.4, -0.4, b.beakOpen)

        // The eye, which blinks
        if (b.blinkDur > 0) {
            ctx.beginPath()
            ctx.arc(3.8, -1.2, 1.9, 0.15 * PI, 0.85 * PI)
            strokeStyle(P.heroInk, 1.3)
            ctx.stroke()
        } else {
            ctx.beginPath()
            ctx.arc(3.8, -1.2, 1.85, 0.0, PI * 2)
            ctx.fillStyle = P.heroInk
            ctx.fill()
            ctx.beginPath()
            ctx.arc(4.35, -1.8, 0.55, 0.0, PI * 2)
            ctx.fillStyle = P.surface
            ctx.fill()
        }

        // The cheek spot
        ctx.beginPath()
        ctx.ellipse(6.2, 5.2, 1.75, 1.4)
        ctx.fillStyle = P.plumePress
        ctx.fill()

        ctx.restore()
    }

    /* ------------------------------------------------- drawing: flight trail -- */

    private fun drawFlightTrail() {
        if (S.staticTrail && calm) {
            // from under the branch tip, wherever placeTree() has the tree
            val d = TREE.x - TREE_X0
            ctx.save()
            ctx.beginPath()
            ctx.moveTo(126 + d, 174.0)
            ctx.bezierCurveTo(164 + d * 0.6, 174.0, 198.0, 152.0, 212.0, 128.0)
            ctx.bezierCurveTo(226.0, 104.0, 214.0, 78.0, 194.0, 82.0)
            ctx.bezierCurveTo(175.0, 86.0, 176.0, 114.0, 200.0, 124.0)
            ctx.bezierCurveTo(228.0, 136.0, 258.0, 138.0, 280.0, 136.0)
            strokeStyle(P.trail, 1.45)
            ctx.setLineDash(5f, 7f)
            ctx.stroke()
            ctx.setLineDash()
            ctx.restore()
            return
        }

        if (S.trails.isEmpty()) return

        // piquito.net's [5, 7] dashes, each flight's stroke in four bands
        // that fade with their age
        ctx.save()
        ctx.lineWidth = 1.45
        ctx.setLineDash(5f, 7f)

        for (stroke in S.trails) {
            val n = stroke.size
            if (n < 3) continue
            val bands = 4
            for (band in 0 until bands) {
                val i0 = floor((band.toDouble() / bands) * (n - 1)).toInt()
                val i1 = min(n - 1, ceil(((band + 1).toDouble() / bands) * (n - 1)).toInt())
                if (i1 <= i0) continue
                val midPt = stroke[floor((i0 + i1) * 0.5).toInt()]
                val age = S.t - midPt.born
                val alpha = clamp(1 - age / 3.2, 0.0, 1.0) * 0.6
                if (alpha <= 0.02) continue

                ctx.strokeStyle = rgba(P.inkMuted, alpha)
                ctx.beginPath()
                ctx.moveTo(stroke[i0].x, stroke[i0].y)
                for (i in i0 + 1..i1) ctx.lineTo(stroke[i].x, stroke[i].y)
                ctx.stroke()
            }
        }
        ctx.setLineDash()
        ctx.restore()
    }

    /* ------------------------------------------------------ drawing: the bug -- */

    private fun drawBug() {
        val bug = S.bug

        for (pt in bug.history) {
            val alpha = clamp(1 - (S.t - pt.born) / 0.85, 0.0, 1.0) * 0.36
            if (alpha <= 0.01) continue
            ctx.beginPath()
            ctx.arc(pt.x, pt.y, 0.95, 0.0, PI * 2)
            ctx.fillStyle = rgba(P.inkMuted, alpha)
            ctx.fill()
        }

        val dir = if (bug.vx >= 0) 1.0 else -1.0
        val tilt = clamp(bug.vy * 0.008, -0.35, 0.35)
        val wFlap = sin(bug.wingPhase)

        ctx.save()
        ctx.translate(bug.x, bug.y)
        ctx.scale(dir, 1.0)
        ctx.rotate(tilt)

        if (P.isDark) {
            // The firefly's warm pulsing glow behind its tail: the one
            // gradient, from radius 0.5 out to 13 at its brightest
            val gPulse = 0.62 + 0.38 * sin(bug.glowPhase)
            val r1 = 13 * gPulse
            ctx.fillShader =
                RadialGradient(
                    -3.5f,
                    0.5f,
                    r1.toFloat(),
                    intArrayOf(rgba(P.beak, 0.65 * gPulse), rgba(P.beak, 0.0)),
                    floatArrayOf((0.5 / r1).toFloat(), 1f),
                    Shader.TileMode.CLAMP,
                )
            ctx.beginPath()
            ctx.arc(-3.5, 0.5, r1, 0.0, PI * 2)
            ctx.fill()
        }

        // Back fluttering wing
        ctx.save()
        ctx.translate(-0.5, -2.5)
        ctx.rotate(-0.4 + wFlap * 0.55)
        ctx.beginPath()
        ctx.ellipse(0.0, -3.2, 2.2, 3.6)
        ctx.fillStyle = P.bugWing
        ctx.fill()
        strokeStyle(P.ink, 0.95)
        ctx.stroke()
        ctx.restore()

        // Little oval body
        ctx.beginPath()
        ctx.ellipse(0.0, 0.0, 4.6, 3.2)
        ctx.fillStyle = P.bugBody
        ctx.fill()
        strokeStyle(P.ink, 1.15)
        ctx.stroke()

        if (!P.isDark) {
            ctx.beginPath()
            ctx.moveTo(-1.3, -2.8)
            ctx.lineTo(-1.3, 2.8)
            ctx.moveTo(1.2, -2.7)
            ctx.lineTo(1.2, 2.7)
            strokeStyle(P.ink, 1.0)
            ctx.stroke()
        } else {
            val gPulse = 0.72 + 0.28 * sin(bug.glowPhase)
            ctx.beginPath()
            ctx.arc(-3.0, 0.3, 1.85, 0.0, PI * 2)
            ctx.fillStyle = rgba(P.beak, gPulse)
            ctx.fill()
        }

        // Front fluttering wing
        ctx.save()
        ctx.translate(0.8, -2.4)
        ctx.rotate(0.25 - wFlap * 0.62)
        ctx.beginPath()
        ctx.ellipse(0.0, -3.4, 2.1, 3.7)
        ctx.fillStyle = P.bugWing
        ctx.fill()
        strokeStyle(P.ink, 0.95)
        ctx.stroke()
        ctx.restore()

        // Tiny antenna
        ctx.beginPath()
        ctx.moveTo(3.8, -1.6)
        ctx.quadraticCurveTo(5.6, -4.4, 6.8, -3.6)
        strokeStyle(P.ink, 0.9)
        ctx.stroke()

        ctx.restore()
    }

    /* ------------------------------------------------------ drawing: Piquito -- */

    private fun drawBeakAt(x: Double, y: Double, openAmt: Double) {
        ctx.save()
        ctx.translate(x, y)
        if (openAmt > 0.04) {
            ctx.save()
            ctx.rotate(openAmt * 0.36)
            ctx.beginPath()
            ctx.moveTo(0.0, 3.2)
            ctx.quadraticCurveTo(2.8, 3.6, 3.4, 5.2)
            ctx.quadraticCurveTo(1.6, 5.8, 0.0, 5.1)
            ctx.closePath()
            ctx.fillStyle = P.beak
            ctx.fill()
            strokeStyle(P.heroInk, 1.05)
            ctx.stroke()
            ctx.restore()
        }
        ctx.rotate(-openAmt * 0.24)
        ctx.beginPath()
        ctx.moveTo(0.0, 0.0)
        ctx.bezierCurveTo(4.0, 0.0, 5.6, 3.0, 4.2, 6.6)
        ctx.bezierCurveTo(3.2, 5.6, 1.6, 5.0, 0.2, 5.4)
        ctx.closePath()
        ctx.fillStyle = P.beak
        ctx.fill()
        strokeStyle(P.heroInk, 1.15)
        ctx.stroke()
        ctx.restore()
    }

    private fun drawBird() {
        val b = S.bird
        if (b.state == "peek_in" || b.state == "peek_out") return

        val flying = b.state == "fly"
        val breathe = if (flying) 0.0 else sin(S.t * 1.9) * 0.55

        ctx.save()

        var houseScale = 1.0
        if (b.state == "peek_enter") {
            houseScale = lerp(1.0, 0.45, smoothstep(b.stateAge / b.stateDur))
        } else if (b.state == "peek_exit") {
            houseScale = lerp(0.45, 1.0, smoothstep(b.stateAge / b.stateDur))
        }

        if ((b.perch == "perch" || b.perch == "roof") && !flying) {
            ctx.translate(HOUSE.x, HOUSE.baseY)
            ctx.rotate(S.houseWiggle * 0.022)
            ctx.translate(-HOUSE.x, -HOUSE.baseY)
        } else if (b.perch == "branch" && !flying) {
            ctx.translate(TREE.x, TREE.baseY)
            ctx.rotate(S.treeSway)
            ctx.translate(-TREE.x, -TREE.baseY)
        }

        ctx.translate(b.x, b.y + b.hopY)
        ctx.scale(b.facing * BIRD_SCALE * houseScale, BIRD_SCALE * houseScale)

        if (flying) {
            ctx.rotate(b.pitch)
            ctx.translate(-57.0, -36.0)
            drawBirdGeometry(flying = true, flap = b.wingFlap)
        } else {
            ctx.scale(b.squashX, b.squashY)

            // Standing legs & two-toed feet
            val legLift = if (b.hopY < -2) clamp(-b.hopY * 0.25, 0.0, 3.2) else 0.0
            strokeStyle(P.heroInk, 1.3)
            ctx.beginPath()
            // Back leg
            ctx.moveTo(-2.8, -11.5)
            ctx.lineTo(-4.0, -legLift)
            ctx.moveTo(-6.5, -legLift)
            ctx.lineTo(-0.8, -legLift)
            // Front leg
            ctx.moveTo(3.0, -11.0)
            ctx.lineTo(3.4, -legLift)
            ctx.moveTo(0.8, -legLift)
            ctx.lineTo(6.8, -legLift)
            ctx.stroke()

            // Upright budgie posture pivoting over its feet
            ctx.translate(0.0, -10.5 + breathe)
            ctx.rotate(-0.34 + b.pitch)
            ctx.translate(-57.0, -47.0)
            drawBirdGeometry(flying = false, flap = 0.0)
        }

        ctx.restore()

        // Peck impact motion ticks
        for (tk in b.peckTicks) {
            val alpha = clamp(1 - tk.age / 0.28, 0.0, 1.0)
            val spread = 2 + tk.age * 24
            ctx.save()
            ctx.translate(tk.x, tk.y)
            strokeStyle(rgba(P.heroInk, alpha * 0.78), 1.15)
            for (ang in doubleArrayOf(-2.4, -1.7, -1.0)) {
                ctx.beginPath()
                ctx.moveTo(cos(ang) * (spread * 0.6), sin(ang) * (spread * 0.6))
                ctx.lineTo(cos(ang) * (spread + 4.2), sin(ang) * (spread + 4.2))
                ctx.stroke()
            }
            ctx.restore()
        }
    }

    private fun drawBirdGeometry(flying: Boolean, flap: Double) {
        val b = S.bird

        // 1. The long tail (piquito.net's silhouette), tilted above the
        //    ground or perch at rest
        ctx.save()
        ctx.translate(39.0, 42.0)
        ctx.rotate(if (flying) -0.02 else 0.28 + b.tailWag)
        ctx.translate(-39.0, -42.0)
        ctx.beginPath()
        ctx.moveTo(39.0, 40.0)
        ctx.lineTo(12.0, 50.5)
        ctx.bezierCurveTo(12.5, 53.0, 14.5, 54.5, 17.0, 54.0)
        ctx.lineTo(40.0, 45.0)
        ctx.closePath()
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.35)
        ctx.stroke()

        ctx.beginPath()
        ctx.moveTo(38.5, 42.8)
        ctx.lineTo(15.0, 52.2)
        strokeStyle(P.heroInkFine, 0.95)
        ctx.stroke()
        ctx.restore()

        // 2. Feet tucked in flight
        if (flying) {
            ctx.beginPath()
            ctx.moveTo(55.5, 49.0)
            ctx.lineTo(53.5, 52.6)
            ctx.moveTo(60.0, 49.4)
            ctx.lineTo(59.0, 53.0)
            strokeStyle(P.heroInk, 1.15)
            ctx.stroke()
        }

        // 3. Plump body & round head (piquito.net's paths)
        ctx.beginPath()
        ctx.moveTo(76.0, 27.0)
        ctx.bezierCurveTo(76.0, 20.5, 71.5, 16.0, 66.0, 16.0)
        ctx.bezierCurveTo(60.5, 16.0, 56.5, 19.5, 56.0, 24.5)
        ctx.bezierCurveTo(50.0, 27.0, 43.0, 32.0, 37.5, 38.0)
        ctx.bezierCurveTo(36.0, 41.0, 37.0, 44.0, 40.0, 45.5)
        ctx.bezierCurveTo(48.0, 50.5, 62.0, 50.5, 69.0, 43.5)
        ctx.bezierCurveTo(74.0, 39.0, 76.0, 33.5, 76.0, 27.0)
        ctx.closePath()
        ctx.fillStyle = P.birdBody
        ctx.fill()
        strokeStyle(P.heroInk, 1.35)
        ctx.stroke()

        // 4. The scalloped wing
        if (flying) {
            val f = clamp(flap, -1.0, 1.0)
            val k = (f + 1) * 0.5
            val tipX = lerp(47.0, 40.5, k)
            val tipY = lerp(55.5, 4.5, k)
            val c1x = lerp(58.0, 58.5, k)
            val c1y = lerp(42.0, 16.0, k)
            val c2x = lerp(52.0, 51.0, k)
            val c2y = lerp(52.0, 8.5, k)

            val s1x = 44.0
            val s1y = lerp(50.5, 11.5, k)
            val s2x = lerp(48.5, 48.0, k)
            val s2y = lerp(44.5, 18.0, k)
            val s3x = lerp(52.5, 52.0, k)
            val s3y = lerp(38.0, 24.0, k)
            val endX = 55.0
            val endY = lerp(32.5, 29.5, k)
            val scOff = if (f >= 0) -2.2 else 2.2

            ctx.beginPath()
            ctx.moveTo(61.5, 25.0)
            ctx.bezierCurveTo(c1x, c1y, c2x, c2y, tipX, tipY)
            ctx.quadraticCurveTo(tipX - 0.5, (tipY + s1y) * 0.5 - scOff * 0.5, s1x, s1y)
            ctx.quadraticCurveTo(s1x, (s1y + s2y) * 0.5 - scOff * 0.4, s2x, s2y)
            ctx.quadraticCurveTo(s2x + 0.5, (s2y + s3y) * 0.5 - scOff * 0.3, s3x, s3y)
            ctx.quadraticCurveTo(s3x + 0.5, (s3y + endY) * 0.5, endX, endY)
            ctx.fillStyle = P.birdWing
            ctx.fill()
            strokeStyle(P.heroInk, 1.35)
            ctx.stroke()

            ctx.beginPath()
            ctx.moveTo(lerp(50.0, 46.0, k), lerp(48.0, 9.0, k))
            ctx.bezierCurveTo(
                lerp(53.0, 50.0, k),
                lerp(42.0, 11.5, k),
                lerp(55.5, 54.0, k),
                lerp(36.0, 15.0, k),
                lerp(57.0, 56.5, k),
                lerp(31.0, 19.0, k),
            )
            strokeStyle(P.heroInkFine, 0.95)
            ctx.stroke()
        } else {
            val flutter = sin(S.t * 36) * b.wingFlutter * 0.28
            ctx.save()
            ctx.translate(60.0, 29.0)
            ctx.rotate(-flutter)
            ctx.translate(-60.0, -29.0)
            ctx.beginPath()
            ctx.moveTo(61.5, 29.0)
            ctx.bezierCurveTo(54.0, 29.5, 45.5, 34.0, 41.0, 41.0)
            ctx.quadraticCurveTo(44.5, 43.2, 47.5, 41.2)
            ctx.quadraticCurveTo(51.0, 43.4, 54.0, 40.4)
            ctx.quadraticCurveTo(57.8, 41.6, 60.5, 37.5)
            ctx.fillStyle = P.birdWing
            ctx.fill()
            strokeStyle(P.heroInk, 1.3)
            ctx.stroke()

            ctx.beginPath()
            ctx.moveTo(45.5, 38.6)
            ctx.quadraticCurveTo(51.0, 35.5, 57.0, 33.2)
            strokeStyle(P.heroInkFine, 0.9)
            ctx.stroke()
            ctx.restore()
        }

        // 5. The head's expression, turned back a little in the perched
        //    posture so the head stays level
        ctx.save()
        ctx.translate(66.0, 26.0)
        ctx.rotate(if (flying) 0.0 else 0.16 + b.headTilt)
        ctx.translate(-66.0, -26.0)

        drawBeakAt(76.0, 26.0, b.beakOpen)

        val ex = 69.8 + (if (flying) 0.0 else b.gazeX * 1.1)
        val ey = 24.6 + (if (flying) 0.0 else b.gazeY * 0.9)
        if (b.blinkDur > 0) {
            ctx.beginPath()
            ctx.arc(ex, ey + 0.4, 1.9, 0.12 * PI, 0.88 * PI)
            strokeStyle(P.heroInk, 1.25)
            ctx.stroke()
        } else {
            ctx.beginPath()
            ctx.arc(ex, ey, 1.8, 0.0, PI * 2)
            ctx.fillStyle = P.heroInk
            ctx.fill()
            ctx.beginPath()
            ctx.arc(ex + 0.5, ey - 0.6, 0.52, 0.0, PI * 2)
            ctx.fillStyle = P.surface
            ctx.fill()
        }

        ctx.beginPath()
        ctx.ellipse(72.6, 33.4, 1.75, 1.4)
        ctx.fillStyle = P.plumePress
        ctx.fill()

        ctx.restore()
    }

    /* -------------------------------------------- drawing: chirp waveform & FX -- */

    private fun drawChirpBubble() {
        val cb = S.chirpBubble ?: return
        val u = clamp(cb.age / cb.dur, 0.0, 1.0)
        val pop = easeOutBack(clamp(u / 0.16, 0.0, 1.0))
        val fade = if (u > 0.72) 1 - smoothstep((u - 0.72) / 0.28) else 1.0
        val rise = u * 9

        val bx = clamp(cb.x, S.cam.actLeft + 26, S.cam.actRight - 26)
        val by = clamp(cb.y - rise, S.cam.visTop + 20, 178.0)

        ctx.save()
        ctx.globalAlpha = fade
        ctx.translate(bx, by)
        ctx.scale(pop, pop)

        val bw = 29.0
        val bh = 18.0
        val r = 7.0
        ctx.beginPath()
        ctx.moveTo(-bw * 0.5 + r, -bh * 0.5)
        ctx.lineTo(bw * 0.5 - r, -bh * 0.5)
        ctx.quadraticCurveTo(bw * 0.5, -bh * 0.5, bw * 0.5, -bh * 0.5 + r)
        ctx.lineTo(bw * 0.5, bh * 0.5 - r)
        ctx.quadraticCurveTo(bw * 0.5, bh * 0.5, bw * 0.5 - r, bh * 0.5)
        if (cb.dir < 0) {
            ctx.lineTo(7.0, bh * 0.5)
            ctx.lineTo(10.0, bh * 0.5 + 4.2)
            ctx.lineTo(3.0, bh * 0.5)
        } else {
            ctx.lineTo(-3.0, bh * 0.5)
            ctx.lineTo(-10.0, bh * 0.5 + 4.2)
            ctx.lineTo(-7.0, bh * 0.5)
        }
        ctx.lineTo(-bw * 0.5 + r, bh * 0.5)
        ctx.quadraticCurveTo(-bw * 0.5, bh * 0.5, -bw * 0.5, bh * 0.5 - r)
        ctx.lineTo(-bw * 0.5, -bh * 0.5 + r)
        ctx.quadraticCurveTo(-bw * 0.5, -bh * 0.5, -bw * 0.5 + r, -bh * 0.5)
        ctx.closePath()
        ctx.fillStyle = P.bubbleFill
        ctx.fill()
        strokeStyle(P.heroInk, 1.25)
        ctx.stroke()

        // Piquito's four waveform bars and the beak's dot, which dance
        val baseH = doubleArrayOf(4.2, 7.6, 10.2, 6.2)
        for (i in 0 until 4) {
            val wave = 0.55 + 0.45 * abs(sin(cb.age * 11 + i * 1.35 + cb.seed))
            val h = baseH[i] * wave
            val x = -8.5 + i * 4.4
            ctx.beginPath()
            ctx.moveTo(x, -h * 0.5)
            ctx.lineTo(x, h * 0.5)
            strokeStyle(P.heroInk, 1.9)
            ctx.stroke()
        }
        ctx.fillStyle = P.beak
        ctx.fillRect(8.1, -1.4, 2.8, 2.8)

        ctx.restore()
    }

    private fun drawParticles() {
        for (lf in S.leaves) {
            val alpha = if (lf.age > lf.dur - 0.8) clamp((lf.dur - lf.age) / 0.8, 0.0, 1.0) else 1.0
            ctx.save()
            ctx.globalAlpha = alpha
            drawLeaf(lf.x, lf.y, lf.rot, lf.size / 7.5)
            ctx.restore()
        }

        for (pl in S.pollen) {
            val alpha = clamp(1 - pl.age / pl.dur, 0.0, 1.0) * 0.85
            ctx.beginPath()
            ctx.arc(pl.x, pl.y, pl.r, 0.0, PI * 2)
            ctx.fillStyle = rgba(P.beak, alpha)
            ctx.fill()
        }

        for (rp in S.ripples) {
            val u = clamp(rp.age / rp.dur, 0.0, 1.0)
            val alpha = (1 - u) * 0.45
            ctx.beginPath()
            ctx.arc(rp.x, rp.y, 6 + easeOutCubic(u) * 20, 0.0, PI * 2)
            strokeStyle(rgba(P.inkMuted, alpha), 1.15)
            ctx.stroke()
        }
    }

    /* ---------------------------------------------------------------- render -- */

    /**
     * The scene on canvas, w by h pixels, its top left at the canvas's origin, framed for stage,
     * the stage's box within it where the canvas is larger (mascot.js's resize() sets S.frame from
     * the two boxes), or for the whole canvas.
     */
    fun draw(canvas: Canvas, w: Double, h: Double, stage: Box? = null) {
        if (w < 2 || h < 2) return

        S.frame = stage?.takeIf { it.w < w - 1 || it.h < h - 1 }
        computeCamera(w, h)

        ctx.canvas = canvas
        ctx.save()
        ctx.fillStyle = P.surface
        ctx.fillRect(0.0, 0.0, w, h)

        ctx.translate(S.cam.ox, S.cam.oy)
        ctx.scale(S.cam.scale, S.cam.scale)

        drawSkyElements()
        drawMeadow()
        drawTree()
        drawFlightTrail()
        drawFlowers()
        drawBirdhouse()
        drawBird()
        drawBug()
        drawParticles()
        drawChirpBubble()

        ctx.restore()
    }

    /* ------------------------------------------------------- shown and hidden -- */

    /** mascot.js's show(): the still frame under Remove animations */
    fun show() {
        if (calm) settleRestingScene()
    }

    /** mascot.js's hide(): home, for the next time */
    fun hide() = settleRestingScene()

    private fun settleRestingScene() {
        val b = S.bird
        val perch = PERCHES.getValue("perch")
        b.perch = "perch"
        b.x = perch.x
        b.y = perch.y
        b.facing = perch.facing
        b.pitch = 0.0
        b.hopY = 0.0
        b.squashX = 1.0
        b.squashY = 1.0
        b.beakOpen = 0.0
        b.state = "idle"
        b.stateAge = 0.0
        b.actionsDone = 1
        b.nextActionTimer = randRange(3.2, 4.8)
        b.flight = null
        b.hop = null
        b.queuedAction = null
        b.peekDepth = 0.0
        S.chirpBubble = null
        S.trails.clear()
        S.staticTrail = true
        S.bug.x = 212.0
        S.bug.y = 156.0
        S.bug.history.clear()
    }

    /* ----------------------------------------------------------- interaction -- */

    /** A tap at x, y in the stage's pixels: mascot.js's handleTap, its click. */
    fun tap(x: Double, y: Double) {
        handleTap((x - S.cam.ox) / S.cam.scale, (y - S.cam.oy) / S.cam.scale)
    }

    /**
     * Whether a finger's path, in the stage's pixels, is an L: from the tree's top down to the
     * ground, and along it to the flowers. It opens Select language (Languages), which a phone with
     * no keyboard has no other way to. A straight line across the garden is none, nor is a scroll,
     * which ends where it goes down.
     */
    fun drewL(path: List<Offset>): Boolean {
        if (path.size < 3) return false
        val p = path.map { Pt((it.x - S.cam.ox) / S.cam.scale, (it.y - S.cam.oy) / S.cam.scale) }
        val turn = p.indexOfFirst { it.y >= TREE.baseY - 30 }
        return turn > 0 &&
            p[0].y <= 130 &&
            p.take(turn).all { abs(it.x - TREE.x) <= 60 } &&
            p.drop(turn).all { it.y >= TREE.baseY - 45 } &&
            p.last().x >= FLOWERS[0].x - 30
    }

    /** TalkBack's double tap: the desktop's Enter */
    fun chirp() {
        if (calm) return
        chirpAsked()
        S.bird.introDone = true
    }

    private fun handleTap(worldX: Double, worldY: Double) {
        if (calm) return
        val b = S.bird
        b.introDone = true
        // Give the tap room to breathe before the next autonomous beat
        b.nextActionTimer = max(b.nextActionTimer, randRange(5.5, 8.5))
        spawnRipple(worldX, worldY)

        val birdDist = hypot(worldX - b.x, worldY - (b.y - 16))
        if (birdDist < 34 && b.state != "peek_in") {
            chirpAsked()
            return
        }

        if (hypot(worldX - S.bug.x, worldY - S.bug.y) < 24) {
            spookBug(worldX, worldY)
            return
        }

        if (
            worldX >= HOUSE.eaveLeft &&
                worldX <= HOUSE.eaveRight &&
                worldY >= HOUSE.roofPeakY - 6 &&
                worldY <= HOUSE.wallBottom + 10
        ) {
            S.houseVel += 4.2
            if (b.state == "peek_in") {
                b.stateAge = b.stateDur
            } else if (b.perch == "perch" && b.state == "idle") {
                startPeekHouse()
            } else if (b.state != "fly") {
                startFlightTo(if (worldY < HOUSE.wallTop) "roof" else "perch", forceLoop = true)
            }
            return
        }

        for (fl in FLOWERS) {
            val fx = fl.x + fl.lean
            val fy = fl.baseY - fl.height
            if (hypot(worldX - fx, worldY - fy) < 28) {
                fl.vel += 3.0
                spawnPollen(fx, fy, 4)
                S.bug.targetX = fx
                S.bug.targetY = fy - 12
                S.bug.holdTimer = 2.0
                if (b.state == "idle") startPeckFlower()
                return
            }
        }

        if (
            worldX >= TREE.x - 44 && worldX <= TREE.x + 58 && worldY >= 54 && worldY <= TREE.baseY
        ) {
            S.treeVel += 0.9
            spawnLeaves(3, TREE.x + 12, 92.0)
            if (b.state == "idle" && b.perch != "branch" && availablePerches().contains("branch")) {
                startFlightTo("branch", forceLoop = rand() < 0.5)
            }
            return
        }

        val skyY = 44 - S.cam.skyLift
        if (hypot(worldX - 196, worldY - skyY) < 28) {
            S.sunPulse = 1.0
            triggerBreeze()
            return
        }

        if (b.state == "idle" || b.state == "chirp") {
            val perches = availablePerches()
            var best = perches[0]
            var bestD = Double.POSITIVE_INFINITY
            for (k in perches) {
                val p = PERCHES.getValue(k)
                val d = hypot(p.x - worldX, p.y - worldY)
                if (d < bestD) {
                    bestD = d
                    best = k
                }
            }
            if (best == b.perch) chirpAsked() else startFlightTo(best, forceLoop = rand() < 0.55)
        }
    }

    /* ------------------------------------------------------- testing helpers -- */

    /** mascot.js's step(): the story moved on by seconds, in steps of stepDt */
    fun step(seconds: Double, stepDt: Double = 1.0 / 60) {
        var rem = seconds
        while (rem > 0) {
            val dt = min(stepDt, rem)
            update(dt)
            rem -= dt
        }
    }

    /**
     * mascot.js's getState(), with the bird's place and the random numbers' state besides, which
     * GardenTest holds to mascot.js's own
     */
    class State(
        val birdState: String,
        val perch: String,
        val t: Double,
        val x: Double,
        val y: Double,
        val rng: Int,
    )

    fun getState() = State(S.bird.state, S.bird.perch, S.t, S.bird.x, S.bird.y, rngState)

    fun treeX() = TREE.x

    /** Where a point of the garden is in the stage's pixels, for a test's finger. */
    fun at(x: Double, y: Double) =
        Offset((S.cam.ox + x * S.cam.scale).toFloat(), (S.cam.oy + y * S.cam.scale).toFloat())
}

/**
 * The part of a 2D canvas context mascot.js uses, on an android.graphics.Canvas, so that the
 * drawing above reads as mascot.js's: a path begun, built, then filled, stroked or clipped to, and
 * save() and restore() keeping the colours, the line's width, the alpha and the dashes as well as
 * the transform and the clip, as a context's do (a Canvas keeps only the transform and the clip).
 * Lines are always round at their ends and joins: mascot.js sets both round before every stroke.
 */
private class Ctx {
    lateinit var canvas: Canvas
    var fillStyle = 0
        set(v) {
            field = v
            fillShader = null
        }

    /** the fill's gradient, where it is one: assigning a fillStyle takes it away */
    var fillShader: Shader? = null
    var strokeStyle = 0
    var lineWidth = 1.0
    var globalAlpha = 1.0
    private var dash: DashPathEffect? = null

    private val path = Path()
    private val piece = Path()
    private val matrix = Matrix()
    private val oval = RectF()
    private val paint =
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
        }

    private class Saved(
        val fill: Int,
        val shader: Shader?,
        val stroke: Int,
        val width: Double,
        val alpha: Double,
        val dash: DashPathEffect?,
    )

    private val saved = ArrayList<Saved>()

    fun save() {
        canvas.save()
        saved.add(Saved(fillStyle, fillShader, strokeStyle, lineWidth, globalAlpha, dash))
    }

    fun restore() {
        canvas.restore()
        val s = saved.removeAt(saved.lastIndex)
        fillStyle = s.fill
        fillShader = s.shader
        strokeStyle = s.stroke
        lineWidth = s.width
        globalAlpha = s.alpha
        dash = s.dash
    }

    fun translate(x: Double, y: Double) = canvas.translate(x.toFloat(), y.toFloat())

    fun rotate(a: Double) = canvas.rotate(Math.toDegrees(a).toFloat())

    fun scale(x: Double, y: Double) = canvas.scale(x.toFloat(), y.toFloat())

    /** setLineDash([on, off]), and with nothing setLineDash([]) */
    fun setLineDash(vararg d: Float) {
        dash = if (d.isEmpty()) null else DashPathEffect(d, 0f)
    }

    fun beginPath() = path.reset()

    fun moveTo(x: Double, y: Double) = path.moveTo(x.toFloat(), y.toFloat())

    fun lineTo(x: Double, y: Double) = path.lineTo(x.toFloat(), y.toFloat())

    fun quadraticCurveTo(cx: Double, cy: Double, x: Double, y: Double) =
        path.quadTo(cx.toFloat(), cy.toFloat(), x.toFloat(), y.toFloat())

    fun bezierCurveTo(c1x: Double, c1y: Double, c2x: Double, c2y: Double, x: Double, y: Double) =
        path.cubicTo(
            c1x.toFloat(),
            c1y.toFloat(),
            c2x.toFloat(),
            c2y.toFloat(),
            x.toFloat(),
            y.toFloat(),
        )

    fun closePath() = path.close()

    /**
     * arc(), its angles as a context reduces them: a whole turn where the sweep is at least one,
     * else the way round from a0 to a1 in the direction asked. A line joins it to the path's last
     * point, as there. In pieces of at most half a turn, as Path.arcTo takes its sweep mod 360 and
     * would draw no whole circle.
     */
    fun arc(x: Double, y: Double, r: Double, a0: Double, a1: Double, ccw: Boolean = false) {
        val turn = 2 * PI
        val sweep =
            if (!ccw) (if (a1 - a0 >= turn) turn else (a1 - a0).mod(turn))
            else (if (a0 - a1 >= turn) -turn else -(a0 - a1).mod(turn))
        oval.set((x - r).toFloat(), (y - r).toFloat(), (x + r).toFloat(), (y + r).toFloat())
        val n = max(1, ceil(abs(sweep) / PI).toInt())
        for (i in 0 until n) {
            path.arcTo(
                oval,
                Math.toDegrees(a0 + sweep * i / n).toFloat(),
                Math.toDegrees(sweep / n).toFloat(),
                false,
            )
        }
    }

    /** ellipse(x, y, rx, ry, rotation, 0, 2π): mascot.js draws only whole ones, on a new path */
    fun ellipse(x: Double, y: Double, rx: Double, ry: Double, rotation: Double = 0.0) {
        oval.set(-rx.toFloat(), -ry.toFloat(), rx.toFloat(), ry.toFloat())
        piece.reset()
        piece.addOval(oval, Path.Direction.CW)
        matrix.setRotate(Math.toDegrees(rotation).toFloat())
        matrix.postTranslate(x.toFloat(), y.toFloat())
        path.addPath(piece, matrix)
    }

    fun rect(x: Double, y: Double, w: Double, h: Double) =
        path.addRect(
            x.toFloat(),
            y.toFloat(),
            (x + w).toFloat(),
            (y + h).toFloat(),
            Path.Direction.CW,
        )

    /** the colour at globalAlpha, which a context multiplies into each fill and stroke */
    private fun faded(c: Int) =
        if (globalAlpha >= 1) c
        else (floor((c ushr 24) * globalAlpha + 0.5).toInt() shl 24) or (c and 0xFFFFFF)

    private fun fillPaint(): Paint {
        paint.style = Paint.Style.FILL
        paint.pathEffect = null
        paint.shader = fillShader
        // a gradient's paint is opaque but for globalAlpha, which fades it
        paint.color = faded(if (fillShader != null) 0xFF000000.toInt() else fillStyle)
        return paint
    }

    fun fill() = canvas.drawPath(path, fillPaint())

    fun fillRect(x: Double, y: Double, w: Double, h: Double) =
        canvas.drawRect(
            x.toFloat(),
            y.toFloat(),
            (x + w).toFloat(),
            (y + h).toFloat(),
            fillPaint(),
        )

    fun stroke() {
        paint.style = Paint.Style.STROKE
        paint.shader = null
        paint.pathEffect = dash
        paint.color = faded(strokeStyle)
        paint.strokeWidth = lineWidth.toFloat()
        canvas.drawPath(path, paint)
    }

    fun clip() {
        canvas.clipPath(path)
    }
}
