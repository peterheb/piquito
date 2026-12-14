package net.piquito.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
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
 * speaker models counted in the total, in the size the cards give; Add a model.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w840dp-h900dp-xhdpi")
class ManageTest {
    @get:Rule val compose = createComposeRule()

    private fun offer(name: String, key: String, have: Boolean): Offer {
        val bytes = if (have) 624_480_196L else 0
        return Offer(
            name,
            key,
            listOf("en"),
            "",
            "cpu",
            if (have) Runs("cpu", File("$name.pkf"), null) else null,
            null,
            if (have) null else Get(Get.DOWNLOAD, 624_480_196, 0, listOf("$name.pkf")),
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

    private fun show(
        offers: List<Offer>,
        running: Boolean = false,
        speakers: Speakers.Offer? = null,
        held: Boolean = false,
    ) {
        transcribing = running
        compose.setContent {
            PiquitoTheme {
                Manage(
                    offers,
                    "v2",
                    null,
                    null,
                    transcribing,
                    null,
                    speakers,
                    held,
                    0,
                    null,
                    compact = false,
                    ManageActions({}, {}, {}, {}, {}, {}, {}, { adding++ }, {}),
                    rank = { langs ->
                        offers.map {
                            Ranked(it.name, false, null, langs.map { l -> l to 5 }, it.bytes, false)
                        }
                    },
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
            .onNode(hasText("Parakeet v2", substring = true) and isSelectable())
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
        menu("Parakeet v2")
        compose.onNodeWithText("Delete…").assertIsNotEnabled()
    }

    @Test
    fun aTranscriptionThatDimsItsDeletePutsItsQuestionAway() {
        show(both)
        menu("Parakeet v2")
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
}
