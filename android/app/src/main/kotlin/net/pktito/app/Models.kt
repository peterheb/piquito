package net.pktito.app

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
    /**
     * Its error rate in each language it was measured in, a fraction (models.json's measured;
     * 0.0192 is 1.92%): what Transcribe again ranks the models of a language by, and its dots
     * (Redo).
     */
    val measured: Map<String, Double> = emptyMap(),
    /**
     * The languages editions::best_for starts on it on this phone (Engine.catalog's best_in, from
     * PickBench's measured picks for phones): what first run recommends for the first of the
     * person's languages, and what Manage models selects for a language not chosen yet.
     */
    val bestIn: List<String> = emptyList(),
    /** Its family (models.json's family), which its other size is found by: "cohere-asr". */
    val family: String = "",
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
 * The models (the desktop's model.rs): the catalog's, downloaded into no_backup/models, which a
 * backup leaves out (Downloads); a model file of the person's own, copied into no_backup/own; and
 * which one is in use, as the desktop's settings keep it, a catalog model by name, or the own file
 * instead, here in the app's preferences. The state is the screen's, changed on the main thread.
 */
object Models {
    var offers by mutableStateOf<List<Offer>>(emptyList())
    /** The catalog model in use, by name. */
    var model by mutableStateOf<String?>(null)
    /** The person's own model file, in use instead when there is one. */
    var own by mutableStateOf<File?>(null)
    /** The model file to transcribe with (usable); null until there is one. */
    var ready by mutableStateOf<File?>(null)
    /** A file of the person's own on its way in. */
    var copying by mutableStateOf<Copy?>(null)
    /** A word for the screen's toast once a model is in use: "English model ready". */
    var news by mutableStateOf<String?>(null)
    /**
     * The person's languages, in their order (the desktop's prefs.languages): the first's model is
     * the model in use, which a new transcription runs (they run not told their language,
     * libpktito's docs/COHERE.md); another's, what Transcribe again starts on for a transcript in
     * it (chosen). Never empty once the catalog is read (languagesOf).
     */
    var languages by mutableStateOf<List<String>>(emptyList())
    /** The model chosen for each language after the first, by name (the desktop's prefs.chosen). */
    var chosen by mutableStateOf<Map<String, String>>(emptyMap())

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

    /** What refresh last told the log of the catalog. */
    private var told = ""

    /** Whether this process has run start's once-a-process work. On the main thread. */
    private var started = false

    fun dir(context: Context) = File(context.noBackupFilesDir, "models")

    private fun ownDir(context: Context) = File(context.noBackupFilesDir, "own")

    private fun prefs(context: Context) =
        context.getSharedPreferences("pktito", Context.MODE_PRIVATE)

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
            measured =
                o.optJSONArray("measured")?.let { m ->
                    (0 until m.length()).associate { i ->
                        m.getJSONArray(i).let { it.getString(0) to it.getDouble(1) }
                    }
                } ?: emptyMap(),
            bestIn =
                o.optJSONArray("best_in")?.let { b -> (0 until b.length()).map(b::getString) }
                    ?: emptyList(),
            family = o.optString("family"),
        )
    }

    /**
     * What to transcribe with: the person's own file, else the catalog model in use where something
     * of it runs here (Offer.runs): its file, its graph for the NPU where that is the edition.
     */
    class Use(val file: File, val graph: File?, val offer: Offer?) {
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
        return Use(r.model, r.graph, o)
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
            main.post { refresh(app) }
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
        all.find { it.name == p.getString("model", null) && it.retiredBy != null }
            ?.let { retire(context, it, all) }
            ?: run {
                successor = null
                retired = null
            }
        // a retired model in use as its successor, whose place the screen names
        languages = languagesOf(p.getString("languages", null), offers)
        // a model chosen for a language in Manage models that has landed since: the language's now
        p.getString(PICKING, null)
            ?.split('\t')
            ?.takeIf { it.size == 2 }
            ?.let { (lang, name) ->
                val o = offers.find { it.name == name }
                if (o == null) p.edit().remove(PICKING).apply()
                else if (o.have && Downloads.state?.name != name) {
                    p.edit().remove(PICKING).apply()
                    settle(context, lang, name)
                }
            }
        model = p.getString("model", null)?.let { n -> all.find { it.name == n }?.retiredBy ?: n }
        own = p.getString("model_file", null)?.let(::File)?.takeIf { it.isFile }
        ready = usable(context)?.file
        languages = languagesOf(p.getString("languages", null), offers)
        chosen =
            p.getString("chosen", null)
                ?.let { runCatching { JSONObject(it) }.getOrNull() }
                ?.let { j -> j.keys().asSequence().associateWith { j.getString(it) } } ?: emptyMap()
    }

    /** What a choice in Manage models waits for: "language\tmodel", the download it started. */
    private const val PICKING = "picking"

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

    /** The person's languages set (at least one), the first the one the model in use is for. */
    fun setLanguages(context: Context, langs: List<String>) {
        if (langs.isEmpty()) return
        prefs(context).edit().putString("languages", langs.joinToString(",")).apply()
        languages = langs
    }

    /** The models offered for lang, ranked as Transcribe again ranks them (Redo.models). */
    fun forLanguage(lang: String): List<Offer> = Redo.models(offers, lang, "")

    /**
     * The model for a language (app.js, usedFor): the first's is the one in use; another's the one
     * chosen for it, else the one in use where it writes it (nothing more to download), else the
     * one best_for picks, else the ranking's first.
     */
    fun usedFor(lang: String): String? {
        val covers = { n: String? -> offers.any { it.name == n && lang in it.languages } }
        if (lang == languages.firstOrNull() && own == null && covers(model)) return model
        chosen[lang]?.takeIf(covers)?.let {
            return it
        }
        if (own == null && covers(model)) return model
        return offers.find { lang in it.bestIn }?.name ?: forLanguage(lang).firstOrNull()?.name
    }

    /**
     * What first run recommends (app.js, chooseHtml): the model best_for picks on this phone for
     * the first of the person's languages, else the first of its ranking, else the catalog's first.
     * Of the offers given, which the setup screen passes as it is drawn.
     */
    fun recommended(offers: List<Offer> = this.offers): Offer? {
        val first = languages.firstOrNull() ?: "en"
        return offers.find { first in it.bestIn }
            ?: Redo.models(offers, first, "").firstOrNull()
            ?: offers.firstOrNull()
    }

    /**
     * The other size of o's family that writes lang, where its download is half or twice o's and
     * more (app.js, otherSize): Cohere's nano and 2B; Parakeet v3 and Ultra are one size. Null for
     * none.
     */
    fun otherSize(o: Offer, lang: String): Offer? = offers.find {
        it.name != o.name &&
            o.family.isNotEmpty() &&
            it.family == o.family &&
            lang in it.languages &&
            maxOf(it.bytes, o.bytes) >= 2 * minOf(it.bytes, o.bytes)
    }

    /**
     * A model chosen for a language in Manage models (app.js, pickModel): here, the language's now;
     * not here, its download, the model in use staying in use (only), and the language's once it
     * lands (refresh, PICKING). Never a download unasked: this is the person's tap.
     */
    fun pick(context: Context, lang: String, o: Offer) {
        if (o.have) return settle(context, lang, o.name)
        prefs(context).edit().putString(PICKING, "$lang\t${o.name}").apply()
        Downloads.start(context, o, only = true)
    }

    /** name the model for lang: the first language's is the model in use (use). */
    private fun settle(context: Context, lang: String, name: String) {
        if (lang == languages.firstOrNull() || languages.isEmpty()) use(context, name)
        else {
            val c = chosen + (lang to name)
            prefs(context).edit().putString("chosen", JSONObject(c).toString()).apply()
            chosen = c
        }
        model = prefs(context).getString("model", null)
        own = prefs(context).getString("model_file", null)?.let(::File)?.takeIf { it.isFile }
        ready = usable(context)?.file
    }

    /** A choice waiting for its download, let go with the download's Cancel. */
    fun forgetPick(context: Context) {
        prefs(context).edit().remove(PICKING).apply()
    }

    /**
     * A retired model in use (old): it transcribes until its successor is here, which is offered
     * and never downloaded unasked (Peter, 2026-11-26: "it began downloading the multilingual model
     * immediately without asking -- rude!"; until then it came by itself on a network that isn't
     * metered); then, while nothing transcribes, the successor is in use, the retired model's files
     * go (Engine.delete), and one line says so (Peter, 2026-11-23), as the desktop's does
     * (model.rs, retire).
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

    /** One thing offered: its key, what is offered by name and size, and the line's words. */
    class Notice(val key: String, val text: String)

    /**
     * What this build has for this phone that is not here, each never downloaded unasked and all
     * told the same way (Peter, 2026-12-04: one policy where each had its own), as the desktop's
     * (app.js, offers): a retired model's successor, an NPU's edition of a model that runs here,
     * the catalog's newer files for one, and what an update of the app added to the speaker models
     * where some of them are here. The build's catalog against the models folder: nothing is asked
     * of the network to know. One said Not now to stays unsaid until it is another (its key).
     */
    fun notices(context: Context): List<Notice> {
        val res = context.resources
        val out = ArrayList<Notice>()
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

    /** Not now: what is offered now is not said again; Manage models keeps offering it. */
    fun notNow(context: Context) {
        seen = seen + notices(context).map { it.key }
        prefs(context).edit().putStringSet("offers_seen", seen).apply()
    }

    /**
     * The catalog model of that name in use, which is here. The own file is let go and deleted, as
     * the desktop's menu lets it go (choose_model): it was a copy, and it took as much room as a
     * model.
     */
    fun use(context: Context, name: String) {
        prefs(context).edit().putString("model", name).remove("model_file").apply()
        ownDir(context).listFiles()?.forEach { it.delete() }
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
     * refuse one all the same, for a file opened with pktito in the frame before Manage is drawn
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
        if (then != null) use(context, then.name)
        refresh(context)
        return then?.let {
            context.getString(R.string.models_using, label(context.resources, it.key))
        }
    }

    /** The room left where the models are, as the system's storage settings count it. */
    fun free(context: Context): Long = context.noBackupFilesDir.usableSpace

    /** A catalog model's words, as the desktop's window has them (catalog.KEY). */
    fun label(res: Resources, key: String): String =
        res.getString(
            when (key) {
                "english" -> R.string.catalog_english
                "multilingual" -> R.string.catalog_multilingual
                "cohere-nano" -> R.string.catalog_cohere_nano
                "cohere" -> R.string.catalog_cohere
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
                else -> return ""
            }
        )

    /**
     * A model file the person chose, copied in from uri and checked by the engine, on a thread of
     * its own: then in use, as the desktop's Open a model file uses one (main.rs, use_file), and
     * told says so (true), or says what is wrong with it (false), and it is gone again. A document
     * comes as a stream from whichever app holds it, a cloud drive's with no file to map, so it is
     * copied rather than used where it is. A copy that is a catalog model, byte for byte (a
     * download from models.pktito.net in a browser), is that model, as the desktop's choose_file
     * has a catalog model's own file.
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
     * The copy at part, its SHA-256 sha, in use if the engine loads it: a catalog model's bytes as
     * that model, else as the own file, the one before it deleted. What is now in use, and true;
     * else what was wrong, in the person's words.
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
        val same = catalog(app).find { it.whole.sha256 == sha && it.whole.bytes == part.length() }
        if (same != null) {
            dir(app).mkdirs()
            if (!part.renameTo(same.whole.file))
                throw IOException("${same.whole.file}: cannot move the model there")
            // its record, as a download's (editions.rs, have), the copy checked here
            File(same.whole.file.path + ".sha256").writeText("$sha\n")
            use(app, same.name)
            return res.getString(R.string.models_using, label(res, same.key)) to true
        }
        ownDir(app).listFiles()?.filter { it != part }?.forEach { it.delete() }
        val file = File(ownDir(app), name)
        if (!part.renameTo(file)) throw IOException("$file: cannot move the model there")
        prefs(app).edit().putString("model_file", file.path).apply()
        return res.getString(R.string.models_using_file, name) to true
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

    private const val TAG = "pktito"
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
