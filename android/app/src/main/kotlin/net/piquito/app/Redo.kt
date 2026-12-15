package net.piquito.app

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
 * Transcribe again (the desktop's ui/app.js, redo): the models for a transcript's language, as the
 * core ranks them (Models.ranked), less the model that made it, and the languages to choose from.
 * Pure, for the sheet (ui/Again.kt) and its tests.
 */
object Redo {
    /**
     * Of ranked, the models of the catalog offered for lang (its dots not null), not made, the
     * model that made the transcript: the core's order, the recommended one first.
     */
    fun models(ranked: List<Ranked>, made: String): List<Ranked> = ranked.filter { r ->
        r.name != made && r.dots.firstOrNull()?.second != null
    }

    /**
     * Of models, those shown: all with more, else the first two, or down to the one picked where it
     * is further down (app.js, renderRedo).
     */
    fun shown(models: List<Ranked>, pick: String?, more: Boolean): List<Ranked> {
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
