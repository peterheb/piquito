package net.piquito.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp

/**
 * The budgie in flight (design/README.md, Imagery): piquito.net's line drawing of the bird on a
 * dashed trail with a loop (its components/Flight.astro, "loop"; the desktop's .pk-empty-bird), in
 * the recent list's place while the list is empty. Drawn on the site's 520 x 200 box in the theme's
 * inks, its body and wing plume 38% and 12% into the ground as the site mixes them, and fitted into
 * its own box at the most share of its width and max wide, in the box's middle. It never moves, and
 * TalkBack passes over it.
 */
@Composable
fun EmptyBird(modifier: Modifier, max: Dp, share: Float = 1f) {
    val p = pk
    val body = mix(p.ground, p.plume, 0.38f)
    val wing = mix(p.ground, p.plume, 0.12f)
    Canvas(modifier) {
        val k = minOf(max.toPx() / 520f, share * size.width / 520f, size.height / 200f)
        if (k <= 0f) return@Canvas
        val line = Stroke(1.3f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val fine = Stroke(0.9f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        val thin = Stroke(1.1f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        withTransform({
            translate((size.width - 520f * k) / 2, (size.height - 200f * k) / 2)
            scale(k, k, Offset.Zero)
        }) {
            drawPath(
                Bird.trail,
                p.inkMuted,
                alpha = 0.6f,
                style =
                    Stroke(
                        1.5f,
                        cap = StrokeCap.Round,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(5f, 7f)),
                    ),
            )
            withTransform({
                translate(356f, 24f)
                scale(1.35f, 1.35f, Offset.Zero)
            }) {
                drawPath(Bird.tail, body)
                drawPath(Bird.tail, p.ink, style = line)
                drawPath(Bird.tailLine, p.ink, alpha = 0.55f, style = fine)
                drawPath(Bird.body, body)
                drawPath(Bird.body, p.ink, style = line)
                drawPath(Bird.wing, wing)
                drawPath(Bird.wing, p.ink, style = line)
                drawPath(Bird.wingLine, p.ink, alpha = 0.55f, style = fine)
                drawPath(Bird.beak, p.beak)
                drawPath(Bird.beak, p.ink, style = thin)
                drawPath(Bird.feet, p.ink, style = thin)
                drawCircle(p.ink, 1.75f, Offset(69.8f, 24.6f))
                drawCircle(p.ground, 0.5f, Offset(70.3f, 24f))
                drawOval(p.plumePress, Offset(72.6f - 1.7f, 33.4f - 1.4f), Size(3.4f, 2.8f))
            }
        }
    }
}

/** The drawing's paths, as the site's SVG writes them. */
private object Bird {
    private fun path(d: String): Path = PathParser().parsePathString(d).toPath()

    val trail =
        path(
            "M4 168 C70 172 130 160 175 132 C215 107 236 62 210 46 C186 32 152 54 166 86 " +
                "C180 116 232 124 282 113 C306.4 112.5 336.3 109.5 362.1 98.5"
        )
    val tail = path("M39 40 L12 50.5 C12.5 53 14.5 54.5 17 54 L40 45 Z")
    val tailLine = path("M38.5 42.8 L15 52.2")
    val body =
        path(
            "M76 27 C76 20.5 71.5 16 66 16 C60.5 16 56.5 19.5 56 24.5 C50 27 43 32 37.5 38 " +
                "C36 41 37 44 40 45.5 C48 50.5 62 50.5 69 43.5 C74 39 76 33.5 76 27 Z"
        )
    val wing =
        path(
            "M61.5 25 C58.5 16 51 8.5 40.5 4.5 Q40 9.5 44 11.5 Q44 16.5 48 18 Q48.5 22.5 52 24 " +
                "Q52.5 27.5 55 29.5"
        )
    val wingLine = path("M46 9 C50 11.5 54 15 56.5 19")
    val beak = path("M76 26 C80 26 81.6 29 80.2 32.6 C79.2 31.6 77.6 31 76.2 31.4")
    val feet = path("M55.5 49 L53.5 52.6 M60 49.4 L59 53")
}
