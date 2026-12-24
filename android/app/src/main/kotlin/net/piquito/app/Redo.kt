package net.piquito.app

import android.os.LocaleList
import java.text.Collator
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject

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
 * it finished, in seconds since 1970, its passages heard again, and whether it was written clean
 * (Shown's style "clean"; null, a model's own, is verbatim): two versions of one model may differ
 * in that alone.
 */
class Earlier(
    val model: String,
    val finished: Long,
    val passages: List<Passage>,
    val clean: Boolean = false,
) {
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
                        o.optString("style") == "clean",
                    )
                }
    }
}

/**
 * Whether a transcript was written clean, from its JSON (format.rs, Made): its model asked for
 * "style": "clean". null is a model's own, which is verbatim for every model the catalog has.
 */
fun writtenClean(transcript: JSONObject): Boolean =
    transcript.optJSONObject("made")?.optJSONObject("asked")?.optString("style") == "clean"

/**
 * Transcribe again (the desktop's ui/app.js, redo): the models for a transcript's language, as the
 * core ranks them (Models.ranked), less the model that made it, and the languages to choose from.
 * Pure, for the sheet (ui/Again.kt) and its tests.
 *
 * The whole recording may be written the other way too, verbatim or clean, where a model offered
 * for the language writes both (the Transcript switch): the sheet starts on the transcript's own
 * way, and offers every model in either but the one that made the transcript in its own, so that
 * the same model the other way is a choice, first in the list. A passage is heard in the
 * transcript's way, which the rest of it is in (android.rs, hearAgain).
 */
object Redo {
    /**
     * Of ranked, the models of the catalog that transcribe lang (its dots not null), in the core's
     * order, the recommended one first (app.js, redoTranscribe).
     */
    fun transcribe(ranked: List<Ranked>): List<Ranked> = ranked.filter { r ->
        r.dots.firstOrNull()?.second != null
    }

    /**
     * Whether the sheet offers the Transcript switch: for the whole recording, and a model for the
     * language that writes clean (writes, Offer.clean; app.js, redoStyles).
     */
    fun styles(ranked: List<Ranked>, whole: Boolean, writes: (String) -> Boolean): Boolean =
        whole && transcribe(ranked).any { writes(it.name) }

    /**
     * The models offered (app.js, redoModels): those that transcribe lang, but made, the model that
     * made the transcript. Where the switch is offered (styles), those that write the way chosen
     * (clean, against madeClean, the transcript's), made left out only where that is its own way,
     * and put first where it is not: the change of mind the switch is for.
     */
    fun models(
        ranked: List<Ranked>,
        made: String,
        styles: Boolean = false,
        clean: Boolean = false,
        madeClean: Boolean = false,
        writes: (String) -> Boolean = { false },
    ): List<Ranked> {
        val all = transcribe(ranked)
        if (!styles) return all.filter { it.name != made }
        val same = clean == madeClean
        val list =
            all.filter { r -> (!clean || writes(r.name)) && !(same && r.name == made) }
                .toMutableList()
        val own = list.indexOfFirst { it.name == made }
        if (own > 0) list.add(0, list.removeAt(own))
        return list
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
        all.flatMap { it.languages }.distinct().sortedWith(byLabel())

    /**
     * The language the sheet starts on: the transcript's, else the system's, else English, of those
     * a model writes (app.js, openRedo).
     */
    fun start(all: List<Offer>, said: String): String {
        val langs = languages(all)
        return listOf(said, Locale.getDefault().language, "en").firstOrNull { it in langs } ?: "en"
    }

    /**
     * The screen's language: the first of the system's (or the app's own, where its person chose
     * one in Settings) that the app has words in, English and each res/values-*'s
     * (BuildConfig.LANGUAGES), as Android picks its strings; English where none is.
     */
    fun screen(): Locale {
        val have = BuildConfig.LANGUAGES.split(',').map { Locale.forLanguageTag(it).language }
        val list = LocaleList.getDefault()
        return (0 until list.size()).map { list[it] }.firstOrNull { it.language in have }
            ?: Locale.ENGLISH
    }

    /**
     * A language's name in the screen's language: [name] as a sentence has it (French's
     * "allemand"), [label] as a menu, a chip or a row has it, on its own, its first letter a
     * capital ("Allemand"). English's are the same (app.js, langName and langLabel).
     */
    fun name(code: String): String =
        Locale.forLanguageTag(code).getDisplayLanguage(screen()).ifEmpty { code }

    fun label(code: String): String = name(code).replaceFirstChar { it.titlecase(screen()) }

    /** Languages in the order the screen's language sorts their labels. */
    fun byLabel(): Comparator<String> {
        val c = Collator.getInstance(screen())
        return Comparator { a, b -> c.compare(label(a), label(b)) }
    }
}
