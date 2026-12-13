package net.pktito.app

import java.util.Locale
import org.json.JSONArray

/**
 * A passage where the model likely failed (transcribe.rs, Mark): from start to end, with unheard
 * seconds of speech it wrote nothing for, and what showed it ("gap", "sparse", "loop"), for the
 * transcript's "No words for 1:12 of speech" and its Try another model.
 */
class Mark(val start: Double, val end: Double, val unheard: Double, val kinds: List<String>) {
    /**
     * How long it says: a gap's unheard speech, else the passage's length (app.js, passageHtml).
     */
    val length: Double
        get() = if ("gap" in kinds) unheard else end - start

    /** Its words' kind, the first of gap, sparse and loop that it is. */
    val kind: String
        get() =
            when {
                "gap" in kinds -> "gap"
                "sparse" in kinds -> "sparse"
                else -> "loop"
            }

    companion object {
        fun parse(a: JSONArray?): List<Mark> =
            if (a == null) emptyList()
            else
                (0 until a.length()).map { i ->
                    val o = a.getJSONObject(i)
                    val k = o.optJSONArray("kinds")
                    Mark(
                        o.getDouble("start"),
                        o.getDouble("end"),
                        o.optDouble("unheard", 0.0),
                        if (k == null) emptyList()
                        else (0 until k.length()).map { k.getString(it) },
                    )
                }
    }
}

/** A passage heard again, by model (recent.rs, Passage). */
class Passage(val start: Double, val end: Double, val model: String) {
    companion object {
        fun parse(a: JSONArray?): List<Passage> =
            if (a == null) emptyList()
            else
                (0 until a.length()).map { i ->
                    val o = a.getJSONObject(i)
                    Passage(o.getDouble("start"), o.getDouble("end"), o.getString("model"))
                }
    }
}

/**
 * An earlier version of a transcript, as the screens list them (recent.rs, Shown): its model, when
 * it finished, in seconds since 1970, and its passages heard again.
 */
class Earlier(val model: String, val finished: Long, val passages: List<Passage>) {
    companion object {
        fun parse(a: JSONArray?): List<Earlier> =
            if (a == null) emptyList()
            else
                (0 until a.length()).map { i ->
                    val o = a.getJSONObject(i)
                    Earlier(
                        o.getString("model"),
                        o.optLong("finished"),
                        Passage.parse(o.optJSONArray("passages")),
                    )
                }
    }
}

/**
 * Transcribe again (the desktop's ui/app.js, redo): the models that write a language, the most
 * accurate first, and their accuracy as five dots. Pure, for the sheet (ui/Again.kt) and its tests.
 */
object Redo {
    /**
     * Accuracy as five dots, by how many more words in a hundred a model gets wrong than the most
     * accurate model in the language: five within one, then 2.5, 5 and 10 (app.js, dotsOf). By the
     * difference and not the ratio (they're all pretty good in English): a ratio gave v2 four to
     * the 2B's five for 1.92% to 1.68%, a word in four hundred.
     */
    val STEPS = doubleArrayOf(1.0, 2.5, 5.0, 10.0)

    /** Whether o makes the fewest errors in lang of the models of all. */
    fun best(all: List<Offer>, o: Offer, lang: String): Boolean {
        val e = o.measured[lang] ?: return false
        return all.none { (it.measured[lang] ?: Double.POSITIVE_INFINITY) < e }
    }

    /** o's dots in lang among the models of all; 0 for a model not measured in it. */
    fun dots(all: List<Offer>, o: Offer, lang: String): Int {
        val e = o.measured[lang] ?: return 0
        val best = all.mapNotNull { it.measured[lang] }.minOrNull() ?: return 0
        val more = (e - best) * 100
        return 5 - STEPS.count { more > it }
    }

    /**
     * The models offered for lang, not made, the model that made the transcript (app.js,
     * redoModels): the most dots first, and among models with as many, one already here, then the
     * smaller, then the fewer errors. Dots a point apart are as good as each other, and in 1.0
     * every choice leans toward the smaller model: ranked by errors alone, English opened on the
     * 2B, a 2.2 GB download, over installed models with five dots too.
     */
    fun models(all: List<Offer>, lang: String, made: String): List<Offer> =
        all.filter { lang in it.languages && it.name != made }
            .sortedWith(
                compareByDescending<Offer> { dots(all, it, lang) }
                    .thenByDescending { it.have }
                    .thenBy { it.bytes }
                    .thenBy { it.measured[lang] ?: Double.POSITIVE_INFINITY }
            )

    /**
     * Of models, those shown: all with more, else the first two, or down to the one picked where it
     * is further down (app.js, renderRedo).
     */
    fun shown(models: List<Offer>, pick: String?, more: Boolean): List<Offer> {
        if (more) return models
        val at = models.indexOfFirst { it.name == pick }
        return models.take(maxOf(2, at + 1))
    }

    /** The languages the catalog's models write, by their names (app.js, redoLangs). */
    fun languages(all: List<Offer>): List<String> =
        all.flatMap { it.languages }.distinct().sortedBy { name(it) }

    /**
     * The language the sheet starts on: the transcript's, else the system's, else English, of those
     * a model writes (app.js, openRedo).
     */
    fun start(all: List<Offer>, said: String): String {
        val langs = languages(all)
        return listOf(said, Locale.getDefault().language, "en").firstOrNull { it in langs } ?: "en"
    }

    /** A language's name in English, the screen's language (app.js, langName; Setup.kt). */
    fun name(code: String): String =
        Locale.forLanguageTag(code).getDisplayLanguage(Locale.ENGLISH).ifEmpty { code }
}
