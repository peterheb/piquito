package net.piquito.app

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * Transcribe again's models for a language (Redo), from the list the core ranks (editions.rs,
 * ranked; its own tests hold the order): the model that made the transcript left out, and a model
 * that does not take the language with it; two shown, or down to the one picked. And the ranked
 * list's JSON read as the core writes it, a language a model lacks as null.
 */
@RunWith(RobolectricTestRunner::class)
class RedoTest {
    private fun ranked(name: String, n: Int?, recommended: Boolean = false) =
        Ranked(name, recommended, null, listOf("el" to n), 1000, false)

    private val big = ranked("2b", 5, recommended = true)
    private val ultra = ranked("ultra", 4)
    private val nano = ranked("nano", 3)
    private val v2 = ranked("v2", null)
    private val all = listOf(big, ultra, nano, v2)

    @Test
    fun theCoresOrderWithoutTheOneThatMadeItNorOneThatLacksTheLanguage() =
        assertEquals(listOf("2b", "ultra"), Redo.models(all, "nano").map { it.name })

    @Test
    fun aModelWithoutARateStays() {
        val norate = ranked("norate", 0)
        assertEquals(
            listOf("2b", "norate"),
            Redo.models(listOf(big, norate, v2), "").map { it.name },
        )
    }

    @Test
    fun twoShownOrDownToThePick() {
        val m = Redo.models(all, "")
        assertEquals(2, Redo.shown(m, "2b", false).size)
        assertEquals(3, Redo.shown(m, "nano", false).size)
        assertEquals(3, Redo.shown(m, "2b", true).size)
    }

    @Test
    fun theRankedListReadsAsTheCoreWritesIt() {
        val r =
            Ranked.of(
                JSONObject(
                    """{"name":"CohereLabs/cohere-transcribe-2.0","recommended":true,
                    "larger_for":"zh","dots":[["en",5],["zh",5],["el",null]],
                    "bytes":2053000000,"slow":false}"""
                )
            )
        assertEquals("zh", r.largerFor)
        assertEquals(listOf("el"), r.lacks)
        assertEquals(5, r.dots[1].second)
        assertEquals(true, r.recommended)
        val none =
            Ranked.of(
                JSONObject(
                    """{"name":"nvidia/parakeet-tdt-0.6b-v2","recommended":false,
                    "larger_for":null,"dots":[["en",0]],"bytes":559000000,"slow":true}"""
                )
            )
        assertEquals(null, none.largerFor)
        assertEquals(0, none.dots[0].second)
        assertEquals(true, none.slow)
    }

    @Test
    fun aMarkSaysItsUnheardSpeechOrItsLength() {
        val a =
            JSONArray(
                """[{"start":200,"end":290,"unheard":72,"kinds":["gap","sparse"]},
                {"start":400,"end":430,"unheard":0,"kinds":["loop"]}]"""
            )
        val m = Mark.parse(a)
        assertEquals("gap", m[0].kind)
        assertEquals(72.0, m[0].length, 0.0)
        assertEquals("loop", m[1].kind)
        assertEquals(30.0, m[1].length, 0.0)
    }
}
