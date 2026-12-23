package net.piquito.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

/**
 * Setup's several models as one download (Together): one figure from the first byte of the first to
 * the last of the last, through a pause and through the app closed; what Cancel deletes, which is
 * what this download brought and nothing here before it; and what is said at the end.
 */
@RunWith(RobolectricTestRunner::class)
class TogetherTest {
    private val nano = 479_008_068L
    private val haas = 626_432_004L

    private fun set(offers: List<Offer>, kept: String? = null) =
        Together.of(listOf(offers[0], offers[4]), kept)

    private fun going(name: String, got: Long, total: Long) =
        Download(name, "downloading", got, total, 0.0, "", null, retry = false, trying = false)

    @Test
    fun theyComeInTurnTheGeneralOneFirst() {
        val s = set(pairOffers())
        assertEquals(listOf(NANO, HAAS), s.names)
        assertEquals(NANO, s.next()?.name)
        assertEquals("[\"$NANO.pkf\"]", s.next()?.files)
        assertEquals(HAAS, s.done(NANO).next()?.name)
        assertNull(s.done(NANO).done(HAAS).next())
    }

    @Test
    fun theirBytesAreOneFigure() {
        val s = set(pairOffers(kept = 1_000_000))
        assertEquals(nano + haas, s.total)
        // what a stopped download kept of the second counts from the start
        assertEquals(1_000_000L, s.got(null))
        assertEquals(101_000_000L, s.got(going(NANO, 100_000_000, nano)))
        // no step back as the first ends and the second begins
        assertEquals(nano + 1_000_000, s.done(NANO).got(going(NANO, nano, nano)))
        assertEquals(nano + 1_000_000, s.done(NANO).got(going(HAAS, 1_000_000, haas)))
        assertEquals(nano + haas, s.done(NANO).done(HAAS).got(null))
    }

    @Test
    fun oneClosedPartwayGoesOnAsItWas() {
        val kept = set(pairOffers()).json()
        assertEquals(listOf(NANO, HAAS), Together.names(kept))
        // nano came, Haas partly, and the app was closed
        val s = set(pairOffers(NANO, kept = 312_000_000), kept)
        assertEquals(HAAS, s.next()?.name)
        assertEquals(nano + haas, s.total)
        assertEquals(nano + 312_000_000, s.got(null))
        // and Cancel still deletes both, neither of which was here when it began
        assertEquals(setOf(NANO, HAAS), s.fresh)
    }

    @Test
    fun aModelHereBeforeCountsNothingAndStays() {
        val s = set(pairOffers(NANO))
        assertEquals(haas, s.total)
        assertEquals(HAAS, s.next()?.name)
        assertEquals(setOf(HAAS), s.fresh)
    }

    @Test
    fun whatIsKeptOfOtherModelsIsNotGoneOnWith() {
        val offers = pairOffers(NANO)
        val other = Together.of(listOf(offers[1], offers[4]), null).json()
        assertEquals(setOf(HAAS), set(offers, other).fresh)
        assertEquals(haas, set(offers, other).total)
    }

    @Test
    fun whatIsSaidOnceTheyAreHere() {
        val res = RuntimeEnvironment.getApplication().resources
        val offers = pairOffers(NANO, HAAS)
        assertEquals("Cohere nano and Haas models ready", ready(res, listOf(NANO, HAAS), offers))
        assertEquals("Cohere nano model ready", ready(res, listOf(NANO), offers))
        assertEquals(
            "Haas ready for recordings in Japanese",
            ready(res, listOf(HAAS), offers, listOf("ja")),
        )
    }
}
