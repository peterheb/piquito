package net.piquito.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The start screen's offer of a more accurate model for the person's languages (moreAccurate): the
 * recommended model, where it has more accuracy units than the model in use in the first of the
 * person's languages. Units as the core gives them for Russian, German and English on a computer or
 * a phone that runs GigaAM well (editions.rs, ranked): GigaAM 5 in Russian, Ultra 4; in German nano
 * and Ultra both 5; in English nano 5, GigaAM and Ultra 4.
 */
class OffersTest {
    private fun ranked(name: String, recommended: Boolean, vararg dots: Pair<String, Int?>) =
        Ranked(name, recommended, null, dots.toList(), emptyList(), 3, 1)

    private val russian =
        listOf(
            ranked("gigaam-multilingual-v2", true, "ru" to 5),
            ranked("parakeet-ultra", false, "ru" to 4),
            ranked("cohere-transcribe-2.0-nano", false, "ru" to null),
            ranked("parakeet-tdt-0.6b-v2", false, "ru" to null),
        )

    @Test
    fun aMoreAccurateModelNotHereIsOffered() {
        assertEquals(
            "gigaam-multilingual-v2",
            moreAccurate(russian, "parakeet-ultra", "ru") { false }?.name,
        )
        // here already, or its download begun: nothing to offer
        assertNull(moreAccurate(russian, "parakeet-ultra", "ru") { true })
    }

    @Test
    fun theModelInUseRecommendedOrAsAccurateIsOfferedNothing() {
        assertNull(moreAccurate(russian, "gigaam-multilingual-v2", "ru") { false })
        val german =
            listOf(
                ranked("cohere-transcribe-2.0-nano", true, "de" to 5),
                ranked("parakeet-ultra", false, "de" to 5),
            )
        assertNull(moreAccurate(german, "parakeet-ultra", "de") { false })
    }

    /** none in use is the setup screen's to choose; a retired one is not ranked */
    @Test
    fun noModelOrARetiredOneIsOfferedNothing() {
        assertNull(moreAccurate(russian, null, "ru") { false })
        assertNull(moreAccurate(russian, "parakeet-tdt-0.6b-v3", "ru") { false })
    }

    /** Parakeet v2 does not take Russian: no units there, so GigaAM is offered */
    @Test
    fun aLanguageTheModelInUseLacksCountsAsNoUnits() =
        assertEquals(
            "gigaam-multilingual-v2",
            moreAccurate(russian, "parakeet-tdt-0.6b-v2", "ru") { false }?.name,
        )

    /**
     * The first language decides: with English first GigaAM, recommended for both, has Ultra's 4
     * units, and a recommendation that lacks the first language is never more accurate in it
     */
    @Test
    fun theFirstLanguageDecides() {
        val both =
            listOf(
                ranked("gigaam-multilingual-v2", true, "en" to 4, "ru" to 5),
                ranked("parakeet-ultra", false, "en" to 4, "ru" to 4),
            )
        assertNull(moreAccurate(both, "parakeet-ultra", "en") { false })
        assertEquals(
            "gigaam-multilingual-v2",
            moreAccurate(both, "parakeet-ultra", "ru") { false }?.name,
        )
        // Chinese first, then Russian, which no model covers both of
        val lacking =
            listOf(
                ranked("gigaam-multilingual-v2", true, "zh" to null, "ru" to 5),
                ranked("cohere-transcribe-2.0-nano", false, "zh" to 3, "ru" to null),
            )
        assertNull(moreAccurate(lacking, "cohere-transcribe-2.0-nano", "zh") { false })
    }
}
