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
 * that does not take the language with it; two shown, or down to the one picked. With the
 * Transcript switch, the desktop's rules (app.js, redoStyles and redoModels): offered for the whole
 * recording where a model for the language writes clean, every model either way but the one that
 * made the transcript in its own, Clean narrowing the list to those that write it, and the same
 * model the other way first. And the ranked list's JSON read as the core writes it, a language a
 * model lacks as null, and a transcript's way as its JSON says it.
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

    /** Cohere's write clean (Offer.clean); Parakeet's verbatim alone. */
    private val writes = { name: String -> name == "2b" || name == "nano" }

    @Test
    fun theSwitchIsForTheWholeRecordingAndALanguageAModelWritesCleanIn() {
        assertEquals(true, Redo.styles(all, true, writes))
        assertEquals(false, Redo.styles(all, false, writes))
        // Parakeet Ultra alone for the language: no switch
        assertEquals(false, Redo.styles(listOf(ultra, v2), true, writes))
    }

    @Test
    fun theSameWayLeavesOutTheModelThatMadeIt() =
        assertEquals(
            listOf("2b", "ultra"),
            Redo.models(all, "nano", true, false, false, writes).map { it.name },
        )

    @Test
    fun cleanFromVerbatimNarrowsTheListAndPutsTheSameModelFirst() =
        assertEquals(
            listOf("nano", "2b"),
            Redo.models(all, "nano", true, true, false, writes).map { it.name },
        )

    @Test
    fun verbatimFromCleanOffersEveryModelTheSameOneFirst() =
        assertEquals(
            listOf("nano", "2b", "ultra"),
            Redo.models(all, "nano", true, false, true, writes).map { it.name },
        )

    @Test
    fun cleanFromCleanLeavesOutTheModelThatMadeIt() =
        assertEquals(
            listOf("2b"),
            Redo.models(all, "nano", true, true, true, writes).map { it.name },
        )

    @Test
    fun aParakeetTranscriptCleanOffersCoheresAlone() =
        assertEquals(
            listOf("2b", "nano"),
            Redo.models(all, "ultra", true, true, false, writes).map { it.name },
        )

    @Test
    fun aTranscriptsWayIsItsMadesAskedStyle() {
        fun made(style: String) =
            JSONObject("""{"model": "nano", "made": {"asked": {"style": $style}}}""")
        assertEquals(true, writtenClean(made("\"clean\"")))
        assertEquals(false, writtenClean(made("null")))
        assertEquals(false, writtenClean(JSONObject("""{"model": "v2"}""")))
        val e =
            Earlier.parse(
                JSONArray(
                    """[{"model": "nano", "style": "clean", "finished": 1},
                    {"model": "nano", "style": null, "finished": 2}]"""
                )
            )
        assertEquals(listOf(true, false), e.map { it.clean })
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
