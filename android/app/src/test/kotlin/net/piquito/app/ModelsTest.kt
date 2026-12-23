package net.piquito.app

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * Which model is in use once Manage models deletes the one that was (Models.next): another
 * downloaded, the catalog model an own file stood in for first, and none once none is here. And the
 * core's view of a model as Kotlin reads it (Models.offer, editions.rs View): what runs, the offer,
 * a refusal with nothing left to run, and the whole file among its files. Which edition fits which
 * chip is the core's, and its tests' (editions.rs).
 */
@RunWith(RobolectricTestRunner::class)
class ModelsTest {
    private fun offer(name: String, have: Boolean) =
        Offer(
            name,
            name,
            listOf("en"),
            "",
            "cpu",
            if (have) Runs("cpu", File("$name.pkf"), null) else null,
            null,
            null,
            1,
            emptyList(),
            Part(File("$name.pkf"), 1, ""),
            taken = 0,
        )

    @Test
    fun theModelInUseGivesWayToAnother() =
        assertEquals(
            "v3",
            Models.next(listOf(offer("v2", true), offer("v3", true)), "v2", "v2")?.name,
        )

    @Test
    fun theLastLeavesNone() =
        assertNull(Models.next(listOf(offer("v2", true), offer("v3", false)), "v2", "v2"))

    @Test
    fun anOwnFileGivesWayToTheModelItStoodFor() =
        assertEquals(
            "v3",
            Models.next(listOf(offer("v2", true), offer("v3", true)), "v3", null)?.name,
        )

    @Test
    fun anOwnFileWhoseModelIsGoneGivesWayToAny() =
        assertEquals(
            "v2",
            Models.next(listOf(offer("v2", true), offer("v3", false)), "v3", null)?.name,
        )

    @Test
    fun anOwnFileAloneLeavesNone() =
        assertNull(Models.next(listOf(offer("v2", false), offer("v3", false)), "v2", null))

    private val dir = File("/models")

    /**
     * The English model as the core's view gives it (editions.rs, View, through Engine.catalog):
     * its CPU's edition and the S24's, with what runs, why the NPU refused and the offer.
     */
    private fun view(runs: String?, refused: String?, offer: String?) =
        Models.offer(
            dir,
            JSONObject(
                """
                {"name": "parakeet-tdt-0.6b-v2", "key": "english", "label": "Parakeet v2",
                 "about": "", "languages": ["en"], "accuracy": "",
                 "editions": [
                   {"id": "cpu", "runtime": {"kind": "cpu"},
                    "model": {"file": "v2.pkf", "bytes": 624480196, "sha256": "8bfa"},
                    "encoder": null},
                   {"id": "qnn-sm8650",
                    "runtime": {"kind": "qnn", "chip": "57,75,8,1,0", "systems": ["android"]},
                    "model": {"file": "v2-slim.pkf", "bytes": 12115524, "sha256": "a1"},
                    "encoder": {"file": "v2-sm8650.qnn", "bytes": 714506856, "sha256": "40a5"}}
                 ],
                 "chosen": "qnn-sm8650", "runs": ${runs ?: "null"},
                 "refused": ${refused?.let { "\"$it\"" } ?: "null"},
                 "offer": ${offer ?: "null"}, "bytes": 726622380}
                """
            ),
        )

    @Test
    fun theNpusEditionRunsFromTheSlimFileWithItsGraph() {
        val o =
            view(
                """{"edition": "qnn-sm8650", "model": "/models/v2-slim.pkf",
                    "encoder": "/models/v2-sm8650.qnn"}""",
                null,
                null,
            )
        assertTrue(o.have)
        assertEquals("v2-slim.pkf", o.runs?.model?.name)
        assertEquals("v2-sm8650.qnn", o.runs?.graph?.name)
        assertTrue(o.runs!!.npu)
        assertEquals(0L, o.faster)
        assertEquals(0L, o.update)
    }

    @Test
    fun theCpusEditionRunsWithNoGraph() {
        val o =
            view(
                """{"edition": "cpu", "model": "/models/v2.pkf", "encoder": null}""",
                null,
                """{"kind": "faster", "bytes": 726622380, "kept": 0,
                    "files": ["v2-slim.pkf", "v2-sm8650.qnn"]}""",
            )
        assertNull(o.runs?.graph)
        assertFalse(o.runs!!.npu)
        assertEquals(726_622_380L, o.faster)
        assertEquals(listOf("v2-slim.pkf", "v2-sm8650.qnn"), o.get?.files)
    }

    @Test
    fun anUpdateIsItsOwnOffer() {
        val o =
            view(
                """{"edition": "qnn-sm8650", "model": "/models/v2-slim.pkf",
                    "encoder": "/models/v2-sm8650.qnn"}""",
                null,
                """{"kind": "update", "bytes": 714506856, "kept": 1000,
                    "files": ["v2-sm8650.qnn"]}""",
            )
        assertEquals(714_506_856L, o.update)
        assertEquals(0L, o.faster)
        assertEquals(0L, o.partial)
        assertEquals(1000L, o.get?.kept)
    }

    @Test
    fun aRefusalWithNothingLeftToRunSaysWhy() {
        val o =
            view(
                null,
                "graphExecute 6033",
                """{"kind": "download", "bytes": 624480196, "kept": 0, "files": ["v2.pkf"]}""",
            )
        assertFalse(o.have)
        assertEquals("graphExecute 6033", o.refused)
        assertEquals(624_480_196L, o.bytes)
    }

    @Test
    fun aModelNeverDownloadedHasNoRefusal() {
        val o =
            view(
                null,
                null,
                """{"kind": "download", "bytes": 726622380, "kept": 5,
                    "files": ["v2-slim.pkf", "v2-sm8650.qnn"]}""",
            )
        assertNull(o.refused)
        assertEquals(726_622_380L, o.bytes)
        assertEquals(5L, o.partial)
    }

    @Test
    fun itsFilesAreEveryEditionsAndTheWholeOneIsTheCpus() {
        val o = view(null, null, null)
        assertEquals(listOf("v2.pkf", "v2-slim.pkf", "v2-sm8650.qnn"), o.files.map { it.name })
        assertEquals(File(dir, "v2.pkf"), o.whole.file)
        assertEquals("8bfa", o.whole.sha256)
    }

    @Test
    fun theModelsBesideOneAndAModelRecommendedBesideAreRead() {
        val none = view(null, null, null)
        assertEquals(emptyList<Beside>(), none.beside)
        val o =
            Models.offer(
                dir,
                JSONObject(
                    """
                    {"name": "$NANO", "key": "cohere-nano", "languages": ["en", "ja"],
                     "accuracy": "", "chosen": "cpu", "runs": null, "refused": null, "offer": null,
                     "bytes": 479008068,
                     "editions": [
                       {"id": "cpu", "runtime": {"kind": "cpu"},
                        "model": {"file": "nano.pkf", "bytes": 479008068, "sha256": "a"},
                        "encoder": null}],
                     "beside": [{"language": "ja", "name": "$HAAS", "here": true}]}
                    """
                ),
            )
        assertEquals(listOf("ja" to HAAS), o.beside.map { it.language to it.name })
        assertTrue(o.beside[0].here)
        val row = { beside: String, dots: String ->
            Ranked.of(
                JSONObject(
                    """{"name": "$HAAS", "recommended": false, "why": null, "beside": $beside,
                        "dots": $dots, "only": [], "bolts": 3, "bytes": 626432004}"""
                )
            )
        }
        assertEquals("ja", row("\"ja\"", """[["en", null], ["ja", 5]]""").beside)
        assertNull(row("null", """[["ja", 5]]""").beside)
        // one that takes none of the languages is left out of the lists
        assertTrue(row("null", """[["en", null], ["ja", 5]]""").takes)
        assertFalse(row("null", """[["en", null]]""").takes)
    }

    private fun use(offers: List<Offer>, name: String) =
        offers.first { it.name == name }.let { Models.Use(it.whole.file, null, it) }

    /**
     * Which languages a run hands on (Engine.transcribe's others): those of the models beside the
     * one in use that are here, and none where the person chose this run's model or said its
     * language, or uses a file of their own.
     */
    @Test
    fun aRunHandsOnTheLanguagesOfTheModelsBesideTheOneInUse() {
        val offers = pairOffers(NANO, TWO_B, ULTRA, HAAS)
        val said = { u: Models.Use?, chosen: String?, told: String ->
            others(u, chosen, told).joinToString(",") { it.language }
        }
        assertEquals("ja", said(use(offers, NANO), null, ""))
        assertEquals("ja", said(use(offers, TWO_B), null, ""))
        assertEquals(HAAS, others(use(offers, NANO), null, "").single().name)
        assertEquals("", said(use(offers, NANO), NANO, ""))
        assertEquals("", said(use(offers, NANO), null, "en"))
        assertEquals("", said(use(offers, ULTRA), null, ""))
        assertEquals("", said(use(offers, HAAS), null, ""))
        assertEquals("", said(Models.Use(File("my.pkf"), null, null), null, ""))
        assertEquals("", said(null, null, ""))
        // Haas not here takes nothing yet
        assertEquals("", said(use(pairOffers(NANO), NANO), null, ""))
        // nor where nano is for every recording
        val alone = use(offers, NANO).let { Models.Use(it.file, null, it.offer, alone = true) }
        assertEquals("", said(alone, null, ""))
        // which a download of Haas ends, being for Automatic
        assertEquals(listOf("ja"), languagesFrom(alone, HAAS))
    }

    /**
     * Automatic is offered where models here divide the languages, whichever is in use, with the
     * general one in use, or the catalog's first where that in use is none of them.
     */
    @Test
    fun automaticIsWhereModelsHereDivideTheLanguages() {
        val of = { model: String?, here: List<String> ->
            automatic(pairOffers(*here.toTypedArray()), model)?.let { a ->
                a.general.name to a.its.map { it.name }
            }
        }
        val all = listOf(NANO, TWO_B, ULTRA, HAAS)
        assertEquals(NANO to listOf(HAAS), of(NANO, all))
        assertEquals(TWO_B to listOf(HAAS), of(TWO_B, all))
        assertEquals(NANO to listOf(HAAS), of(HAAS, all))
        assertEquals(NANO to listOf(HAAS), of(ULTRA, all))
        assertEquals(NANO to listOf(HAAS), of(null, all))
        assertNull(of(NANO, listOf(NANO, TWO_B)))
        assertNull(of(HAAS, listOf(ULTRA, HAAS)))
        assertNull(of(NANO, listOf(HAAS)))
    }

    @Test
    fun anAnswerThatHandsTheRecordingOnIsToldFromATranscript() {
        assertEquals("ja", otherIn("""{"other":"ja"}"""))
        assertNull(otherIn("""{"duration":1.0,"complete":true,"model":"other","segments":[]}"""))
    }

    /**
     * Haas added while nano or the 2B is in use leaves it in use; any other model takes its place.
     */
    @Test
    fun aModelBesideTheOneInUseLeavesItInUse() {
        val offers = pairOffers(NANO, TWO_B, ULTRA)
        assertEquals(listOf("ja"), languagesFrom(use(offers, NANO), HAAS))
        assertEquals(listOf("ja"), languagesFrom(use(offers, TWO_B), HAAS))
        assertEquals(emptyList<String>(), languagesFrom(use(offers, NANO), GIGAAM))
        assertEquals(emptyList<String>(), languagesFrom(use(offers, ULTRA), HAAS))
        assertEquals(
            emptyList<String>(),
            languagesFrom(Models.Use(File("my.pkf"), null, null), HAAS),
        )
        assertEquals(emptyList<String>(), languagesFrom(null, HAAS))
    }
}
