package net.piquito.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import java.io.File
import net.piquito.app.ui.Manage
import net.piquito.app.ui.ManageActions
import net.piquito.app.ui.PiquitoTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Manage models' one list (the 1.0 review's): the models here as choices, the one in use chosen;
 * each row's menu with its Details and its Delete…, which asks first; the model in use's Delete
 * waiting while a transcription runs, and a question put away when a transcription begins; the
 * speaker models counted in the total, in the size the cards give; Add a model. Each model's update
 * on its own row, Update all over the list where two or more have one, and the job of them
 * (PKT-69): one asked while another goes waits, a job of two or more one figure with Stop over the
 * list and none on the row under way, a job of one Stop on its row, one stopped Try again.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w840dp-h900dp-xhdpi")
class ManageTest {
    @get:Rule val compose = createComposeRule()

    private fun offer(name: String, key: String, have: Boolean, update: Long = 0): Offer {
        val bytes = if (have) 624_480_196L else 0
        return Offer(
            name,
            key,
            listOf("en"),
            "",
            "cpu",
            if (have) Runs("cpu", File("$name.pkf"), null) else null,
            null,
            when {
                !have -> Get(Get.DOWNLOAD, 624_480_196, 0, listOf("$name.pkf"))
                update > 0 -> Get(Get.UPDATE, update, 0, listOf("$name.pkf"))
                else -> null
            },
            624_480_196,
            listOf(File("$name.pkf")),
            Part(File("$name.pkf"), 624_480_196, ""),
            taken = bytes,
        )
    }

    private val both = listOf(offer("v2", "english", true), offer("v3", "multilingual", true))

    /** Whether a transcription runs, which a test may change while Manage models is up. */
    private var transcribing by mutableStateOf(false)

    private var adding = 0

    /** What the job's buttons asked for, in order: "update v3", "all", "stop", "retry". */
    private val asked = mutableListOf<String>()

    private fun show(
        offers: List<Offer>,
        running: Boolean = false,
        speakers: Speakers.Offer? = null,
        held: Boolean = false,
        download: Download? = null,
        job: Queue = Queue(),
        retired: Offer? = null,
    ) {
        transcribing = running
        compose.setContent {
            PiquitoTheme {
                Manage(
                    offers,
                    "v2",
                    null,
                    download,
                    transcribing,
                    null,
                    speakers,
                    held,
                    0,
                    null,
                    compact = false,
                    ManageActions(
                        {},
                        {},
                        {},
                        {},
                        stop = { asked += "stop" },
                        faster = { asked += "update ${it.name}" },
                        use = {},
                        add = { adding++ },
                        close = {},
                        updateAll = { asked += "all" },
                        retry = { asked += "retry" },
                    ),
                    retired = retired,
                    rank = { langs ->
                        offers.map {
                            Ranked(
                                it.name,
                                false,
                                null,
                                langs.map { l -> l to 5 },
                                emptyList(),
                                2,
                                it.bytes,
                            )
                        }
                    },
                    job = job,
                )
            }
        }
        compose.waitForIdle()
    }

    private fun menu(model: String) {
        compose.onNodeWithContentDescription("More for $model").performClick()
        compose.waitForIdle()
    }

    @Test
    fun theModelInUseIsTheOneChosen() {
        show(both)
        compose
            .onNode(hasText("Parakeet TDT 0.6B v2", substring = true) and isSelectable())
            .assertIsSelected()
        compose.onAllNodesWithText("Delete").assertCountEquals(0)
    }

    @Test
    fun aRowsDeleteIsInItsMenuAndAsksFirst() {
        show(both)
        menu("Parakeet Ultra")
        compose.onNodeWithText("Details").assertExists()
        compose.onNodeWithText("Delete…").performClick()
        compose.onNodeWithText("Cancel").assertExists()
        compose.onNodeWithText("Cancel").performClick()
        compose.waitForIdle()
        compose.onAllNodesWithText("Cancel").assertCountEquals(0)
    }

    @Test
    fun whileATranscriptionRunsTheModelInUsesDeleteWaits() {
        show(both, running = true)
        menu("Parakeet TDT 0.6B v2")
        compose.onNodeWithText("Delete…").assertIsNotEnabled()
    }

    @Test
    fun aTranscriptionThatDimsItsDeletePutsItsQuestionAway() {
        show(both)
        menu("Parakeet TDT 0.6B v2")
        compose.onNodeWithText("Delete…").performClick()
        compose.onNodeWithText("Cancel").assertExists()
        transcribing = true
        compose.waitForIdle()
        compose.onAllNodesWithText("Cancel").assertCountEquals(0)
    }

    private fun speakerModel(have: Boolean, kept: Long = 0) =
        Speakers.Offer(
            "nemotron-3-diarization",
            "OpenMDW-1.1",
            "nemotron-3-diarization.pkf",
            100_498_048,
            kept,
            have,
        )

    @Test
    fun theSpeakerModelCountsInTheTotal() {
        show(both, speakers = speakerModel(true))
        compose.onNodeWithText("Speaker models").assertExists()
        compose.onNodeWithText("Downloaded · 100 MB").assertExists()
        // the two models' 1,248,960,392 bytes and the speaker model's 100,498,048
        compose.onNodeWithText("1.3 GB used", substring = true).assertExists()
    }

    @Test
    fun whatADownloadOfTheSpeakerModelKeptCountsToo() {
        show(both, speakers = speakerModel(false, kept = 31_457_280))
        compose.onNodeWithText("Paused download · 31 MB of 100 MB").assertExists()
        compose.onNodeWithText("1.3 GB used", substring = true).assertExists()
    }

    @Test
    fun whileTheSpeakerModelIsInUseItsDeleteWaits() {
        show(both, speakers = speakerModel(true), held = true)
        menu("Speaker models")
        compose.onNodeWithText("Delete…").assertIsNotEnabled()
    }

    @Test
    fun addAModelOpensItsPage() {
        show(both)
        compose.onNodeWithText("Add a model…").performClick()
        assertEquals(1, adding)
    }

    // nano, 2B and Ultra's updates after 1.0.0, as the test's two models: 479 MB and 648 MB
    private val updates =
        listOf(
            offer("v2", "english", true, update = 479_008_068),
            offer("v3", "multilingual", true, update = 648_000_000),
        )

    private fun item(o: Offer) = Queue.Item(o.name, "[\"${o.name}.pkf\"]", o.update)

    private fun downloading(name: String, got: Long, total: Long, step: String = "downloading") =
        Download(name, step, got, total, 10e6, "", null, retry = false, trying = false)

    @Test
    fun eachUpdateIsOnItsModelsRowAndUpdateAllOverTheList() {
        show(updates)
        compose.onNodeWithText("A newer version is available\u00a0· 479\u00a0MB").assertExists()
        compose.onNodeWithText("A newer version is available\u00a0· 648\u00a0MB").assertExists()
        compose.onAllNodesWithText("Update").assertCountEquals(2)
        // 479,008,068 and 648,000,000 bytes
        compose.onNodeWithText("2 models have newer versions\u00a0· 1.1\u00a0GB").assertExists()
        compose.onNodeWithText("Update all").performClick()
        compose.onAllNodesWithText("Update").onFirst().performClick()
        assertEquals(listOf("all", "update v2"), asked)
    }

    @Test
    fun oneUpdateHasNoUpdateAll() {
        show(listOf(updates[0], offer("v3", "multilingual", true)))
        compose.onNodeWithText("A newer version is available\u00a0· 479\u00a0MB").assertExists()
        compose.onAllNodesWithText("Update all").assertCountEquals(0)
    }

    @Test
    fun aJobOfOneHasStopOnItsRow() {
        show(
            updates,
            download = downloading("v2", 382_000_000, 479_008_068),
            job = Queue().with(item(updates[0])),
        )
        compose.onNodeWithText("Updating\u00a0· 382 of 479\u00a0MB").assertExists()
        compose.onNodeWithText("Stop").performClick()
        assertEquals(listOf("stop"), asked)
        // the other's Update stays, to join the job, and Update all, which joins the rest to it
        compose.onNodeWithText("Update").assertExists()
        compose.onNodeWithText("Update all").performClick()
        assertEquals(listOf("stop", "all"), asked)
    }

    @Test
    fun aJobOfTwoIsOneFigureAndTheSecondWaits() {
        show(
            updates,
            download = downloading("v2", 382_000_000, 479_008_068),
            job = Queue().with(item(updates[0])).with(item(updates[1])),
        )
        compose.onNodeWithText("Updating\u00a0· 382 of 479\u00a0MB").assertExists()
        compose.onNodeWithText("Waiting\u00a0· 648\u00a0MB").assertExists()
        // 382 MB of 1,127 MB at 10 MB/s: 745 MB, 75 s
        compose
            .onNodeWithText(
                "Updating 2 models\u00a0· 0.4\u00a0GB of 1.1\u00a0GB\u00a0· about\u00a01\u00a0min\u00a0left"
            )
            .assertExists()
        // one Stop, the bar's, which ends the job
        compose.onAllNodesWithText("Stop").assertCountEquals(1)
        compose.onNodeWithText("Stop").performClick()
        assertEquals(listOf("stop"), asked)
    }

    @Test
    fun theFirstDoneTheJobCountsItStill() {
        // the catalog offers the first at 0 once it is here; the job keeps its 479 MB
        show(
            listOf(offer("v2", "english", true), updates[1]),
            download = downloading("v3", 100_000_000, 648_000_000),
            job = Queue().with(item(updates[0])).with(item(updates[1])).done("v2"),
        )
        compose.onNodeWithText("Updating\u00a0· 100 of 648\u00a0MB").assertExists()
        compose
            .onNodeWithText("Updating 2 models\u00a0· 0.6\u00a0GB of 1.1\u00a0GB", substring = true)
            .assertExists()
    }

    @Test
    fun aJobStoppedSaysWhereWithTryAgain() {
        show(
            updates,
            download = downloading("v2", 382_000_000, 479_008_068, step = "failed"),
            job = Queue().with(item(updates[0])).with(item(updates[1])),
        )
        compose.onNodeWithText("Stopped at 0.4\u00a0GB of 1.1\u00a0GB").assertExists()
        compose.onNodeWithText("Stopped at 382 of 479\u00a0MB").assertExists()
        // the bar's Try again, the job's one: the row says where, with none
        compose.onAllNodesWithText("Try again").assertCountEquals(1)
        compose.onNodeWithText("Try again").performClick()
        assertEquals(listOf("retry"), asked)
    }

    @Test
    fun aJobOfOneStoppedHasTryAgainOnItsRow() {
        val big = offer("v2", "english", true, update = 2_186_342_916)
        show(
            listOf(big, offer("v3", "multilingual", true)),
            download = downloading("v2", 10_000_000, 2_186_342_916, step = "failed"),
            job = Queue().with(item(big)),
        )
        // the locale's grouping, as every size: 2,186 and never 2186
        compose.onNodeWithText("Stopped at 10 of 2,186\u00a0MB").assertExists()
        compose.onAllNodesWithText("Try again").assertCountEquals(1)
        compose.onNodeWithText("Try again").performClick()
        assertEquals(listOf("retry"), asked)
    }

    @Test
    fun theSpeakerModelsRequiredUpdateIsOnTheirRow() {
        show(
            both,
            speakers =
                Speakers.Offer(
                    "nemotron-3-diarization",
                    "OpenMDW-1.1",
                    "nemotron-3-diarization.pkf",
                    8_539_200,
                    0,
                    have = false,
                    some = true,
                ),
        )
        compose.onNodeWithText("Update required\u00a0· 9\u00a0MB").assertExists()
        compose.onNodeWithText("Update").assertExists()
    }

    private val ultra = offer("parakeet-ultra", "multilingual", false)
    private val v3 =
        Offer(
            "parakeet-tdt-0.6b-v3",
            "parakeet-tdt-0.6b-v3",
            listOf("en"),
            "",
            "cpu",
            Runs("cpu", File("v3.pkf"), null),
            null,
            null,
            670_000_000,
            listOf(File("v3.pkf")),
            Part(File("v3.pkf"), 670_000_000, ""),
            taken = 670_000_000,
            retiredBy = "parakeet-ultra",
        )

    @Test
    fun aRetiredModelsRowOffersItsSuccessor() {
        show(listOf(offer("v2", "english", true), ultra), retired = v3)
        compose.onNodeWithText("Parakeet Ultra is more accurate\u00a0· 624\u00a0MB").assertExists()
        compose.onNodeWithText("Download").performClick()
        assertEquals(listOf("update parakeet-ultra"), asked)
    }

    @Test
    fun aSuccessorAskedForWhileAnotherDownloadsWaitsOnTheRetiredRow() {
        show(
            listOf(offer("v2", "english", true, update = 479_008_068), ultra),
            retired = v3,
            download = downloading("v2", 1, 479_008_068),
            job =
                Queue()
                    .with(item(offer("v2", "english", true, update = 479_008_068)))
                    .with(Queue.Item(ultra.name, "[]", 624_480_196)),
        )
        compose.onNodeWithText("Waiting\u00a0· 624\u00a0MB").assertExists()
    }

    private val used = mutableListOf<String?>()

    private fun manage(
        offers: List<Offer>,
        model: String,
        own: File? = null,
        alone: Boolean = false,
    ) {
        compose.setContent {
            PiquitoTheme {
                Manage(
                    offers,
                    model,
                    own,
                    null,
                    false,
                    null,
                    null,
                    false,
                    0,
                    null,
                    compact = false,
                    ManageActions({}, {}, {}, {}, {}, {}, { used += it?.name }, {}, {}),
                    rank = { pairRank(offers, it) },
                    alone = alone,
                )
            }
        }
        compose.waitForIdle()
    }

    private fun choice(title: String) = compose.onNode(hasText(title) and isSelectable())

    @Test
    fun automaticIsTheFirstChoiceWhereModelsDivideTheLanguages() {
        manage(pairOffers(NANO, HAAS), NANO)
        // English alone is the person's here, and Haas, downloaded, is in the list all the same
        choice("Automatic").assertIsSelected()
        val line = "English: Cohere nano\u00a0· Japanese: Haas"
        compose
            .onNode(hasText("Piquito picks the model by each recording’s language\n$line"))
            .assertExists()
        choice("Haas-ja-v1.5").assertIsNotSelected()
        choice("Cohere Transcribe 2 Nano").assertIsNotSelected().performClick()
        compose.waitForIdle()
        assertEquals(listOf<String?>(NANO), used)
    }

    @Test
    fun oneModelForEveryRecordingIsChosenAlone() {
        manage(pairOffers(NANO, HAAS), NANO, alone = true)
        choice("Cohere Transcribe 2 Nano").assertIsSelected()
        choice("Automatic").assertIsNotSelected().performClick()
        compose.waitForIdle()
        assertEquals(listOf<String?>(null), used)
    }

    @Test
    fun besideAnotherModelThereIsNoAutomatic() {
        manage(pairOffers(ULTRA, HAAS), ULTRA)
        choice("Haas-ja-v1.5").assertExists()
        choice("Automatic").assertDoesNotExist()
    }
}
