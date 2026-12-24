package net.piquito.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * The start screen's offer of a more accurate model for the person's languages (moreAccurate): the
 * recommended model, where it has more accuracy units than the model in use in the first of the
 * person's languages. Units as the core gives them for Russian, German and English on a computer or
 * a phone that runs GigaAM well (editions.rs, ranked): GigaAM 5 in Russian, Ultra 4; in German nano
 * and Ultra both 5; in English nano 5, GigaAM and Ultra 4.
 */
@RunWith(RobolectricTestRunner::class)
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

    private val english =
        listOf(
            ranked("cohere-transcribe-2.0-nano", true, "en" to 5),
            ranked("gigaam-multilingual-v2", false, "en" to 4),
            ranked("parakeet-ultra", false, "en" to 4),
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

    // GigaAM's announce in models.json: since 1.1.0, to Russian and Romanian
    private fun gigaam(before: String?, build: String = "1.1.0") =
        announced("1.1.0", listOf("ru", "ro"), before, build)

    /**
     * Who is told (Models.notices: the first language in announced, then moreAccurate): a Russian
     * Ultra user upgrading from 1.0 is, as is one whose settings predate the record (0.0.0); an
     * English Ultra user and a Portuguese nano user are not, their languages not announced; nor a
     * first run, nor one after 1.1.0 ran, nor a build before 1.1.0
     */
    @Test
    fun aNewModelIsAnnouncedToItsLanguagesOnceAnEarlierVersionRan() {
        assertEquals(listOf("ru", "ro"), gigaam("1.0.1"))
        assertEquals(listOf("ru", "ro"), gigaam("0.0.0"))
        assertEquals(listOf("ru", "ro"), gigaam("1.0.1", "1.1.0-rc.2"))
        assertTrue("ru" in gigaam("1.0.1"))
        assertTrue("en" !in gigaam("1.0.1"))
        assertTrue("pt" !in gigaam("1.0.1"))
        assertEquals(emptyList<String>(), gigaam(null))
        assertEquals(emptyList<String>(), gigaam("1.1.0"))
        assertEquals(emptyList<String>(), gigaam("1.1.0-rc.1"))
        assertEquals(emptyList<String>(), gigaam("1.0.1", "1.0.1"))
        assertEquals(emptyList<String>(), announced("", emptyList(), "1.0.1", "1.1.0"))
        assertEquals(listOf(1, 1, 0), versionOf("1.1.0-rc.2"))
        assertNull(versionOf("1.1"))
    }

    /**
     * The offer kept to the next launch (keptOffer): recorded the run after the upgrade, shown from
     * the record the next with nothing done (no longer announced, but kept: Models.notices' skip
     * passes the kept model), and let go after Not now or the model's download; a fresh install,
     * told nothing, keeps nothing
     */
    @Test
    fun anOfferIsKeptUntilThePersonActsOnIt() {
        val key = "accurate:gigaam-multilingual-v2:ru"
        // the launch after the upgrade: announced, so recorded
        assertTrue("ru" in gigaam("1.0.1"))
        assertEquals(key, keptOffer(null, key, false, emptySet()))
        // the next, nothing done: not announced now, the record kept and the offer made from it
        assertEquals(emptyList<String>(), gigaam("1.1.0"))
        assertEquals("gigaam-multilingual-v2", keptName(key))
        val kept = keptName(key)
        assertEquals(
            "gigaam-multilingual-v2",
            moreAccurate(russian, "parakeet-ultra", "ru") { it != kept }?.name,
        )
        // nothing downloaded (Manage models alone does not count): still kept
        assertEquals(key, keptOffer(key, key, false, emptySet()))
        // Not now: let go (notNow), and not kept again
        assertNull(keptOffer(null, key, false, setOf(key)))
        // the model downloaded, or a download of it begun: let go
        assertNull(keptOffer(key, null, true, emptySet()))
        // a fresh install: told nothing, keeps nothing, offered nothing
        assertEquals(emptyList<String>(), gigaam(null))
        assertNull(keptOffer(null, null, false, emptySet()))
        assertNull(moreAccurate(russian, "parakeet-ultra", "ru") { it != keptName(null) })
        assertNull(keptName("better:gigaam-multilingual-v2"))
    }

    /**
     * A download of the offered model begun (Models.downloadBegun) and cancelled before any of it
     * is kept: the record let go when it began (keptAfterBegun), and at the refresh after, with no
     * bytes here and no download state, the offer not made again (notices' skip passes over a model
     * begun this run) and so not kept again; another model's download lets it be
     */
    @Test
    fun aDownloadBegunAndCancelledLetsTheOfferGo() {
        val g = "gigaam-multilingual-v2"
        val key = "accurate:$g:ru"
        assertNull(keptAfterBegun(key, g))
        assertEquals(key, keptAfterBegun(key, "parakeet-ultra"))
        assertNull(keptAfterBegun(null, g))
        val begun = setOf(g)
        val now = moreAccurate(russian, "parakeet-ultra", "ru") { it in begun }
        assertNull(now)
        assertNull(keptOffer(keptAfterBegun(key, g), null, false, emptySet()))
    }

    /**
     * The languages change (keptOffer, at every refresh): Russian then English still fits, the key
     * rewritten under them; English first, whose recommendation is nano and which GigaAM is not
     * announced to, makes none now, and so lets it go, as does a first language GigaAM is
     * recommended for but not announced to (Portuguese where the 2B does not run well)
     */
    @Test
    fun aKeptOfferIsLetGoWhereTheLanguagesNoLongerFit() {
        val g = "gigaam-multilingual-v2"
        val key = "accurate:$g:ru"
        assertEquals(
            "accurate:$g:ru,en",
            keptOffer(key, "accurate:$g:ru,en", false, emptySet()),
        )
        assertNull(moreAccurate(english, "parakeet-ultra", "en") { it != g })
        assertNull(keptOffer(key, null, false, emptySet()))
    }

    /**
     * The system's languages change between launches where the person set none (Models.languagesOf
     * reads the system's): Russian, the record kept and the offer made from it; then English, no
     * offer made, so the record let go at that refresh; then Russian again, neither announced
     * (1.1.0 ran) nor kept, so not back. A catalog not read says nothing, and lets nothing go.
     */
    @Test
    fun aKeptOfferIsLetGoForGoodWhereTheSystemsLanguagesChange() {
        val g = "gigaam-multilingual-v2"
        val key = "accurate:$g:ru"
        // Russian: made from the record, kept
        var kept: String? = key
        var now = moreAccurate(russian, "parakeet-ultra", "ru") { it != keptName(kept) }
        assertEquals(g, now?.name)
        kept = keptOffer(kept, "accurate:$g:ru", false, emptySet())
        assertEquals(key, kept)
        // English: none made, let go
        now = moreAccurate(english, "parakeet-ultra", "en") { it != keptName(kept) }
        assertNull(now)
        kept = keptOffer(kept, null, false, emptySet())
        assertNull(kept)
        // Russian again: not announced, none kept, so none made and nothing kept
        assertEquals(emptyList<String>(), gigaam("1.1.0"))
        now = moreAccurate(russian, "parakeet-ultra", "ru") { it != keptName(kept) }
        assertNull(now)
        assertNull(keptOffer(kept, null, false, emptySet()))
        // the catalog not read: the record left as it was
        assertEquals(key, keptOffer(key, null, false, emptySet(), known = false))
    }

    /**
     * A ranking that failed (null) or came back empty, with the catalog read, says nothing of the
     * kept offer: it stays, where a ranking given that makes no offer lets it go (rankingKnown)
     */
    @Test
    fun aRankingThatFailedLeavesTheKeptOffer() {
        val key = "accurate:gigaam-multilingual-v2:ru"
        assertEquals(key, keptOffer(key, null, false, emptySet(), rankingKnown(true, null)))
        assertEquals(key, keptOffer(key, null, false, emptySet(), rankingKnown(true, emptyList())))
        assertEquals(key, keptOffer(key, null, false, emptySet(), rankingKnown(false, english)))
        assertNull(keptOffer(key, null, false, emptySet(), rankingKnown(true, english)))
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

    /**
     * offeredFor as the start screen asks it: used in use, Haas announced for Japanese and GigaAM
     * for Russian, and no other.
     */
    private fun offer(used: String, vararg languages: String): Pair<String, String>? {
        val offers = pairOffers(used)
        val announced = mapOf(HAAS to "ja", GIGAAM to "ru")
        return offeredFor(
                pairRank(offers, languages.toList()),
                used,
                languages.toList(),
                Models.besides(offers, used, false),
                { name -> offers.first { it.name == name }.languages.singleOrNull() },
            ) { name, language ->
                name == used || announced[name] != language
            }
            ?.let { (r, language) -> r.name to language }
    }

    /** Haas is offered for Japanese wherever it is among the person's languages */
    @Test
    fun aModelOfOneLanguageIsOfferedWhereverItsLanguageIs() {
        assertEquals(HAAS to "ja", offer(NANO, "ja", "en"))
        assertEquals(HAAS to "ja", offer(NANO, "en", "ja"))
        assertEquals(HAAS to "ja", offer(NANO, "en", "fr", "ja"))
        assertEquals(HAAS to "ja", offer(TWO_B, "en", "ja"))
        // not to someone without it
        assertNull(offer(NANO, "en"))
        assertNull(offer(NANO, "en", "fr"))
    }

    /**
     * Ultra has no Japanese to hand on: Haas would be in use in its place, and leave English to no
     * model, so it is offered only where Japanese is the one language
     */
    @Test
    fun aModelOfOneLanguageIsNotOfferedInPlaceOfOneForTheOthers() {
        assertNull(offer(ULTRA, "en", "ja"))
        assertNull(offer(ULTRA, "ja", "en"))
        assertEquals(HAAS to "ja", offer(ULTRA, "ja"))
        assertEquals(HAAS to "ja", offer(NANO, "ja"))
    }

    /** a model of several languages is still the first one's, by moreAccurate's rule */
    @Test
    fun theOthersAreOfferedByTheFirstLanguageStill() {
        val only = { _: String -> null }
        val skip = { _: String, _: String -> false }
        assertEquals(
            "gigaam-multilingual-v2" to "ru",
            offeredFor(russian, "parakeet-ultra", listOf("ru"), emptyList(), only, skip)?.let {
                it.first.name to it.second
            },
        )
        assertNull(offeredFor(english, NANO, listOf("en"), emptyList(), only, skip))
        assertNull(offeredFor(russian, null, listOf("ru"), emptyList(), only, skip))
        assertNull(offeredFor(russian, "parakeet-ultra", emptyList(), emptyList(), only, skip))
    }

    /** not again once a download of it was begun, here in part, or said no to (skip) */
    @Test
    fun aModelOfOneLanguagePassedOverIsNotOffered() {
        val offers = pairOffers(NANO)
        assertNull(
            offeredFor(
                pairRank(offers, listOf("en", "ja")),
                NANO,
                listOf("en", "ja"),
                Models.besides(offers, NANO, false),
                { name -> offers.first { it.name == name }.languages.singleOrNull() },
            ) { _, _ ->
                true
            }
        )
    }
}
