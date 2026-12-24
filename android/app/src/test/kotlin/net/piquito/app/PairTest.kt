package net.piquito.app

import android.app.Application
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import net.piquito.app.ui.AddModel
import net.piquito.app.ui.ModelButton
import net.piquito.app.ui.PiquitoTheme
import net.piquito.app.ui.Setup
import net.piquito.app.ui.SetupActions
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * A general model and one of a language alone beside it, on the screens: setup's recommendation of
 * the two as one download, or of one where one is all; All models, which picks one, and leaves out
 * a model that takes none of the person's languages; the model button and its menu; and Add a
 * model, which chooses the one that would take a language from the model in use.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w411dp-h1600dp-xhdpi")
class PairTest {
    @get:Rule val compose = createComposeRule()

    @After
    fun forget() {
        Models.languages = emptyList()
        Downloads.preview(null)
    }

    /** What the button asked for: "download NAME + NAME" or "use NAME". */
    private val asked = mutableListOf<String>()

    private fun setup(offers: List<Offer>, vararg languages: String, download: Download? = null) {
        Models.languages = languages.toList()
        compose.setContent {
            PiquitoTheme {
                Setup(
                    offers,
                    download,
                    null,
                    0,
                    0,
                    SetupActions(
                        download = { o, with ->
                            asked +=
                                "download " + (listOf(o) + with).joinToString(" + ") { it.name }
                        },
                        use = { asked += "use ${it.name}" },
                        {},
                        {},
                        {},
                        {},
                        {},
                        {},
                    ),
                    rank = { pairRank(offers, it) },
                )
            }
        }
        compose.waitForIdle()
    }

    private val pairLine =
        "Piquito uses Haas for recordings in Japanese, and Cohere nano for the rest."

    @Test
    fun japaneseAndAnotherLanguageAreOfferedTwoModelsAsOneDownload() {
        setup(pairOffers(), "en", "ja")
        compose.onNodeWithText("Cohere Transcribe 2 Nano").assertExists()
        compose.onNodeWithText("Haas-ja-v1.5").assertExists()
        compose.onAllNodesWithText("Details").assertCountEquals(2)
        compose.onNodeWithText(pairLine).assertExists()
        // Haas is for Japanese: English is no lack of it
        compose.onAllNodesWithText("Lacks", substring = true).assertCountEquals(0)
        // 479,008,068 and 626,432,004 bytes
        compose.onNodeWithText("Download\u00a0· 1.1\u00a0GB").performClick()
        assertEquals(listOf("download $NANO + $HAAS"), asked)
    }

    @Test
    fun theButtonCountsWhatIsNotHereYet() {
        // nano here, and 312 MB of Haas: a download closed partway goes on
        setup(pairOffers(NANO, kept = 312_000_000), "ja", "en")
        compose.onNodeWithText("Resume\u00a0· 314\u00a0MB\u00a0left").performClick()
        assertEquals(listOf("download $NANO + $HAAS"), asked)
    }

    @Test
    fun withBothHereTheGeneralOneIsUsed() {
        setup(pairOffers(NANO, HAAS), "en", "ja")
        compose.onNodeWithText("Use Cohere nano").performClick()
        assertEquals(listOf("use $NANO"), asked)
    }

    @Test
    fun oneLanguageIsOfferedOne() {
        setup(pairOffers(), "ja")
        compose.onNodeWithText("Haas-ja-v1.5").assertExists()
        compose.onAllNodesWithText("Cohere Transcribe 2 Nano").assertCountEquals(0)
        compose.onAllNodesWithText("Piquito uses", substring = true).assertCountEquals(0)
        compose.onNodeWithText("Download\u00a0· 626\u00a0MB").performClick()
        assertEquals(listOf("download $HAAS"), asked)
    }

    @Test
    fun allModelsPicksOneAndTagsBoth() {
        setup(pairOffers(), "en", "ja")
        compose.onNodeWithText("All models").performClick()
        // the switch's own, nano's and Haas's
        compose.onAllNodesWithText("Recommended").assertCountEquals(3)
        // neither says why
        compose.onAllNodesWithText("most accurate", substring = true).assertCountEquals(0)
        compose.onNodeWithText("Download\u00a0· 479\u00a0MB").assertExists()
        compose.onNode(hasText("Haas-ja-v1.5") and isSelectable()).performClick()
        compose.onNodeWithText("Download\u00a0· 626\u00a0MB").assertIsDisplayed().performClick()
        assertEquals(listOf("download $HAAS"), asked)
    }

    @Test
    fun allModelsLeavesOutOneThatTakesNoneOfTheLanguages() {
        setup(pairOffers(), "en")
        compose.onNodeWithText("All models").performClick()
        compose.onAllNodesWithText("Haas-ja-v1.5").assertCountEquals(0)
        compose.onNodeWithText("Parakeet Ultra").assertExists()
        // alone, the recommended one says why it is
        compose.onNodeWithText("The most accurate model for English.").assertExists()
    }

    @Test
    fun theTwoDownloadUnderOneTitleAndOneFigure() {
        val offers = pairOffers()
        Downloads.preview(Together.of(listOf(offers[0], offers[4]), null).done(NANO))
        setup(
            offers,
            "en",
            "ja",
            download =
                Download(HAAS, "paused", 73_711_968, 626_432_004, 0.0, "", null, false, false),
        )
        compose.onNodeWithText("Downloading the Cohere nano and Haas models").assertExists()
        compose
            .onNodeWithText("$NANO and $HAAS from models.piquito.net", substring = true)
            .assertExists()
        // nano's 479,008,068 bytes and Haas's 73,711,968 of the 1,105,440,072 of both
        compose.onNodeWithText("50%").assertExists()
        compose.onNodeWithText("553 of 1,105", substring = true).assertExists()
    }

    private val picked = mutableListOf<String?>()

    private fun button(
        offers: List<Offer>,
        own: String? = null,
        model: String = NANO,
        alone: Boolean = false,
    ) {
        compose.setContent {
            PiquitoTheme {
                ModelButton(offers, model, own, false, { picked += it?.name }, {}, {}, alone)
            }
        }
        compose.waitForIdle()
    }

    private fun row(title: String, line: String) = compose.onNode(hasText(title) and hasText(line))

    /** Automatic is the choice, says how it chooses, and each model is one under it. */
    @Test
    fun theModelButtonNamesBothAndTheMenuHasAutomaticChosen() {
        Models.languages = listOf("en", "ja")
        button(pairOffers(NANO, HAAS))
        compose.onNodeWithContentDescription("Model: Cohere nano + Haas").performClick()
        compose.waitForIdle()
        row("Automatic", "Chosen by language").assertIsSelected()
        row("Haas-ja-v1.5", "Japanese only").assertIsNotSelected()
        compose
            .onNode(hasText("Cohere Transcribe 2 Nano"))
            .assertTextEquals("Cohere Transcribe 2 Nano")
            .assertIsNotSelected()
            .performClick()
        compose.waitForIdle()
        assertEquals(listOf<String?>(NANO), picked)
    }

    /** One chosen by itself is named alone, and Automatic is there to go back to. */
    @Test
    fun oneModelForEveryRecordingLeavesAutomaticToGoBackTo() {
        Models.languages = listOf("en", "ja")
        button(pairOffers(NANO, HAAS), alone = true)
        compose.onNodeWithContentDescription("Model: Cohere nano").performClick()
        compose.waitForIdle()
        compose.onNode(hasText("Cohere Transcribe 2 Nano")).assertIsSelected()
        compose.onNode(hasText("Automatic")).assertIsNotSelected().performClick()
        compose.waitForIdle()
        assertEquals(listOf<String?>(null), picked)
    }

    /** Haas in use from before Automatic (1.2.0 rc4), every recording's. */
    @Test
    fun haasInUseIsNotAutomatic() {
        button(pairOffers(NANO, HAAS), model = HAAS)
        compose.onNodeWithContentDescription("Model: Haas").performClick()
        compose.waitForIdle()
        row("Haas-ja-v1.5", "Japanese only").assertIsSelected()
        compose.onNode(hasText("Automatic")).assertIsNotSelected()
    }

    /** More than three languages are the others; Japanese alone has none for the general model. */
    @Test
    fun automaticSaysTheOtherLanguagesWhereTheyAreMany() {
        val res = ApplicationProvider.getApplicationContext<Application>().resources
        val offers = pairOffers(NANO, HAAS)
        val line = { langs: List<String> ->
            Models.automaticLine(res, automatic(offers, NANO)!!, langs, offers)
                .replace('\u00a0', ' ')
        }
        assertEquals(
            "English and Korean: Cohere nano · Japanese: Haas",
            line(listOf("en", "ja", "ko")),
        )
        val rest = "Japanese: Haas · Other languages: Cohere nano"
        assertEquals(rest, line(listOf("en", "fr", "de", "es", "ja")))
        assertEquals(rest, line(listOf("ja")))
        // Russian is neither's
        assertEquals(
            "English: Cohere nano · Japanese: Haas · Lacks Russian",
            line(listOf("ru", "en")),
        )
        assertEquals("$rest · Lacks Russian and Ukrainian", line(listOf("ja", "ru", "uk")))
    }

    @Test
    fun withNothingToDivideThereIsNoAutomatic() {
        button(pairOffers(NANO, TWO_B))
        compose.onNodeWithContentDescription("Model: Cohere nano").performClick()
        compose.waitForIdle()
        compose.onNode(hasText("Automatic")).assertDoesNotExist()
        compose.onNode(hasText("Chosen by language")).assertDoesNotExist()
    }

    @Test
    fun aModelNotHereIsNotNamed() {
        button(pairOffers(NANO))
        compose.onNodeWithContentDescription("Model: Cohere nano").assertExists()
    }

    @Test
    fun aFileOfOnesOwnHasNoneBesideIt() {
        button(pairOffers(NANO, HAAS), own = "my-parakeet")
        compose.onNodeWithContentDescription("Model: my-parakeet").performClick()
        compose.waitForIdle()
        compose.onNode(hasText("Automatic")).assertIsNotSelected()
        compose.onNode(hasText("my-parakeet") and isSelectable()).assertIsSelected()
    }

    private fun add(offers: List<Offer>, model: String, vararg languages: String) {
        Models.languages = languages.toList()
        compose.setContent {
            PiquitoTheme {
                AddModel(
                    offers,
                    null,
                    {},
                    { asked += "download ${it.name}" },
                    {},
                    { pairRank(offers, it) },
                    Models.besides(offers, model, false),
                )
            }
        }
        compose.waitForIdle()
    }

    private fun chosen(title: String) =
        compose.onNode(hasText(title) and isSelectable()).assertIsSelected()

    @Test
    fun addAModelStartsOnTheOneBesideTheModelInUse() {
        add(pairOffers(TWO_B), TWO_B, "en", "ja")
        // before nano, the recommended one, not here either
        chosen("Haas-ja-v1.5")
        // in sight with no scroll, however many models are over it (Footed)
        compose.onNodeWithText("Download\u00a0· 626\u00a0MB").assertIsDisplayed().performClick()
        assertEquals(listOf("download $HAAS"), asked)
    }

    @Test
    fun addAModelStartsOnTheRecommendedOneElse() {
        // Ultra takes no Japanese, so Haas would take none from it
        add(pairOffers(ULTRA), ULTRA, "en", "ja")
        chosen("Cohere Transcribe 2 Nano")
    }

    @Test
    fun addAModelLeavesOutTheOnesThatTakeNoneOfTheLanguages() {
        add(pairOffers(NANO), NANO, "ja")
        compose.onNodeWithText("Haas-ja-v1.5").assertExists()
        compose.onNodeWithText("Cohere Transcribe 2 (2B)").assertExists()
        compose.onAllNodesWithText("Parakeet Ultra").assertCountEquals(0)
    }

    @Test
    fun withEveryModelForTheLanguagesHereAddAModelSaysSo() {
        add(pairOffers(NANO, TWO_B, HAAS), NANO, "ja")
        compose.onNodeWithText("Every model for Japanese is already on this phone.").assertExists()
        compose.onAllNodesWithText("Parakeet Ultra").assertCountEquals(0)
        compose.onNodeWithText("Download").assertIsNotEnabled()
    }
}
