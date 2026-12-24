package net.piquito.app

import android.content.Context
import android.content.res.Resources
import android.net.Uri
import android.os.Handler
import android.os.LocaleList
import android.os.Looper
import android.os.SystemClock
import android.os.storage.StorageManager
import android.provider.OpenableColumns
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.security.MessageDigest
import kotlin.concurrent.thread
import net.piquito.app.ui.listOfLanguages
import org.json.JSONArray
import org.json.JSONObject

/** A file of the catalog's (model.rs, Part), at its place in the models folder. */
class Part(val file: File, val bytes: Long, val sha256: String)

/**
 * What runs a model here (editions.rs, Runs): its edition, the model file the engine loads, and the
 * NPU's graph beside it, for an NPU's edition.
 */
class Runs(val edition: String, val model: File, val graph: File?) {
    val npu: Boolean
        get() = graph != null
}

/**
 * What Manage models offers for a model (editions.rs, Offer): Download where nothing of it runs,
 * Faster where the CPU's edition runs and an NPU's is chosen, Update where a file of the edition
 * that runs is an older build than the catalog's. Its files as Engine.download takes them, their
 * bytes, and those a download that stopped kept.
 */
class Get(val kind: String, val bytes: Long, val kept: Long, val files: List<String>) {
    companion object {
        const val DOWNLOAD = "download"
        const val FASTER = "faster"
        const val UPDATE = "update"
    }
}

/**
 * A model that takes a language's recordings from the one it is beside, while that one is in use
 * (editions.rs, Beside): Haas, Japanese from Cohere nano. here where it runs here, and so does.
 */
class Beside(val language: String, val name: String, val here: Boolean)

/**
 * A model the catalog lists, as the core sees it here (editions.rs, View; docs/EDITIONS.md), which
 * decides for every platform: the edition chosen for this phone, what runs, why the NPU refused the
 * edition that fits best, and the offer. The core reads the folder; this keeps its answer and the
 * paths of the model's files, for what they take and for a delete.
 */
class Offer(
    val name: String,
    /** The desktop's key for its words: "english", "multilingual". */
    val key: String,
    /** What it transcribes, as ISO 639-1 codes. */
    val languages: List<String>,
    /** Where its error rate in each language is, for a model of several; "" for none. */
    val accuracy: String,
    /** The edition chosen for this phone: "cpu", "qnn-sm8650". */
    val chosen: String,
    /** What runs, null for nothing here that does. */
    val runs: Runs?,
    /**
     * Why the NPU refused the edition that fits best, on this system with this build of the app and
     * this graph; null where it didn't. With nothing running, it is why: the NPU stopped and the
     * CPU's edition is to download, not a model never downloaded.
     */
    val refused: String?,
    val get: Get?,
    /** The bytes its files take here, or the chosen edition's where none is (View.bytes). */
    val size: Long,
    /** Each of its editions' files in the models folder, the whole .pkf, the slim one, graphs. */
    val files: List<File>,
    /** The CPU's edition's file, the whole .pkf, for a person's own copy of it (Models.take). */
    val whole: Part,
    /**
     * What its files take here, every edition's, their parts and replacements waiting, whatever is
     * in them, when the catalog was read: what Manage models' Delete frees.
     */
    val taken: Long = files.sumOf {
        it.length() + File(it.path + ".part").length() + File(it.path + ".next").length()
    },
    /**
     * For a model the catalog no longer offers that is here (model.rs, RETIRED), the one that took
     * its place: v3, the multilingual model until 0.9.9, and Parakeet Ultra. Null for the catalog's
     * own.
     */
    val retiredBy: String? = null,
    /** Who made it, as its card says: "Cohere". */
    val by: String = "",
    /** When it came out, "2026-12-07", for its details; "" where the catalog does not say. */
    val released: String = "",
    /**
     * It writes clean as well as verbatim (model.rs, writes_clean, Entry's clean): the model menu's
     * Transcript choice and Transcribe again's switch are offered for it. Cohere's do; Parakeet's
     * write verbatim alone.
     */
    val clean: Boolean = false,
    /**
     * The app version it came in and the languages the start screen names it to (models.json's
     * announce, chosen by hand a release at a time): "" and none for a model without (announced).
     */
    val announceSince: String = "",
    val announce: List<String> = emptyList(),
    /**
     * The models that take a language's recordings from this one where it is in use, here or to
     * download (editions.rs, beside); none for most.
     */
    val beside: List<Beside> = emptyList(),
) {
    val have: Boolean
        get() = runs != null

    private fun of(kind: String) = get?.takeIf { it.kind == kind }

    /** The bytes a first download fetches: the chosen edition's. */
    val bytes: Long
        get() = of(Get.DOWNLOAD)?.bytes ?: size

    /** The bytes a first download that stopped kept; 0 once it is here. */
    val partial: Long
        get() = of(Get.DOWNLOAD)?.kept ?: 0

    /**
     * The NPU's edition for a model here on the CPU (Manage models, Faster): the bytes of its files
     * not here yet, the slim one and the graph, which take the whole file's place once the NPU has
     * run a transcription (Engine.ran): 727 MB of English, where the whole file and the graph keep
     * 1339. 0 where none is offered.
     */
    val faster: Long
        get() = of(Get.FASTER)?.bytes ?: 0

    /** The catalog's build of a file of the edition that runs, an older one here: its bytes. */
    val update: Long
        get() = of(Get.UPDATE)?.bytes ?: 0
}

/**
 * A model file of the person's own on its way in: its name, the bytes copied of its size (0 where
 * its app does not say), then its check.
 */
class Copy(val name: String, val got: Long, val total: Long, val checking: Boolean = false)

/**
 * A model as the ranked list has it for the person's languages (editions.rs, Ranked): whether it is
 * the one recommended and why ("only", "runs_well", "fastest", "accurate", "faster", "smaller";
 * null for the others); its accuracy units in each language, 0 to 5, 0 where it takes the language
 * but has no rate there, null where it does not take it; the languages of theirs it alone is
 * offered for, which show no meter; its speed on this phone in bolts, 1 to 3; its download's bytes;
 * and for a model recommended together with the recommended one, for a language of its own, that
 * language (beside; editions.rs, recommend_set), null for the others.
 */
class Ranked(
    val name: String,
    val recommended: Boolean,
    val why: String?,
    val dots: List<Pair<String, Int?>>,
    val only: List<String>,
    val bolts: Int,
    val bytes: Long,
    val beside: String? = null,
) {
    /** The person's languages it does not transcribe. */
    val lacks: List<String>
        get() = dots.filter { it.second == null }.map { it.first }

    /**
     * Whether it transcribes any of them: setup's list and Add a model's leave out one that does
     * not (Haas for an English speaker), which would only be passed over (app.js, takes).
     */
    val takes: Boolean
        get() = dots.any { it.second != null }

    companion object {
        fun of(o: JSONObject): Ranked {
            val d = o.getJSONArray("dots")
            val only = o.optJSONArray("only")
            return Ranked(
                o.getString("name"),
                o.getBoolean("recommended"),
                o.optString("why").takeUnless { o.isNull("why") || it.isEmpty() },
                (0 until d.length()).map { i ->
                    val pair = d.getJSONArray(i)
                    pair.getString(0) to (if (pair.isNull(1)) null else pair.getInt(1))
                },
                only?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList(),
                o.optInt("bolts"),
                o.getLong("bytes"),
                o.optString("beside").takeUnless { o.isNull("beside") || it.isEmpty() },
            )
        }
    }
}

/**
 * A version as models.json and the package write it, "1.1.0", as numbers that order as versions do;
 * a pre-release, "1.1.0-rc.2", as its release (model.rs, version). Null for one that isn't.
 */
fun versionOf(v: String): List<Int>? =
    v.substringBefore('-')
        .split('.')
        .map { it.toIntOrNull() ?: return null }
        .takeIf { it.size == 3 }

private fun older(a: List<Int>, b: List<Int>) =
    a.zip(b).firstOrNull { (x, y) -> x != y }?.let { (x, y) -> x < y } ?: false

/**
 * The languages a model is announced to on this run (models.json's announce): its own where it came
 * in (since) after the version that ran here before and no later than this build, else none, as the
 * desktop's (model.rs, announced). A first run, with no version before, is told nothing.
 */
fun announced(
    since: String,
    languages: List<String>,
    before: String?,
    build: String,
): List<String> {
    val s = versionOf(since) ?: return emptyList()
    val b = before?.let(::versionOf) ?: return emptyList()
    val now = versionOf(build) ?: return emptyList()
    return if (older(b, s) && !older(now, s)) languages else emptyList()
}

/** The model of a kept offer's key (accurate:NAME:LANGUAGES), null for none. */
fun keptName(key: String?): String? =
    key?.split(':')?.takeIf { it.size == 3 && it[0] == "accurate" }?.get(1)

/**
 * The new model's offer kept to the next launch (Models.keepOffer), as the other offers stay until
 * Not now, the same as the desktop's (app.js, keepOffer) and iOS's: let go where the kept one's
 * model is here or a download of it begun (gone), else the one made now (now) where it was not said
 * Not now to (seen), rewritten as the languages change while it still fits. Where none is made now
 * it is let go for good, at every refresh: the languages changed, by the person or, where they set
 * none, by the system's (Models.languagesOf), or the recommendation or the model in use did, so it
 * does not come back when they change back; not where the catalog or the ranking is not read
 * (known, rankingKnown), which says nothing of it. Not now lets it go as well (Models.notNow).
 */
fun keptOffer(
    kept: String?,
    now: String?,
    gone: Boolean,
    seen: Set<String>,
    known: Boolean = true,
): String? =
    when {
        gone -> null
        now != null -> now.takeIf { it !in seen } ?: kept
        known -> null
        else -> kept
    }

/**
 * The kept offer once a download of the model of that name begins (Models.downloadBegun): let go
 * where it is that model's, at once, so a download cancelled before any of it is kept does not
 * leave it to come back, as the desktop's (app.js, downloadModel).
 */
fun keptAfterBegun(kept: String?, name: String): String? = kept.takeUnless { keptName(it) == name }

/**
 * Whether a refresh knows enough to let a kept offer go where none is made now (keptOffer's known):
 * the catalog read (catalogRead) and the ranking given, with models in it. A ranking that failed
 * (null: Models.rankedOrNull) or came back empty says nothing of the offer, as the desktop's
 * (app.js, keepOffer: st.ranked) and iOS's.
 */
fun rankingKnown(catalogRead: Boolean, ranking: List<Ranked>?): Boolean =
    catalogRead && !ranking.isNullOrEmpty()

/**
 * The model the core recommends for the person's languages (ranked), where it has more accuracy
 * units than the model in use (used) in the first of them, the one they speak most: GigaAM for
 * Russian where Ultra is in use (5 units to 4), as the desktop's (app.js, moreAccurate) and iOS's.
 * Not one passed over (skip: here already, a download of it begun, a retired model's successor,
 * offered as such), nor where nothing in use is ranked: none (the setup screen's to choose), or a
 * retired model (the ranking has none to compare). A copy of a catalog model is that model here
 * already (Models.open). A language the model in use does not take counts as no units there.
 */
fun moreAccurate(
    ranked: List<Ranked>,
    used: String?,
    first: String,
    skip: (String) -> Boolean,
): Ranked? {
    val rec = ranked.firstOrNull { it.recommended } ?: return null
    val now = ranked.firstOrNull { it.name == used } ?: return null
    if (rec.name == now.name || skip(rec.name)) return null
    fun units(r: Ranked) = r.dots.firstOrNull { it.first == first }?.second ?: 0
    return rec.takeIf { units(it) > units(now) }
}

/**
 * The model the start screen offers for one of the person's languages, and that language, as the
 * desktop's (app.js, moreAccurate): a model of one language alone, Haas for Japanese, wherever its
 * language is among theirs; else moreAccurate's, for the first. One of one language is offered
 * where it takes that language's recordings from the model in use (besides), or where it is their
 * only one: in use in place of a model that lacks it, it would leave the others to no model. only
 * gives a model's language where it has one alone, null for one of several; skip passes over a
 * model for a language, as moreAccurate's does.
 */
fun offeredFor(
    ranked: List<Ranked>,
    used: String?,
    languages: List<String>,
    besides: List<Beside>,
    only: (String) -> String?,
    skip: (String, String) -> Boolean,
): Pair<Ranked, String>? {
    val first = languages.firstOrNull() ?: return null
    if (ranked.none { it.name == used }) return null
    for (r in ranked) {
        val language = only(r.name) ?: continue
        if (r.name == used || !r.takes) continue
        if (languages.size > 1 && besides.none { it.name == r.name }) continue
        if (!skip(r.name, language)) return r to language
    }
    return moreAccurate(ranked, used, first) { skip(it, first) }?.let { it to first }
}

/**
 * The models a run with use hands a recording to, by the language it begins in (Engine.transcribe's
 * others): those beside the model in use that are here. None where that is in use for every
 * recording (Use.alone), where the person chose the model of this run (chosen, Transcribe again) or
 * told its language (told), nor for a file of their own (an offer null), which is theirs to try on
 * whatever they give it (model.rs, others).
 */
fun others(use: Models.Use?, chosen: String?, told: String): List<Beside> =
    if (chosen != null || told.isNotEmpty() || use?.alone == true) emptyList()
    else use?.offer?.beside.orEmpty().filter { it.here }

/**
 * The languages whose recordings the model of that name takes from the one in use (use): with any,
 * its download leaves that one in use, as the desktop's (app.js, pickDownload); with none, it is
 * the model in use once it is here.
 */
fun languagesFrom(use: Models.Use?, name: String): List<String> =
    use?.offer?.beside.orEmpty().filter { it.name == name }.map { it.language }

/**
 * Automatic, the first choice in the model menu and in Manage models where models here divide the
 * languages between them (app.js, automatic): the general one, that in use, else the catalog's
 * first here, and those here that take a language's recordings from it; null where none do. Each
 * model is a choice of its own under it, for every recording.
 */
class Automatic(val general: Offer, val its: List<Beside>)

fun automatic(offers: List<Offer>, model: String?): Automatic? =
    (offers.filter { it.name == model } + offers)
        .filter { it.have }
        .map { o -> Automatic(o, o.beside.filter { it.here }) }
        .firstOrNull { it.its.isNotEmpty() }

/**
 * The models (the desktop's model.rs): the catalog's, downloaded into no_backup/models, which a
 * backup leaves out (Downloads); a model file of the person's own, copied into no_backup/own; and
 * which one is in use, as the desktop's settings keep it, a catalog model by name, or the own file
 * instead, here in the app's preferences. The state is the screen's, changed on the main thread.
 */
object Models {
    var offers by mutableStateOf<List<Offer>>(emptyList())
    /** The catalog model in use, by name. */
    var model by mutableStateOf<String?>(null)
    /**
     * That model is for every recording, chosen by itself where Automatic was offered in its place
     * (the desktop's Settings::alone). False is Automatic: a recording that begins in a language
     * another model here takes from it is that one's (others).
     */
    var alone by mutableStateOf(false)
    /**
     * The app version that ran here before this run (launched): null on a first run, whose setup
     * chooses its model; "0.0.0" where a model was chosen before 1.1.0, which recorded none. What a
     * new model's announce goes by.
     */
    var ranBefore: String? = null
        private set

    private var launched = false
    /** The person's own model file, in use instead when there is one. */
    var own by mutableStateOf<File?>(null)
    /** The model file to transcribe with (usable); null until there is one. */
    var ready by mutableStateOf<File?>(null)
    /** A file of the person's own on its way in. */
    var copying by mutableStateOf<Copy?>(null)
    /** A word for the screen's toast once a model is in use: "English model ready". */
    var news by mutableStateOf<String?>(null)
    /**
     * The person's languages, in their order, the one spoken most first (the desktop's
     * prefs.languages): what every list of models is ranked for (ranked). Never empty once the
     * catalog is read (languagesOf).
     */
    var languages by mutableStateOf<List<String>>(emptyList())
    /**
     * New transcripts written clean, the model menu's Transcript choice (the desktop's
     * Prefs::clean): the fillers ("uh", "um") and repeated words left out by a model that writes
     * both ways (engine.rs, style_for). Verbatim to begin with, as a transcript is the words said
     * unless someone asks for less. One choice for every such model.
     */
    var clean by mutableStateOf(false)

    private val main = Handler(Looper.getMainLooper())
    @Volatile private var stopCopy = false
    /**
     * The model that took a retired one's place in the catalog, by name, while the retired one is
     * in use and it is not here (retire): offered, on the start screen's line and in Manage models
     * (its row), and its download, once asked for, Manage models', as an update is, not the setup
     * screen's (Downloads.faster).
     */
    var successor by mutableStateOf<String?>(null)
    /** The retired model in use, which transcribes until its successor is here; Manage's row. */
    var retired by mutableStateOf<Offer?>(null)
    /**
     * The offers said Not now to, by their keys (notices, notNow): the preferences' offers_seen.
     */
    private var seen by mutableStateOf<Set<String>>(emptySet())
    /**
     * A new model's offer by its key, kept from the run after an upgrade that first made it
     * (announced) until Not now, the model's download or a refresh where it would not be made now
     * (keepOffer): the preferences' pending_offer.
     */
    private var kept by mutableStateOf<String?>(null)

    /** What refresh last told the log of the catalog. */
    private var told = ""

    /** Whether this process has run start's once-a-process work. On the main thread. */
    private var started = false

    fun dir(context: Context) = File(context.noBackupFilesDir, "models")

    private fun ownDir(context: Context) = File(context.noBackupFilesDir, "own")

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /**
     * The catalog, each model as the core sees it in the models folder for this phone
     * (Engine.catalog, Editions.device): the chip not yet known, the NPU is none. Any thread.
     */
    fun catalog(context: Context): List<Offer> {
        val dir = dir(context)
        val a = JSONArray(Engine.catalog(dir.path, Editions.device(context)))
        return (0 until a.length()).map { i -> offer(dir, a.getJSONObject(i)) }
    }

    /** A model of Engine.catalog's JSON, its files in dir. */
    internal fun offer(dir: File, o: JSONObject): Offer {
        val langs = o.getJSONArray("languages")
        val runs =
            o.optJSONObject("runs")?.let { r ->
                Runs(
                    r.getString("edition"),
                    File(r.getString("model")),
                    r.optString("encoder")
                        .takeUnless { r.isNull("encoder") || it.isEmpty() }
                        ?.let(::File),
                )
            }
        val get =
            o.optJSONObject("offer")?.let { g ->
                val f = g.getJSONArray("files")
                Get(
                    g.getString("kind"),
                    g.getLong("bytes"),
                    g.getLong("kept"),
                    (0 until f.length()).map { f.getString(it) },
                )
            }
        val eds = o.getJSONArray("editions")
        val whole =
            (0 until eds.length())
                .map { eds.getJSONObject(it) }
                .first { it.getJSONObject("runtime").getString("kind") == "cpu" }
                .getJSONObject("model")
                .let {
                    Part(
                        File(dir, it.getString("file")),
                        it.getLong("bytes"),
                        it.getString("sha256"),
                    )
                }
        val files =
            (0 until eds.length())
                .flatMap { i ->
                    val ed = eds.getJSONObject(i)
                    listOfNotNull(ed.getJSONObject("model"), ed.optJSONObject("encoder"))
                }
                .map { it.getString("file") }
                .distinct()
                .map { File(dir, it) }
        return Offer(
            o.getString("name"),
            o.getString("key"),
            (0 until langs.length()).map { langs.getString(it) },
            o.getString("accuracy"),
            o.getString("chosen"),
            runs,
            o.optString("refused").takeUnless { o.isNull("refused") || it.isEmpty() },
            get,
            o.getLong("bytes"),
            files,
            whole,
            retiredBy =
                o.optString("retired_by").takeUnless { o.isNull("retired_by") || it.isEmpty() },
            by = o.optString("by"),
            released = o.optString("released"),
            clean = o.optBoolean("clean"),
            announceSince = o.optString("announce_since"),
            announce =
                o.optJSONArray("announce")?.let { a ->
                    (0 until a.length()).map { a.getString(it) }
                } ?: emptyList(),
            beside =
                o.optJSONArray("beside")?.let { a ->
                    (0 until a.length())
                        .map { a.getJSONObject(it) }
                        .map {
                            Beside(
                                it.getString("language"),
                                it.getString("name"),
                                it.getBoolean("here"),
                            )
                        }
                } ?: emptyList(),
        )
    }

    /**
     * The catalog's models ranked for langs (the person's, the one spoken most first) on this phone
     * (Engine.ranked, editions.rs ranked): the recommended one first, then those that cover more of
     * them, more accurately, then the smaller. Every model list the app shows is this one. Any
     * thread.
     */
    fun ranked(context: Context, langs: List<String> = languages): List<Ranked> {
        val a =
            JSONArray(
                Engine.ranked(
                    dir(context).path,
                    Editions.device(context),
                    JSONArray(langs.ifEmpty { listOf("en") }).toString(),
                )
            )
        return (0 until a.length()).map { Ranked.of(a.getJSONObject(it)) }
    }

    /**
     * ranked for the person's languages, or null where the core refused or its answer did not
     * parse: the start screen's offers and the kept one take a failed ranking as saying nothing
     * (notices, keepOffer), where ranked itself would throw.
     */
    private fun rankedOrNull(context: Context): List<Ranked>? = runCatching {
        ranked(context)
    }
        .getOrNull()

    /**
     * What to transcribe with: the person's own file, else the catalog model in use where something
     * of it runs here (Offer.runs): its file, its graph for the NPU where that is the edition.
     */
    class Use(
        val file: File,
        val graph: File?,
        val offer: Offer?,
        /** for every recording (Models.alone) */
        val alone: Boolean = false,
    ) {
        val edition: String?
            get() = offer?.runs?.edition
    }

    /** The model to transcribe with (Use), or null where there is none here. Any thread. */
    fun usable(context: Context): Use? {
        val p = prefs(context)
        p.getString("model_file", null)
            ?.let(::File)
            ?.takeIf { it.isFile }
            ?.let {
                return Use(it, null, null)
            }
        val name = p.getString("model", null) ?: return null
        val o = catalog(context).find { it.name == name } ?: return null
        val r = o.runs ?: return null
        return Use(r.model, r.graph, o, p.getBoolean(ALONE, false))
    }

    /**
     * Once a process, off the main thread: the core's records given to files from before 0.9.6 and
     * swaps cut short finished (Engine.adopt), 0.9.6's refusals forgotten (Editions.forgetOld),
     * then the screen's state anew.
     */
    fun start(context: Context) {
        if (started) return
        started = true
        val app = context.applicationContext
        thread(name = "models") {
            Editions.forgetOld(app)
            Engine.adopt(dir(app).path)
            main.post {
                refresh(app)
                // the speed probe's answer, which adopt gave: the lists ranked with it
                Speeds.check()
            }
        }
    }

    /** The screen's state anew, from the files and the preferences. */
    fun refresh(context: Context) {
        // a copy in that its process went with: unlike a download's part, it
        // cannot go on from where it stopped, and it may hold 600 MB
        if (copying == null) File(ownDir(context), ".copying").delete()
        val all = catalog(context)
        offers = all.filter { it.retiredBy == null }
        // the core's view in the log, each time it changes: what runs, what is
        // offered, a refusal
        val said =
            offers.joinToString("; ") {
                "${it.name}: chosen ${it.chosen}, runs ${it.runs?.edition}, " +
                    "offer ${it.get?.kind} ${it.get?.bytes ?: 0}" +
                    (it.refused?.let { why -> ", refused: $why" } ?: "")
            }
        if (said != told) Log.i(TAG, said)
        told = said
        val p = prefs(context)
        seen = p.getStringSet("offers_seen", null).orEmpty().toSet()
        kept = p.getString(PENDING_OFFER, null)
        all.find { it.name == p.getString("model", null) && it.retiredBy != null }
            ?.let { retire(context, it, all) }
            ?: run {
                successor = null
                retired = null
            }
        // a retired model in use as its successor, whose place the screen names
        model = p.getString("model", null)?.let { n -> all.find { it.name == n }?.retiredBy ?: n }
        alone = p.getBoolean(ALONE, false)
        own = p.getString("model_file", null)?.let(::File)?.takeIf { it.isFile }
        ready = usable(context)?.file
        languages = languagesOf(p.getString("languages", null), offers)
        clean = p.getBoolean(CLEAN, false)
        keepOffer(context)
    }

    /**
     * The new model's offer kept until the person acts on it (keptOffer): recorded from the run
     * after an upgrade that first made it, let go once its model is here or a download of it begun.
     */
    /**
     * The models a download was begun of this process (downloadBegun): the new model's offer is not
     * made again for one (notices), even where the download was cancelled before any of it was
     * kept. A later launch, past the one it was announced on, has neither the announcement nor the
     * record to make it from. Main thread.
     */
    private val begun = mutableSetOf<String>()

    /**
     * A model's download begun (Downloads.start), from any screen that starts one: the offer kept
     * for it let go (keptAfterBegun), and none made for it again this run (begun).
     */
    fun downloadBegun(context: Context, name: String) {
        begun += name
        val keep = keptAfterBegun(kept, name)
        if (keep == kept) return
        kept = keep
        prefs(context).edit().remove(PENDING_OFFER).apply()
    }

    private fun keepOffer(context: Context) {
        val name = keptName(kept)
        val gone =
            name != null &&
                (offers.any { it.name == name && (it.have || it.partial > 0L) } ||
                    Downloads.state?.name == name ||
                    name in begun)
        val ranking = rankedOrNull(context)
        val now = notices(context, ranking).firstOrNull { it.key.startsWith("accurate:") }?.key
        val keep =
            keptOffer(kept, now, gone, seen, known = rankingKnown(offers.isNotEmpty(), ranking))
        if (keep == kept) return
        kept = keep
        prefs(context).edit().putString(PENDING_OFFER, keep).apply()
    }

    /**
     * Whether new transcripts are written clean (clean), read from the preferences for the
     * transcription's thread: a recording shared to Piquito as it starts can begin before refresh
     * has run. Any thread.
     */
    fun asksClean(context: Context): Boolean = prefs(context).getBoolean(CLEAN, false)

    /** The Transcript choice set, for every model that writes both ways. */
    fun setClean(context: Context, on: Boolean) {
        prefs(context).edit().putBoolean(CLEAN, on).apply()
        clean = on
    }

    /**
     * The person's languages: those kept (a comma-separated list) that a model offered here writes,
     * else the system's own languages, in its order, that one does, else English (app.js, myLangs).
     */
    private fun languagesOf(kept: String?, offers: List<Offer>): List<String> {
        val offered = offers.flatMap { it.languages }.toSet()
        kept
            ?.split(',')
            ?.filter { it in offered }
            ?.distinct()
            ?.takeIf { it.isNotEmpty() }
            ?.let {
                return it
            }
        val list = LocaleList.getDefault()
        val system = (0 until list.size()).map { list[it].language }.filter { it in offered }
        return system.distinct().ifEmpty { listOf("en") }
    }

    /** The person's languages set (at least one), the one spoken most first. */
    fun setLanguages(context: Context, langs: List<String>) {
        if (langs.isEmpty()) return
        prefs(context).edit().putString("languages", langs.joinToString(",")).apply()
        languages = langs
        keepOffer(context)
    }

    /**
     * A retired model in use (old): it transcribes until its successor is here, which is offered
     * and never downloaded unasked ("it began downloading the multilingual model immediately
     * without asking -- rude!"; until then it came by itself on a network that isn't metered);
     * then, while nothing transcribes, the successor is in use, the retired model's files go
     * (Engine.delete), and one line says so, as the desktop's does (model.rs, retire).
     */
    private fun retire(context: Context, old: Offer, all: List<Offer>) {
        val by = all.find { it.name == old.retiredBy } ?: return
        if (!by.have) {
            successor = by.name
            retired = old
            return
        }
        if (Transcriber.running) return
        Transcriber.loadedPath
            ?.takeIf { path -> old.files.any { it.path == path } }
            ?.let(Transcriber::letGo)
        prefs(context).edit().putString("model", by.name).apply()
        Engine.delete(dir(context).path, old.name)
        Log.i(TAG, "${by.name} in ${old.name}'s place")
        successor = null
        retired = null
        news = context.getString(R.string.models_replaced, label(context.resources, by.key))
        offers = catalog(context).filter { it.retiredBy == null }
    }

    /**
     * One thing offered: its key, what is offered by name and size, and the line's words; add where
     * Manage models offers it on Add a model.
     */
    class Notice(val key: String, val text: String, val add: Boolean = false)

    /**
     * What this build has for this phone that is not here, each never downloaded unasked and all
     * told the same way (one policy where each had its own), as the desktop's (app.js, offers): a
     * retired model's successor, an NPU's edition of a model that runs here, the catalog's newer
     * files for one, the model recommended for the person's languages where it is more accurate
     * than the one in use, or one of a language of theirs alone (offeredFor), and what an update of
     * the app added to the speaker models where some of them are here. The build's catalog against
     * the models folder: nothing is asked of the network to know. One said Not now to stays unsaid
     * until it is another (its key).
     */
    fun notices(context: Context, ranking: List<Ranked>? = rankedOrNull(context)): List<Notice> {
        val res = context.resources
        val out = ArrayList<Notice>()
        if (own == null)
            offeredFor(
                    ranking.orEmpty(),
                    model,
                    languages,
                    besides(offers, model, false),
                    { name -> offers.find { it.name == name }?.languages?.singleOrNull() },
                ) { name, language ->
                    name == successor ||
                        name in begun ||
                        offers.none {
                            it.name == name &&
                                !it.have &&
                                it.partial == 0L &&
                                (language in
                                    announced(
                                        it.announceSince,
                                        it.announce,
                                        ranBefore,
                                        build(context),
                                    ) || (keptName(kept) == name && language in it.announce))
                        }
                }
                ?.let { (r, first) ->
                    val label = label(res, offers.first { it.name == r.name }.key)
                    val also =
                        r.dots.filter { it.first != first && it.second != null }.map { it.first }
                    out +=
                        Notice(
                            "accurate:${r.name}:${languages.joinToString(",")}",
                            if (also.isEmpty())
                                res.getString(R.string.offers_accurate, label, Redo.name(first))
                            else
                                res.getString(
                                    R.string.offers_accurate_also,
                                    label,
                                    Redo.name(first),
                                    listOfLanguages(res, also),
                                ),
                            add = true,
                        )
                }
        for (o in offers) {
            val label = label(res, o.key)
            if (o.name == successor && !o.have && o.partial == 0L)
                out +=
                    Notice(
                        "better:${o.name}",
                        res.getString(R.string.offers_better),
                    )
            if (o.faster > 0)
                out +=
                    Notice(
                        "faster:${o.name}:${o.faster}",
                        res.getString(
                            Editions.kind(
                                context,
                                R.string.offers_faster_phone,
                                R.string.offers_faster_tablet,
                                R.string.offers_faster_computer,
                            ),
                            label,
                        ),
                    )
            if (o.update > 0)
                out +=
                    Notice(
                        "update:${o.name}:${o.update}",
                        res.getString(R.string.offers_update, label),
                    )
        }
        Speakers.offer
            ?.takeIf { it.some && !it.have }
            ?.let { out += Notice("speakers:${it.bytes}", res.getString(R.string.offers_speakers)) }
        return out
    }

    /**
     * The start screen's one line for them (OfferLine): what it is where there is one, how many
     * where several; null where each was said Not now to, and while a download goes.
     */
    fun notice(context: Context): String? {
        val all = notices(context)
        if (Downloads.state != null || all.all { it.key in seen }) return null
        return all.singleOrNull()?.text
            ?: context.resources.getQuantityString(R.plurals.offers_several, all.size, all.size)
    }

    /**
     * The app's first screen this process: the version that ran here before read (ranBefore), and
     * this one recorded in its place ("last_run"), once, before anything is offered. A service
     * started first (a download's) records nothing.
     */
    fun launched(context: Context) {
        if (launched) return
        launched = true
        val p = prefs(context)
        ranBefore =
            p.getString("last_run", null)
                ?: if (p.contains("model") || p.contains("model_file")) "0.0.0" else null
        p.edit().putString("last_run", build(context)).apply()
    }

    private fun build(context: Context) =
        context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "0.0.0"

    /**
     * Manage models from the start screen's line: on Add a model, its choice the recommended model,
     * where that is the one thing offered.
     */
    fun noticeAdds(context: Context): Boolean = notices(context).singleOrNull()?.add == true

    /** Not now: what is offered now is not said again; Manage models keeps offering it. */
    fun notNow(context: Context) {
        seen = seen + notices(context).map { it.key }
        kept = null
        prefs(context).edit().putStringSet("offers_seen", seen).remove(PENDING_OFFER).apply()
    }

    /**
     * The catalog model of that name in use, which is here: with alone, for every recording, or
     * with it false, as Automatic (Models.alone); without it, whichever of the two it was. The own
     * file is let go and deleted, as the desktop's menu lets it go (choose_model): it was a copy,
     * and it took as much room as a model.
     */
    fun use(context: Context, name: String, alone: Boolean? = null) {
        val p = prefs(context).edit().putString("model", name).remove("model_file")
        if (alone != null) p.putBoolean(ALONE, alone)
        p.apply()
        ownDir(context).listFiles()?.forEach { it.delete() }
    }

    /**
     * A model chosen in the model menu or in Manage models, or, with null, Automatic, and what the
     * toast says of it (app.js, useModel): one chosen where Automatic is offered is for every
     * recording.
     */
    fun choose(context: Context, o: Offer?): String {
        val auto = automatic(offers, model)
        if (o != null) use(context, o.name, if (auto != null) true else null)
        else auto?.let { use(context, it.general.name, alone = false) }
        refresh(context)
        return if (o == null) context.getString(R.string.models_auto_on)
        else context.getString(R.string.models_using, label(context.resources, o.key))
    }

    /**
     * A model that takes a language's recordings from the one in use is here, downloaded for that:
     * Automatic, where that one was for every recording.
     */
    fun together(context: Context) {
        prefs(context).edit().remove(ALONE).apply()
    }

    /**
     * The catalog model to use once the file in use goes (Manage models): for the person's own file
     * (deleting null), the catalog model it stood in for where that is here, else any downloaded;
     * for the catalog model in use, another downloaded. Null for none, and the screen is setup's.
     */
    fun next(offers: List<Offer>, model: String?, deleting: String?): Offer? {
        val here = offers.filter { it.have && it.name != deleting }
        return here.find { it.name == model } ?: here.firstOrNull()
    }

    /**
     * Manage models' deletes, each on the main thread and none of a model a transcription has in
     * its hands, the one other user of a model file (Transcriber.running: the model in use, or the
     * one loaded), whose engine freed under Engine.transcribe frees what it is reading. Manage
     * greys those Deletes and puts away a question asked before the transcription began; these
     * refuse one all the same, for a file opened with Piquito in the frame before Manage is drawn
     * again. Each says what its toast says, if anything: the model now in use, where the one in use
     * gave way to it, or that the delete failed, the system's words for why in the log. A model
     * goes with the transcriber's copy where that is the one loaded (Transcriber.letGo): the engine
     * maps the file (core/os.c), and a file deleted while mapped keeps its 600 MB on the disk until
     * the process ends (the Tab S7 FE, 2026-10-30: the English model deleted after a transcription
     * with it, 606 MB free at once and no .pkf left in the process's maps). The model in use gives
     * way to the next (next); with none, none is in use, the setup screen's choice still the model
     * deleted, to download again. The own file, while it is in use, stays in use, and the catalog
     * model under it goes without a word. Every file of the model goes, every edition's, with their
     * records, a download's parts and an update waiting, and its refusals (Engine.delete).
     */
    fun delete(context: Context, o: Offer): String? {
        // a retired model in use is in use as its successor (refresh)
        val inUse =
            own == null && (model == o.name || (o.retiredBy != null && model == o.retiredBy))
        val loaded = Transcriber.loadedPath?.takeIf { path -> o.files.any { it.path == path } }
        if (Transcriber.running && (inUse || loaded != null))
            return context.getString(R.string.manage_cant_delete)
        if (Downloads.state?.name == o.name) Downloads.cancel(context)
        loaded?.let(Transcriber::letGo)
        Engine.delete(dir(context).path, o.name)
        if (o.files.any { it.exists() }) return context.getString(R.string.manage_cant_delete)
        // the retired model gone, its successor is the setup screen's to download
        o.retiredBy?.let { by -> prefs(context).edit().putString("model", by).apply() }
        return taken(context, if (inUse) next(offers, model, o.name) else null)
    }

    /**
     * The person's own file deleted, the copy of it the app kept: the file they opened is theirs,
     * and stays where it is.
     */
    fun deleteOwn(context: Context): String? {
        val f = own ?: return null
        if (Transcriber.running) return context.getString(R.string.manage_cant_delete)
        Transcriber.letGo(f.path)
        if (!gone(f)) return context.getString(R.string.manage_cant_delete)
        prefs(context).edit().remove("model_file").apply()
        return taken(context, next(offers, model, null))
    }

    /**
     * What a download that stopped kept, deleted where no download is under way for it
     * (Downloads.cancel is for one that is): its offer's files (Offer.get), their parts and any
     * that checked and wait to replace one here, but never a file of what runs, which an Update
     * would have replaced.
     */
    fun deletePart(context: Context, o: Offer): String? {
        val dir = dir(context)
        val runs = listOfNotNull(o.runs?.model, o.runs?.graph)
        val files =
            o.get
                ?.files
                .orEmpty()
                .map { File(dir, it) }
                .flatMap { f ->
                    listOf(
                        File(f.path + ".part"),
                        File(f.path + ".next"),
                        File(f.path + ".next.sha256"),
                    ) + if (f in runs) emptyList() else listOf(f, File(f.path + ".sha256"))
                }
        if (!files.all(::gone)) return context.getString(R.string.manage_cant_delete)
        refresh(context)
        return null
    }

    /**
     * Every file of o's here, whole or in part, with their records, deleted: a model that setup's
     * download of several brought before it was cancelled (Downloads.cancel). Its refusals stand,
     * which Engine.delete would forget: the NPU's edition refused here is not to come back for it.
     */
    fun drop(o: Offer) =
        o.files
            .flatMap { f -> listOf(f.path, f.path + ".part", f.path + ".next") }
            .forEach { path ->
                gone(File(path))
                gone(File("$path.sha256"))
            }

    /** f deleted, or already not there; why not, in the log. */
    private fun gone(f: File): Boolean =
        try {
            Files.deleteIfExists(f.toPath())
            true
        } catch (e: IOException) {
            Log.w(TAG, "deleting $f", e)
            false
        }

    /**
     * After a delete, then in use if there is one to give way to, said so (models.using), and the
     * screen's state anew.
     */
    private fun taken(context: Context, then: Offer?): String? {
        // the model that was for every recording, if it was, is gone
        if (then != null) use(context, then.name, alone = false)
        refresh(context)
        return then?.let {
            context.getString(R.string.models_using, label(context.resources, it.key))
        }
    }

    /** The room left where the models are, as the system's storage settings count it. */
    fun free(context: Context): Long = context.noBackupFilesDir.usableSpace

    /**
     * A model file of one's own by its name, without ".pkf": "my-parakeet" for my-parakeet.pkf, as
     * the model menu and Manage models name it.
     */
    fun labelOf(f: File): String = f.name.removeSuffix(".pkf").removeSuffix(".PKF")

    /**
     * A model's names by its offer: the retired v3's its own, by its name, since its key is
     * Parakeet Ultra's ("multilingual") and its row and its question had read "Parakeet Ultra" (the
     * desktop's catalog.NAME); else its key's.
     */
    fun label(res: Resources, o: Offer): String =
        if (o.name == V3) res.getString(R.string.catalog_parakeet_v3) else label(res, o.key)

    fun full(res: Resources, o: Offer): String =
        if (o.name == V3) res.getString(R.string.catalog_parakeet_v3_full) else full(res, o.key)

    private const val V3 = "parakeet-tdt-0.6b-v3"

    /**
     * A model's name by its catalog name, as the screen gives it (app.js, nameOfModel; iOS's
     * labelOf): an offer's, the retired v3's, which offers no longer have, else its file's without
     * .pkf, a file of the person's own.
     */
    fun labelOf(res: Resources, name: String, offers: List<Offer>): String =
        offers.find { it.name == name }?.let { label(res, it) }
            ?: if (name == V3) res.getString(R.string.catalog_parakeet_v3)
            else name.substringAfterLast('/').removeSuffix(".pkf")

    /**
     * The models that take a language's recordings from the one in use, here or to download
     * (Offer.beside; app.js, besides): none beside a file of the person's own.
     */
    fun besides(offers: List<Offer>, model: String?, own: Boolean): List<Beside> =
        if (own) emptyList() else offers.find { it.name == model }?.beside.orEmpty()

    /**
     * The model in use on the start screen's button, and with it, on Automatic, those here that
     * take a language's recordings from it (app.js, modelLabel): "Cohere nano + Haas". "" for none
     * in use.
     */
    fun inUse(res: Resources, offers: List<Offer>, model: String?, alone: Boolean): String {
        val o = offers.find { it.name == model } ?: return ""
        return o.beside
            .filter { it.here && !alone }
            .fold(label(res, o.key)) { said, b ->
                res.getString(R.string.models_pair, said, labelOf(res, b.name, offers))
            }
    }

    /**
     * Which model Automatic uses for which of the person's languages (langs), a line under it in
     * Manage models (app.js, automaticLine): "English: Cohere nano · Japanese: Haas". The general
     * one's are the other languages where they are more than three, or none of theirs. Last, those
     * none of its models has: "Lacks Russian".
     */
    fun automaticLine(
        res: Resources,
        auto: Automatic,
        langs: List<String>,
        offers: List<Offer>,
    ): String {
        val line = { of: List<String>, label: String ->
            val said = listOfLanguages(res, of).replaceFirstChar { it.titlecase(Redo.screen()) }
            res.getString(R.string.models_auto_lang, said, label)
        }
        val label = label(res, auto.general.key)
        val own = auto.its.map { line(listOf(it.language), labelOf(res, it.name, offers)) }
        val (rest, lacks) =
            langs
                .filter { l -> auto.its.none { it.language == l } }
                .partition { it in auto.general.languages }
        val all =
            if (rest.size in 1..3) listOf(line(rest, label)) + own
            else own + res.getString(R.string.models_auto_rest, label)
        val without =
            if (lacks.isEmpty()) emptyList()
            else listOf(res.getString(R.string.models_lacks, listOfLanguages(res, lacks)))
        return (all + without).joinToString("\u00a0· ")
    }

    /** A catalog model's words, as the desktop's window has them (catalog.KEY). */
    fun label(res: Resources, key: String): String =
        res.getString(
            when (key) {
                "english" -> R.string.catalog_english
                "multilingual" -> R.string.catalog_multilingual
                "cohere-nano" -> R.string.catalog_cohere_nano
                "cohere" -> R.string.catalog_cohere
                "gigaam" -> R.string.catalog_gigaam
                "haas" -> R.string.catalog_haas
                else -> return key
            }
        )

    /**
     * A catalog model's full name, a list's: the model menu's rows, Manage models' and the cards'
     * (catalog.KEY.full): "Cohere Transcribe 2 Nano", where the button and a sentence have "Cohere
     * nano".
     */
    fun full(res: Resources, key: String): String =
        res.getString(
            when (key) {
                "english" -> R.string.catalog_english_full
                "multilingual" -> R.string.catalog_multilingual_full
                "cohere-nano" -> R.string.catalog_cohere_nano_full
                "cohere" -> R.string.catalog_cohere_full
                "gigaam" -> R.string.catalog_gigaam_full
                "haas" -> R.string.catalog_haas_full
                else -> return key
            }
        )

    fun about(res: Resources, key: String): String =
        res.getString(
            when (key) {
                "english" -> R.string.catalog_english_about
                "multilingual" -> R.string.catalog_multilingual_about
                "cohere-nano" -> R.string.catalog_cohere_nano_about
                "cohere" -> R.string.catalog_cohere_about
                "gigaam" -> R.string.catalog_gigaam_about
                "haas" -> R.string.catalog_haas_about
                else -> return ""
            }
        )

    /**
     * A model file the person chose, copied in from uri and checked by the engine, on a thread of
     * its own: then in use, as the desktop's Open a model file uses one (main.rs, use_file), and
     * told says so (true), or says what is wrong with it (false), and it is gone again. A document
     * comes as a stream from whichever app holds it, a cloud drive's with no file to map, so it is
     * copied rather than used where it is. A copy of a catalog model or a retired one, byte for
     * byte (a download from models.piquito.net in a browser), is that model (Engine.copyOf), as the
     * desktop's choose_file has a catalog model's own file.
     */
    fun open(context: Context, uri: Uri, told: (String, Boolean) -> Unit) {
        val app = context.applicationContext
        val (shown, size) = nameAndSize(app, uri)
        // its own name, where nothing else of the app's is
        val name =
            shown.substringAfterLast('/').takeUnless { it.isEmpty() || it.startsWith('.') }
                ?: "model.pkf"
        stopCopy = false
        copying = Copy(name, 0, size)
        thread(name = "model file") {
            val dir = ownDir(app).apply { mkdirs() }
            val part = File(dir, ".copying")
            val said =
                try {
                    // a model's 600 MB that will not fit is said before it is copied,
                    // since a copy, unlike a download, cannot go on from where it stopped
                    if (!room(app, size)) throw IOException("ENOSPC: no room for $size bytes")
                    val sha = copy(app, uri, part, name, size)
                    if (sha == null) {
                        part.delete()
                        null
                    } else {
                        main.post {
                            copying = Copy(name, part.length(), part.length(), checking = true)
                        }
                        take(app, name, part, sha)
                    }
                } catch (e: IOException) {
                    Log.w(TAG, "copying $name", e)
                    part.delete()
                    app.getString(
                        if ("ENOSPC" in (e.message ?: "")) R.string.download_disk_full
                        else R.string.model_file_cant_open
                    ) to false
                }
            main.post {
                copying = null
                refresh(app)
                if (said != null) told(said.first, said.second)
            }
        }
    }

    /** The copy in, let go, deleted. */
    fun stopCopying() {
        stopCopy = true
    }

    /**
     * Whether the app's storage has room for bytes more, made if Android can make it: for an app
     * that asks, it deletes other apps' cached files (StorageManager.allocateBytes), which
     * File.usableSpace does not count. Not on the main thread, as freeing them can take a while.
     */
    fun room(context: Context, bytes: Long): Boolean {
        if (bytes <= 0) return true
        val storage = context.getSystemService(StorageManager::class.java)
        return try {
            val uuid = storage.getUuidForPath(context.noBackupFilesDir)
            if (bytes > storage.getAllocatableBytes(uuid)) return false
            storage.allocateBytes(uuid, bytes)
            true
        } catch (e: IOException) {
            Log.w(TAG, "room for $bytes bytes", e)
            false
        }
    }

    /**
     * uri's bytes into part, at most ten times a second saying how far: their SHA-256, or null if
     * the copy was stopped.
     */
    private fun copy(app: Context, uri: Uri, part: File, name: String, size: Long): String? {
        val hash = MessageDigest.getInstance("SHA-256")
        val input =
            app.contentResolver.openInputStream(uri) ?: throw IOException("$uri: nothing to read")
        input.use {
            part.outputStream().use { out ->
                val buf = ByteArray(1 shl 20)
                var got = 0L
                var shown = 0L
                while (true) {
                    if (stopCopy) return null
                    val k = input.read(buf)
                    if (k < 0) break
                    out.write(buf, 0, k)
                    hash.update(buf, 0, k)
                    got += k
                    val now = SystemClock.elapsedRealtime()
                    if (now - shown >= 100) {
                        shown = now
                        val at = got
                        main.post { if (copying != null) copying = Copy(name, at, size) }
                    }
                }
                out.fd.sync()
            }
        }
        return hash.digest().joinToString("") { "%02x".format(it) }
    }

    /**
     * The copy at part, its SHA-256 sha, in use if the engine loads it: a catalog or retired
     * model's bytes as that model, where its download goes with its record, so that it is that
     * model from here on (a retired one offers its successor, retire); else as the own file, the
     * one before it deleted. What is now in use, and true; else what was wrong, in the person's
     * words.
     */
    private fun take(app: Context, name: String, part: File, sha: String): Pair<String, Boolean> {
        try {
            Engine.free(Engine.load(part.path))
        } catch (e: IOException) {
            val why = e.message ?: ""
            Log.w(TAG, "$name: $why")
            part.delete()
            return words(app.resources, Engine.trouble(why)) to false
        }
        val res = app.resources
        val same = Engine.copyOf(part.length(), sha)?.let(::JSONObject)
        if (same != null) {
            val to = File(dir(app).apply { mkdirs() }, same.getString("file"))
            if (!part.renameTo(to)) throw IOException("$to: cannot move the model there")
            // its record, as a download's (editions.rs, have), the copy checked here
            File(to.path + ".sha256").writeText("$sha\n")
            use(app, same.getString("name"))
            return res.getString(R.string.models_using, label(res, same.getString("key"))) to true
        }
        ownDir(app).listFiles()?.filter { it != part }?.forEach { it.delete() }
        val file = File(ownDir(app), name)
        if (!part.renameTo(file)) throw IOException("$file: cannot move the model there")
        prefs(app).edit().putString("model_file", file.path).apply()
        return res.getString(R.string.models_using_file, labelOf(file)) to true
    }

    /** The document's name and size, as its app gives them; 0 for a size it does not. */
    private fun nameAndSize(app: Context, uri: Uri): Pair<String, Long> =
        app.contentResolver
            .query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null,
            )
            ?.use { c ->
                if (!c.moveToFirst()) null
                else (c.getString(0) ?: "") to (if (c.isNull(1)) 0L else c.getLong(1))
            } ?: ((uri.lastPathSegment ?: "") to 0L)

    private const val TAG = "piquito"
    /** The preference clean is kept as. */
    private const val CLEAN = "clean"
    private const val ALONE = "alone"
    /** The preference the kept offer (kept) is kept as. */
    private const val PENDING_OFFER = "pending_offer"
}

/**
 * A problem's words, the desktop's for its key (strings.rs, Problem; ui/ locales/en.json): a
 * download's, a model file's, a recording's that can't be read (Engine.problem), and anything else
 * as something gone wrong. host is the server's name, for the words that say it.
 */
fun words(res: Resources, key: String?, host: String = ""): String =
    when (key) {
        "download.damaged" -> res.getString(R.string.download_damaged)
        "download.not_answering" -> res.getString(R.string.download_not_answering, host)
        "download.not_found" -> res.getString(R.string.download_not_found)
        "download.cant_reach" -> res.getString(R.string.download_cant_reach, host)
        "download.connection_lost" -> res.getString(R.string.download_connection_lost)
        "download.too_much" -> res.getString(R.string.download_too_much, host)
        "download.cant_check" -> res.getString(R.string.download_cant_check)
        "download.disk_full" -> res.getString(R.string.download_disk_full)
        "download.cant_save" -> res.getString(R.string.download_cant_save)
        "model_file.newer" -> res.getString(R.string.model_file_newer)
        "model_file.not_model" -> res.getString(R.string.model_file_not_model)
        "model_file.cant_open" -> res.getString(R.string.model_file_cant_open)
        "model_file.damaged" -> res.getString(R.string.model_file_damaged)
        "decode.unreadable" -> res.getString(R.string.decode_unreadable)
        "decode.not_media" -> res.getString(R.string.decode_not_media)
        "decode.no_audio" -> res.getString(R.string.decode_no_audio)
        "decode.not_found" -> res.getString(R.string.decode_not_found)
        "decode.cant_convert" -> res.getString(R.string.decode_cant_convert)
        "problem.memory" -> res.getString(R.string.problem_memory)
        else -> res.getString(R.string.problem_unexpected)
    }
