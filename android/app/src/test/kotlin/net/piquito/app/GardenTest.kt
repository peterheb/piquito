package net.piquito.app

import android.graphics.Bitmap
import android.graphics.Canvas
import java.io.File
import kotlin.math.abs
import net.piquito.app.ui.Dark
import net.piquito.app.ui.Garden
import net.piquito.app.ui.Light
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

/**
 * About's garden (Mascot.kt, Garden) against the desktop's (ui/mascot.js): each job of
 * src/test/resources/garden.json, which android/garden.js wrote by running mascot.js in Chromium,
 * run again here, a seed, a stage's size (and for some a canvas larger than the stage, as About
 * lays the stage beside the words), its taps and its steps, and the story held to mascot.js's at
 * each of its states: the bird's state and perch, the time, the bird's place, and the random
 * numbers' state, which is the same only where every number was drawn in mascot.js's order. Each
 * job's last frame goes to build/shots/garden-<job>.png, Robolectric's native graphics, to set
 * beside android/garden.js's (the same names).
 *
 * ./gradlew testDebugUnitTest --tests net.piquito.app.GardenTest
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class GardenTest {
    @Test
    fun followsMascotJs() {
        val jobs = JSONArray(String(javaClass.getResourceAsStream("/garden.json")!!.readBytes()))
        val dir = File("build/shots").apply { mkdirs() }
        var checked = 0
        for (j in 0 until jobs.length()) {
            val job = jobs.getJSONObject(j)
            val name = job.getString("name")
            val w = job.getInt("w")
            val h = job.getInt("h")
            val stage =
                job.optJSONObject("stage")?.let {
                    Garden.Box(
                        it.getDouble("x"),
                        it.getDouble("y"),
                        it.getDouble("w"),
                        it.getDouble("h"),
                    )
                }
            val garden = Garden(job.getInt("seed"))
            garden.palette(if (job.optBoolean("dark")) Dark else Light)
            val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bitmap)
            // a first frame, which sets the camera for the stage, as
            // garden.js's step(0) does; a frame changes nothing else, so
            // there is no other until the last
            garden.draw(canvas, w.toDouble(), h.toDouble(), stage)
            val ops = job.getJSONArray("ops")
            val states = job.getJSONArray("states")
            var s = 0
            for (o in 0 until ops.length()) {
                val op = ops.getJSONArray(o)
                when (op.getString(0)) {
                    "step" -> garden.step(op.getDouble(1))
                    "tap" -> garden.tap(op.getDouble(1), op.getDouble(2))
                    "calm" -> {
                        garden.calm = true
                        garden.show()
                    }
                    "state" -> {
                        val want = states.getJSONObject(s++)
                        val got = garden.getState()
                        val at = "$name, state $s"
                        assertEquals(at, want.getString("birdState"), got.birdState)
                        assertEquals(at, want.getString("perch"), got.perch)
                        assertEquals(at, want.getDouble("t"), got.t, 1e-9)
                        // within a millionth of a scene unit: the JVM's sin
                        // and V8's may differ in their last bit
                        assertTrue("$at: x ${got.x}", abs(want.getDouble("x") - got.x) < 1e-6)
                        assertTrue("$at: y ${got.y}", abs(want.getDouble("y") - got.y) < 1e-6)
                        assertEquals(at, want.getLong("rng"), got.rng.toLong() and 0xFFFFFFFFL)
                        checked++
                    }
                }
            }
            assertEquals(name, states.length(), s)
            garden.draw(canvas, w.toDouble(), h.toDouble(), stage)
            File(dir, "garden-$name.png").outputStream().use {
                bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)
            }
        }
        assertTrue(checked > 400)
    }

    /**
     * An L from the tree's top down to the ground and along it to the flowers, and nothing else.
     */
    @Test
    fun drawsAnL() {
        for ((w, h) in listOf(411.0 to 440.0, 360.0 to 300.0, 700.0 to 500.0, 330.0 to 160.0)) {
            val garden = Garden(7)
            garden.palette(Light)
            val bitmap = Bitmap.createBitmap(w.toInt(), h.toInt(), Bitmap.Config.ARGB_8888)
            garden.draw(Canvas(bitmap), w, h, null)
            fun path(vararg corners: Pair<Double, Double>) =
                corners
                    .toList()
                    .zipWithNext { a, b ->
                        (0..20).map {
                            val t = it / 20.0
                            garden.at(
                                a.first + (b.first - a.first) * t,
                                a.second + (b.second - a.second) * t,
                            )
                        }
                    }
                    .flatten()
            // the tree's middle, which a narrow stage moves
            val x = garden.treeX()
            val top = 70.0
            val at = "$w x $h"
            assertTrue("an L, $at", garden.drewL(path(x to top, x to 212.0, 200.0 to 212.0)))
            assertTrue(
                "a loose one",
                garden.drewL(path(x + 25 to 95.0, x - 15 to 222.0, 230.0 to 200.0)),
            )
            assertTrue("no scroll", !garden.drewL(path(x to top, x to 212.0)))
            assertTrue("no diagonal", !garden.drewL(path(x to top, 200.0 to 212.0)))
            assertTrue("no L backwards", !garden.drewL(path(200.0 to 212.0, x to 212.0, x to top)))
            assertTrue(
                "not from the ground",
                !garden.drewL(path(x to 190.0, x to 212.0, 200.0 to 212.0)),
            )
            assertTrue(
                "not at the house",
                !garden.drewL(path(320.0 to top, 320.0 to 212.0, 380.0 to 212.0)),
            )
            assertTrue("not back up", !garden.drewL(path(x to top, x to 212.0, 200.0 to 100.0)))
            assertTrue("no tap", !garden.drewL(listOf(garden.at(x, top), garden.at(x, top))))
        }
    }
}
