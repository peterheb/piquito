package net.piquito.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Resources
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PersistableBundle
import android.os.SystemClock
import android.util.Log
import androidx.annotation.RequiresApi
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale
import kotlin.concurrent.thread
import kotlin.math.roundToLong
import net.piquito.app.ui.listOfLanguages
import net.piquito.app.ui.listOfNames
import org.json.JSONArray
import org.json.JSONObject

/**
 * What went wrong, from the desktop's Rust (strings.rs, Problem): the key of its words, the server
 * they name, and the particulars as whatever reported it said them.
 */
class Problem(val key: String, val host: String, val detail: String)

/** How a download stands (download.rs, State). */
class Download(
    val name: String,
    /** "downloading", "checking", "paused", "failed", "done" or "cancelled" */
    val step: String,
    val got: Long,
    val total: Long,
    /** Bytes a second over the last few seconds; 0 until known. */
    val speed: Double,
    val host: String,
    val problem: Problem?,
    /** A failure it is trying again after, by itself. */
    val retry: Boolean,
    /** After a failure, trying again now: the failure stands until bytes come. */
    val trying: Boolean,
) {
    /** Whether its thread goes on: getting bytes, checking them, or waiting to try again. */
    val going: Boolean
        get() = step == "downloading" || step == "checking" || (step == "failed" && retry)

    /**
     * This with before's rate where its own is not known yet (0 for a second or more after a
     * download begins: download.rs), so that the time left holds from one download to the next
     * (PKT-67).
     */
    fun rateFrom(before: Download?): Download =
        if (speed > 0 || step != "downloading" || before?.step != "downloading") this
        else Download(name, step, got, total, before.speed, host, problem, retry, trying)

    /** This with its bytes counted in a larger download's, the one the screen shows (shown). */
    fun counted(got: Long, total: Long): Download =
        Download(name, step, got, total, speed, host, problem, retry, trying)

    companion object {
        fun parse(json: String): Download {
            val o = JSONObject(json)
            val p = o.optJSONObject("problem")
            return Download(
                o.getString("name"),
                o.getString("step"),
                o.getLong("got"),
                o.getLong("total"),
                o.getDouble("speed"),
                o.getString("host"),
                p?.let {
                    Problem(
                        it.getString("key"),
                        it.getJSONObject("args").optString("host"),
                        it.getString("detail"),
                    )
                },
                o.getBoolean("retry"),
                o.getBoolean("trying"),
            )
        }
    }
}

/**
 * Manage models' downloads asked for, in the order asked (PKT-69, as app.js's job): a model's newer
 * files (Update), its NPU's edition (Faster), a retired model's successor, the speaker models'
 * rest, each with its files and the bytes it was offered at, and whether it is done. The bytes are
 * kept from the ask: once one is done the catalog offers it at 0, and the job's figure is to go on
 * counting it. Before, one ran at a time, and an Update pressed while another downloaded tried the
 * one under way again (Engine.retryDownload) and did nothing a person could see, so that three
 * updates (nano, 2B and Ultra after 1.0.0) were pressed one at a time, each after the last had
 * finished. Immutable: each change is a new Queue.
 */
class Queue(val items: List<Item> = emptyList()) {
    /**
     * One model's download in the job: its files as Engine.download takes them, the bytes they come
     * to and those a download of them that stopped kept, when it was asked for; speakers for the
     * speaker models' set (Speakers.offer).
     */
    class Item(
        val name: String,
        val files: String,
        val bytes: Long,
        val kept: Long = 0,
        val speakers: Boolean = false,
        val done: Boolean = false,
    )

    /** It with item after the rest; as it is where that model is in it already. */
    fun with(item: Item): Queue =
        if (items.any { it.name == item.name }) this else Queue(items + item)

    /** The first not done: the one under way, or the next to start. */
    fun next(): Item? = items.firstOrNull { !it.done }

    /** name's download done; its bytes stay in the total. */
    fun done(name: String): Queue =
        Queue(
            items.map {
                if (it.name != name) it
                else Item(it.name, it.files, it.bytes, it.kept, it.speakers, done = true)
            }
        )

    /** It without name's, a model deleted while it waited. */
    fun without(name: String): Queue = Queue(items.filter { it.name != name || it.done })

    /** Whether name's download is in it and not done: under way, or waiting its turn. */
    fun waiting(name: String): Boolean = items.any { it.name == name && !it.done }

    /** Two or more, which the screen shows as one download, over the list (jobLine). */
    val several: Boolean
        get() = items.size > 1

    /** The bytes of all of them, as each was offered. */
    val total: Long
        get() = items.sumOf { it.bytes }

    /** The bytes done: those of the ones done, and d's, the one under way, up to its own. */
    fun got(d: Download?): Long =
        items.sumOf { if (it.done) it.bytes else 0L } +
            (d?.let { x ->
                items.find { it.name == x.name && !it.done }?.let { minOf(x.got, it.bytes) }
            } ?: 0L)
}

/**
 * Models downloaded as one, setup's: the general one first, which is in use once all of them are
 * here, then those recommended beside it, each for a language of its own (Ranked.beside), as the
 * desktop's download.rs has them (State's with). items are in the order they come, each with the
 * bytes it was begun at, which the figure goes on counting once it is here; one that was here
 * before counts none. fresh are those not here when it began, which Cancel deletes whole, one
 * already in too. Kept in the preferences (json) until it is done or cancelled, so that one paused
 * goes on with the same figure and the same Cancel after the app was closed. Immutable, as Queue.
 */
class Together(val items: List<Queue.Item>, val fresh: Set<String>) {
    val names: List<String>
        get() = items.map { it.name }

    /** The first not here: the one under way, or the next to start. */
    fun next(): Queue.Item? = Queue(items).next()

    fun done(name: String) = Together(Queue(items).done(name).items, fresh)

    val total: Long
        get() = items.sumOf { it.bytes }

    /**
     * The bytes here: those of the ones done, of d, the one under way, and what a download that
     * stopped kept of the ones to come.
     */
    fun got(d: Download?): Long = items.sumOf {
        when {
            it.done -> it.bytes
            it.name == d?.name -> minOf(d.got, it.bytes)
            else -> it.kept
        }
    }

    fun json(): String =
        JSONObject()
            .put(
                "models",
                JSONArray(items.map { JSONObject().put("name", it.name).put("bytes", it.bytes) }),
            )
            .put("fresh", JSONArray(fresh.toList()))
            .toString()

    companion object {
        /** The names of a kept one's models (json), in their order. */
        fun names(json: String): List<String> =
            JSONObject(json).getJSONArray("models").let { a ->
                (0 until a.length()).map { a.getJSONObject(it).getString("name") }
            }

        /**
         * The download of set, as the catalog has each now. kept, the json of the one before: where
         * that was of the same models it is gone on with, what it had brought still counted and
         * still Cancel's to delete.
         */
        fun of(set: List<Offer>, kept: String?): Together {
            val before =
                kept?.takeIf { k -> names(k) == set.map { it.name } }?.let { JSONObject(it) }
            val bytes = before?.getJSONArray("models")
            val fresh = before?.getJSONArray("fresh")
            return Together(
                set.mapIndexed { i, o ->
                    Queue.Item(
                        o.name,
                        JSONArray(o.get?.files.orEmpty()).toString(),
                        if (o.have) bytes?.getJSONObject(i)?.getLong("bytes") ?: 0 else o.bytes,
                        o.partial,
                        done = o.have,
                    )
                },
                if (fresh != null) (0 until fresh.length()).map { fresh.getString(it) }.toSet()
                else set.filter { !it.have }.map { it.name }.toSet(),
            )
        }
    }
}

/**
 * A catalog model's download, as the desktop's window runs it (download.rs), on a thread of the
 * app's (Engine.download) that a job keeps going with the screen off or another app in front: from
 * Android 14 a user-initiated data transfer job (DownloadJob), Android's way for a download the
 * person asked for, with a network as its condition; before it a foreground service
 * (DownloadService). Its progress is in a notification as well as on the screen. One at a time:
 * what Manage models is asked for while one goes waits its turn in the job (Queue), and the same
 * thread fetches it next. It fetches the files of what Manage models offers for the model
 * (Offer.get): the edition chosen for this phone, or for a model here the NPU's edition's files
 * (Faster) or an update's, each checked in turn, their bytes counted as one.
 */
object Downloads {
    /**
     * The download under way, paused or failed, for the screen; null once it is done or cancelled.
     */
    var state by mutableStateOf<Download?>(null)

    const val NAME = "name"
    /** The files it fetches, as Engine.download takes them. */
    const val FILES = "files"
    /** The notification's id; the transcription's is 1. */
    const val NOTE = 2
    const val JOB = 1
    private const val CHANNEL = "download"
    private const val TAG = "piquito"

    private val main = Handler(Looper.getMainLooper())
    private var worker: Thread? = null
    /** What ends the job or the service keeping the download going, once it ends. */
    private var over: (() -> Unit)? = null
    /** The files of the download shown (FILES), for its Cancel. On the main thread. */
    private var files = "[]"

    /**
     * Manage models' job (Queue): changed under this object's lock, on the main thread when asked
     * and on the download's as each is done; read anywhere.
     */
    @Volatile private var queue = Queue()

    /** The job, for the screen: queue's, on the main thread (publish). */
    var job by mutableStateOf(Queue())
        private set

    /**
     * queue for the screen, as it is when the main thread gets to it: a change from the download's
     * thread posted before one made on the main thread would otherwise put the older back.
     */
    private fun publish() {
        if (Looper.myLooper() == Looper.getMainLooper()) job = queue else main.post { job = queue }
    }

    val running: Boolean
        @Synchronized get() = worker?.isAlive == true

    /**
     * Whether the phone has a network that reaches the internet. Android holds the download's job
     * until there is one, and a job held says nothing, so without this the screen read "0%" for as
     * long as the phone was offline (pktito-9950x on an S26 Ultra, 2026-12-13). progress() says the
     * download is waiting for a connection instead.
     */
    var online by mutableStateOf(true)
        private set

    /** Follows the default network for online, from the app's start. */
    fun watchNetwork(context: Context) {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return
        fun reaches(c: NetworkCapabilities?) =
            c?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
        online = reaches(cm.getNetworkCapabilities(cm.activeNetwork))
        cm.registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) {
                    main.post { online = reaches(c) }
                }

                override fun onLost(n: Network) {
                    main.post { online = false }
                }
            }
        )
    }

    /**
     * Whether the download shown is of a model here, its NPU's edition or an update (Manage models,
     * Faster and Update): Manage models shows it, not the setup screen, and the model in use stays
     * in use.
     */
    val faster: Boolean
        get() =
            state?.let { d ->
                Models.offers.find { it.name == d.name }?.have == true ||
                    d.name == Models.successor ||
                    d.name == only
            } == true

    /**
     * The model downloading for Transcribe again, whose sheet shows how it goes and runs it once it
     * is here, for that run alone: the model in use stays in use, as the desktop's download_model
     * with only (main.rs). Kept in the preferences (ONLY), for a job Android started again in a new
     * process. Null for none.
     */
    var only by mutableStateOf<String?>(null)
    private const val ONLY = "downloadOnly"

    /**
     * Whether the download shown is the speaker model's (Speakers): the work screen shows how far
     * it has got, not the setup screen, and the model in use stays in use.
     */
    val speakers: Boolean
        get() = state?.let { d -> d.name == Speakers.offer?.name } == true

    /**
     * Whether the speaker models follow setup's first model on setup's page (THEN): the page shows
     * their download as it showed the model's, the one then the other, and the app opens once both
     * are here, as iOS's, rather than with the speaker models still coming at the work screen's
     * foot. Their download that the Speakers switch starts later is the work screen's.
     */
    var withSetup by mutableStateOf(false)
        private set

    /**
     * Setup's model, or its several (Together), by name, and their bytes, while the speaker models
     * that follow download (withSetup): what the screen and the notification show of their download
     * counts them (shown), under their title (titled).
     */
    private var setupModels by mutableStateOf<Pair<List<String>, Long>?>(null)

    /**
     * Setup's models downloading as one (Together), kept in the preferences under TOGETHER for as
     * long; null for a download of one. Changed under this object's lock, on the main thread when
     * begun and cancelled and on the download's as each is done; read anywhere.
     */
    @Volatile private var together: Together? = null
    private const val TOGETHER = "downloadTogether"

    /**
     * together, read back from the preferences where a new process has a download of them still to
     * go on with: the job Android started again. Null for none.
     */
    private fun together(context: Context): Together? {
        together?.let {
            return it
        }
        val kept = prefs(context).getString(TOGETHER, null) ?: return null
        val all = Models.catalog(context)
        val set = Together.names(kept).map { n -> all.find { it.name == n } ?: return null }
        return Together.of(set, kept).also { together = it }
    }

    /** together as the pictures of the screens have it (Shots), which begin no download. */
    internal fun preview(set: Together?) {
        together = set
    }

    /**
     * The models whose title the download of the model of that name goes under: setup's, for one of
     * its several and for the speaker models that follow them; else its own.
     */
    fun titled(context: Context, name: String): List<String> =
        setupModels?.first?.takeIf { name == Speakers.offer?.name }
            ?: together(context)?.names?.takeIf { name in it }
            ?: listOf(name)

    /** That title, the setup screen's and the notification's (app.js, downloadHtml). */
    fun title(context: Context, name: String, offers: List<Offer>): String {
        val res = context.resources
        val names = titled(context, name)
        if (names == listOf(Speakers.offer?.name))
            return res.getString(R.string.download_title_speakers)
        val labels = names.map { Models.labelOf(res, it, offers) }
        return if (labels.size == 1) res.getString(R.string.download_title, labels[0])
        else
            res.getString(
                R.string.download_title_pair,
                labels[0],
                listOfNames(labels.drop(1)),
            )
    }

    /**
     * d as the setup screen and the notification show it: setup's several models as one download
     * (Together), and its model or models and the speaker models after them (THEN) as one, from
     * their bytes together, the speaker models' counted on from the models' whole, so that the
     * figure goes on where the models' ended rather than starting again under another title
     * (PKT-67); and Manage models' job of two or more as one download, its bytes done and in all
     * (PKT-69), as its bar over the list says it (jobLine).
     */
    fun shown(context: Context, d: Download): Download {
        val q = queue
        if (q.several && q.waiting(d.name)) return d.counted(q.got(d), q.total)
        val set = together(context)?.takeIf { d.name in it.names }
        val own = if (set != null) d.counted(set.got(d), set.total) else d
        val spk = Speakers.offer
        val first = setupModels
        val (more, extra) =
            when {
                first != null && d.name == spk?.name -> first.second to first.second
                spk != null &&
                    !spk.have &&
                    d.name != spk.name &&
                    prefs(context).getBoolean(THEN, false) -> spk.kept to spk.bytes
                else -> return own
            }
        return own.counted(own.got + more, own.total + extra)
    }

    /**
     * The speaker models after the model downloading, in the job or service that download has: the
     * setup screen's first model brings them (start, speakers), so that the Speakers switch does
     * not stop a first transcript for a download of its own (Peter on his S25, 2026-12-06). One job
     * for the two, as Android gives a download that ends in the background no second one. Kept in
     * the preferences, for a job Android started again in a new process.
     */
    private const val THEN = "downloadThenSpeakers"

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    /**
     * The files of the model of that name downloaded (Offer.get), or their download gone on with
     * from what it kept: the screen says so at once, from what is here, as app.js's startDownload;
     * a download that is waiting to try again tries now. With speakers, the speaker models follow
     * it (THEN); without it, as Try again and Resume start it, it keeps what it had, so that a
     * first download paused and resumed still brings them. With with, those models come in the same
     * download, setup's for a language of its own (Together), from the first of them not here.
     */
    fun start(
        context: Context,
        o: Offer,
        speakers: Boolean? = null,
        only: Boolean = false,
        with: List<Offer> = emptyList(),
    ) {
        if (running) return Engine.retryDownload()
        val p = prefs(context)
        val set =
            if (with.isEmpty()) null else Together.of(listOf(o) + with, p.getString(TOGETHER, null))
        val item =
            if (set != null) set.next() ?: return
            else
                o.get?.let {
                    Queue.Item(o.name, JSONArray(it.files).toString(), it.bytes, it.kept)
                } ?: return
        p.edit()
            .apply { if (speakers != null) putBoolean(THEN, speakers) }
            .apply { if (only) putString(ONLY, o.name) else remove(ONLY) }
            .apply { if (set != null) putString(TOGETHER, set.json()) else remove(TOGETHER) }
            .apply()
        this.only = o.name.takeIf { only }
        together = set
        for (name in set?.names ?: listOf(o.name)) Models.downloadBegun(context, name)
        begin(
            context,
            item.name,
            item.files,
            item.kept,
            item.bytes,
            rest = if (set != null) set.total - set.got(null) else item.bytes - item.kept,
        )
    }

    /**
     * The speaker model downloaded (Speakers.offer), or its download gone on with from what it
     * kept, for the switch: the work screen says how far it has got, and once it is here the
     * speakers of the transcript shown are found.
     */
    fun startSpeakers(context: Context) {
        if (running) return Engine.retryDownload()
        val d = Speakers.offer?.takeUnless { it.have } ?: return
        begin(context, d.name, JSONArray(listOf(d.file)).toString(), d.kept, d.bytes)
    }

    /**
     * What Manage models offers for o (Offer.get: Update, Faster, a retired model's successor)
     * asked for, in the job (Queue): started where nothing downloads, else after what was asked
     * before it.
     */
    fun ask(context: Context, o: Offer) {
        val get = o.get ?: return
        queue(
            context,
            listOf(Queue.Item(o.name, JSONArray(get.files).toString(), get.bytes, get.kept)),
        )
    }

    /** Update all: every model's newer files, one after another, in the list's order. */
    fun askAll(context: Context, offers: List<Offer>) =
        queue(
            context,
            offers.mapNotNull { o ->
                o.get
                    ?.takeIf { it.kind == Get.UPDATE }
                    ?.let { Queue.Item(o.name, JSONArray(it.files).toString(), it.bytes, it.kept) }
            },
        )

    /** The speaker models' rest, after an update of the app that added to the set, in the job. */
    fun askSpeakers(context: Context) {
        val d = Speakers.offer?.takeUnless { it.have } ?: return
        queue(
            context,
            listOf(
                Queue.Item(
                    d.name,
                    JSONArray(listOf(d.file)).toString(),
                    d.bytes,
                    d.kept,
                    speakers = true,
                )
            ),
        )
    }

    /**
     * items after the job's, and the first not done started where nothing downloads: with nothing
     * shown, a new job; after one that stopped (it failed, or Android paused it), that one again
     * and then the rest, as app.js's getEncoder. While one goes, the download's thread takes them
     * in turn (download).
     */
    private fun queue(context: Context, items: List<Queue.Item>) {
        val first =
            synchronized(this) {
                val idle = worker?.isAlive != true
                if (idle && state == null) queue = Queue()
                queue = items.fold(queue) { q, i -> q.with(i) }
                publish()
                if (idle) queue.next() else null
            } ?: return
        // Manage models' downloads leave the model in use as it is, and bring nothing after them
        prefs(context).edit().remove(THEN).remove(ONLY).remove(TOGETHER).apply()
        only = null
        together = null
        begin(context, first.name, first.files, first.kept, first.bytes)
    }

    /** name's download, waiting its turn, let go: its model deleted. */
    fun forget(name: String) {
        synchronized(this) {
            if (queue.next()?.name == name && running) return
            queue = queue.without(name)
        }
        publish()
    }

    /**
     * The job's next item done, from the download's thread: how many the job held where this was
     * its last, which ends it; 0 while more are to come; null where name was not the job's.
     */
    @Synchronized
    private fun finish(name: String): Int? {
        if (!queue.waiting(name)) return null
        queue = queue.done(name)
        val n = if (queue.next() != null) 0 else queue.items.size
        if (n > 0) queue = Queue()
        publish()
        return n
    }

    /** rest is what is to come in all, name's and what follows it in the same download. */
    private fun begin(
        context: Context,
        name: String,
        files: String,
        got: Long,
        total: Long,
        rest: Long = total - got,
    ) {
        this.files = files
        state =
            Download(
                name,
                "downloading",
                got,
                total,
                0.0,
                "",
                null,
                retry = false,
                trying = false,
            )
        if (Build.VERSION.SDK_INT < 34)
            context.startForegroundService(
                Intent(context, DownloadService::class.java)
                    .putExtra(NAME, name)
                    .putExtra(FILES, files)
            )
        else if (!DownloadJob.schedule(context, name, files, rest)) {
            Log.w(TAG, "$name: JobScheduler refused the download's job")
            state =
                Download(
                    name,
                    "failed",
                    got,
                    total,
                    0.0,
                    "",
                    Problem("", "", "JobScheduler refused the download's job"),
                    retry = false,
                    trying = false,
                )
        }
    }

    /**
     * Try again, after a failure: now, if it is waiting to by itself. With only, Transcribe
     * again's, whose sheet asks: for its run alone still, where it would have come into use.
     */
    fun retry(context: Context, only: Boolean = false) {
        val name = state?.name ?: return
        if (running) return Engine.retryDownload()
        if (speakers) return startSpeakers(context)
        // one of setup's several goes on as all of them
        val set =
            (together?.names?.takeIf { name in it } ?: listOf(name)).map { n ->
                Models.offers.find { it.name == n } ?: return
            }
        start(context, set.first(), only = only, with = set.drop(1))
    }

    fun pause(context: Context) {
        if (running) return Engine.pauseDownload()
        // a job waiting for a network has nothing to stop but itself
        cancelJob(context)
        state = state?.let {
            Download(
                it.name,
                "paused",
                it.got,
                it.total,
                0.0,
                it.host,
                null,
                retry = false,
                trying = false,
            )
        }
    }

    /**
     * Stop it and delete what it had: its thread does, and says so, if it is running; else here.
     * With setup's several, each that was not here before it goes, one already in too (Together).
     */
    fun cancel(context: Context) {
        // Stop ends Manage models' whole job, as app.js's: what is done stays
        synchronized(this) { queue = Queue() }
        publish()
        val name = state?.name ?: return
        if (only == name) {
            only = null
            prefs(context).edit().remove(ONLY).apply()
        }
        withSetup = false
        setupModels = null
        // setup's several: the thread, while there is one, finds them gone from here at its end
        // and deletes theirs (download)
        val (set, ended) =
            synchronized(this) {
                val set = together
                together = null
                if (set != null) prefs(context).edit().remove(TOGETHER).apply()
                set to (worker?.isAlive != true)
            }
        if (Engine.cancelDownload(Models.dir(context).path, name, files)) return
        if (set != null && ended) drop(context, set)
        cancelJob(context)
        state = null
        Models.refresh(context)
    }

    /** The files of a cancelled set's models that were not here when it began (Together.fresh). */
    private fun drop(context: Context, set: Together) =
        Models.catalog(context).filter { it.name in set.fresh }.forEach(Models::drop)

    private fun cancelJob(context: Context) {
        if (Build.VERSION.SDK_INT >= 34)
            context.getSystemService(JobScheduler::class.java).cancel(JOB)
    }

    /**
     * The download of files of name on a thread of its own, or the one running told to try now, for
     * the job or the service that keeps it going, on the main thread: over ends that once the
     * download ends. false where there is nothing to do, the files here already.
     */
    @Synchronized
    fun run(context: Context, name: String, files: String, over: () -> Unit): Boolean {
        val app = context.applicationContext
        // one under way, the job Android stopped for the network back: it tries now. Its files
        // stay those it is on, which after the first of Manage models' job (Queue), or setup's
        // model before the speaker models, are not the ones the job was started with, and are
        // not to be taken for here already
        if (worker?.isAlive == true) {
            this.over = over
            Engine.retryDownload()
            return true
        }
        // setup's several, from the first not here: the one the job was started with may have come
        // before Android stopped it
        together(app)
            ?.takeIf { name in it.names }
            ?.let { set ->
                val item = set.next() ?: return false
                this.files = item.files
                this.over = over
                val need = item.bytes - item.kept
                worker =
                    thread(name = "download") {
                        download(
                            app,
                            item.name,
                            item.files,
                            need,
                            faster = false,
                            speakers = false,
                            set,
                        )
                    }
                return true
            }
        // the speaker model, the switch's and not the catalog's (Speakers)
        val spk = Speakers.offer?.takeIf { it.name == name }
        val o =
            if (spk == null) Models.catalog(app).find { it.name == name } ?: return false else null
        val get = o?.get?.takeIf { listed(it, files) }
        // nothing left to fetch: the speaker model here, or no file of files still offered
        if (spk?.have == true || (spk == null && get == null)) return false
        this.files = files
        this.over = over
        // the NPU's edition or an update for a model here, or a retired model's
        // successor (Models.retire), which leaves the one in use as it is
        val alone = prefs(app).getString(ONLY, null) == name
        if (alone) only = name
        val faster = o?.have == true || name == Models.successor || alone
        val need = if (spk != null) spk.bytes - spk.kept else get!!.bytes - get.kept
        worker = thread(name = "download") { download(app, name, files, need, faster, spk != null) }
        return true
    }

    /**
     * Whether the offer still lists a file of files: those here, put in place or waiting for it, it
     * lists no more.
     */
    private fun listed(get: Get, files: String): Boolean =
        JSONArray(files).let { a -> (0 until a.length()).any { a.getString(it) in get.files } }

    /** Whether there is still something of files to fetch for the model of that name. */
    private fun offered(app: Context, name: String, files: String): Boolean {
        Speakers.offer
            ?.takeIf { it.name == name }
            ?.let {
                return !it.have
            }
        return Models.catalog(app).find { it.name == name }?.get?.let { listed(it, files) } == true
    }

    /**
     * The job keeping it going stopped by Android: for the network, the download says so and tries
     * again by itself, as the desktop's does, and the job comes back with a network; for anything
     * else (the person, from Android's list of apps at work) it pauses.
     */
    @Synchronized
    fun stopped(context: Context, network: Boolean) {
        if (!network) Engine.pauseDownload()
        val app = context.applicationContext
        // its end lets go of a job that waits for the network
        over = { cancelJob(app) }
    }

    private fun download(
        app: Context,
        name: String,
        files: String,
        need: Long,
        faster: Boolean,
        speakers: Boolean,
        /** setup's several, where it is one of them */
        set: Together? = null,
    ) {
        // the setup's: the speaker models next, their download shown from the
        // model's end, with no moment of none between (after)
        val then = if (speakers || !prefs(app).getBoolean(THEN, false)) null else Speakers.offer
        val after =
            then
                ?.takeUnless { it.have }
                ?.let {
                    Download(
                        it.name,
                        "downloading",
                        it.kept,
                        it.bytes,
                        0.0,
                        "",
                        null,
                        retry = false,
                        trying = false,
                    )
                }
        val here =
            if (set != null) fetchAll(app, after)
            else fetch(app, name, files, need, faster, speakers, after)
        // Transcribe again's download ended, here or not: its sheet goes on from there
        if (prefs(app).getString(ONLY, null) == name) {
            prefs(app).edit().remove(ONLY).apply()
            main.post { if (only == name) only = null }
        }
        // the setup's: the speaker models next, where the model came whole; one that
        // stopped keeps what it has, and the switch asks for the rest as before
        if (here || speakers) prefs(app).edit().remove(THEN).apply()
        var ok = here
        if (here && then != null && after != null) {
            val d = then
            val theirs = JSONArray(listOf(d.file)).toString()
            // what Cancel deletes the parts of
            synchronized(this) { this.files = theirs }
            ok =
                fetch(
                    app,
                    d.name,
                    theirs,
                    d.bytes - d.kept,
                    faster = false,
                    speakers = true,
                    models = set?.names ?: listOf(name),
                )
        }
        // Manage models' job (Queue): the next asked for, in this thread and the job or service
        // it has, as Android gives a download that ends in the background no second one. One that
        // stopped leaves the rest waiting, for Try again to go on from. The thread ends under the
        // lock it found nothing next under, so that one asked for meanwhile (queue) starts anew
        while (true) {
            val q =
                synchronized(this) {
                    val next = if (ok) queue.next() else null
                    if (next != null) this.files = next.files
                    else {
                        // setup's several cancelled: what they had brought goes with them, before
                        // another download can begin (cancel)
                        if (set != null && !here && together == null) {
                            drop(app, set)
                            main.post {
                                state = null
                                Models.refresh(app)
                            }
                        }
                        worker = null
                        over?.invoke()
                        over = null
                    }
                    next
                } ?: return
            // its model deleted while it waited, or its files here by now: nothing to fetch
            if (!offered(app, q.name, q.files)) {
                synchronized(this) { queue = queue.without(q.name) }
                publish()
                continue
            }
            ok =
                fetch(
                    app,
                    q.name,
                    q.files,
                    q.bytes - q.kept,
                    faster = !q.speakers,
                    speakers = q.speakers,
                )
        }
    }

    /**
     * Setup's several (together), each not here yet in its turn; whether they all came. after is
     * fetch's, for the last.
     */
    private fun fetchAll(app: Context, after: Download?): Boolean {
        while (true) {
            // none once cancelled, between two of them too
            val set = together ?: return false
            val item = set.next() ?: return true
            // what Cancel deletes the parts of
            synchronized(this) { this.files = item.files }
            val next = set.done(item.name).next()
            val came =
                fetch(
                    app,
                    item.name,
                    item.files,
                    item.bytes - item.kept,
                    faster = false,
                    speakers = false,
                    after = if (next != null) starting(next) else after,
                    set = set,
                )
            if (!came || next == null) return came
        }
    }

    /**
     * One model's files downloaded and put in use; whether they all came. after is what the screen
     * shows once they are here, where another download follows them in this thread: null for none.
     * set is setup's several where it is one of them (Together): the first of them is in use once
     * the last is here, and nothing before. models are setup's models that the speaker models
     * follow, whose line the app opens with once all are here.
     */
    private fun fetch(
        app: Context,
        name: String,
        files: String,
        need: Long,
        faster: Boolean,
        speakers: Boolean,
        after: Download? = null,
        set: Together? = null,
        models: List<String> = emptyList(),
    ): Boolean {
        val last = set?.done(name)?.next() == null
        // room for the rest made where Android can make it (Models.room); where
        // it cannot, the download stops when the storage is full, as the
        // desktop's does, keeping what it has to go on from
        Models.room(app, need)
        val notes = app.getSystemService(NotificationManager::class.java)
        var shown = 0L
        val path =
            try {
                Engine.download(
                    Models.dir(app).path,
                    name,
                    files,
                    object : Engine.Download {
                        override fun state(json: String) {
                            val d = Download.parse(json)
                            // what follows in this thread, shown from this one's end:
                            // the speaker models after setup's model, or the job's next
                            val then = if (d.step == "done") after ?: nextShown(name) else null
                            // its bytes counted whole before the next is shown (shown)
                            if (d.step == "done")
                                synchronized(this@Downloads) { together = together?.done(name) }
                            main.post {
                                state =
                                    when (d.step) {
                                        "done" -> then?.rateFrom(state)
                                        "cancelled" -> null
                                        else -> d.rateFrom(state)
                                    }
                                // setup's page holds from the model's end until the
                                // speaker models are here, their download counted on
                                // from the model's (shown)
                                if (d.step == "done" && last) {
                                    withSetup = after != null
                                    setupModels =
                                        if (after == null) null
                                        else if (set != null) set.names to set.total
                                        else listOf(name) to d.total
                                }
                            }
                            // Android drops a notification's updates past a few a
                            // second; one that has ended has none, its job's or its
                            // service's notification going with it
                            val now = SystemClock.elapsedRealtime()
                            if (d.going && (now - shown >= 500 || d.step != "downloading")) {
                                shown = now
                                notes.notify(NOTE, note(app, name, d))
                            }
                        }
                    },
                )
            } catch (e: Exception) {
                Log.w(TAG, "downloading $name", e)
                main.post {
                    state = state?.let {
                        Download(
                            it.name,
                            "failed",
                            it.got,
                            it.total,
                            0.0,
                            it.host,
                            Problem("", "", e.toString()),
                            retry = false,
                            trying = false,
                        )
                    }
                }
                ""
            }
        // setup's several, all here now and no more to come; not where they were cancelled as the
        // last of them came, which then goes with the rest (download)
        val whole =
            set != null &&
                last &&
                path.isNotEmpty() &&
                synchronized(this) {
                    (together != null).also {
                        together = null
                        prefs(app).edit().remove(TOGETHER).apply()
                    }
                }
        // the languages whose recordings it takes from the model in use, which stays in use
        val its =
            if (faster || speakers || set != null) emptyList()
            else languagesFrom(Models.usable(app), name)
        if (path.isNotEmpty()) {
            // in use once it checks, as the desktop's (main.rs, download_model)
            if (whole) Models.use(app, set.names.first(), alone = false)
            else if (its.isNotEmpty()) Models.together(app)
            else if (!faster && !speakers && set == null) Models.use(app, name)
            Log.i(TAG, "downloaded $name: $files")
            // an update of a model no engine holds, in place now (Transcriber.settleIdle)
            if (!speakers) Transcriber.settleIdle(app, name)
        }
        // Manage models' job: this one done, and how many it held once this was its last
        val job = if (path.isNotEmpty()) finish(name) else null
        main.post {
            Models.refresh(app)
            if (speakers) Speakers.refresh(app)
            when {
                // the job's are said once, at its end, as app.js's
                path.isEmpty() || job == 0 || (set != null && !whole) -> {}
                job != null && job > 1 ->
                    Models.news =
                        app.resources.getQuantityString(R.plurals.manage_updated_all, job, job)
                // with setup's models, the app opens with all of it here and says the
                // models are ready, once: the speaker models came on setup's page
                speakers ->
                    Models.news =
                        if (models.isNotEmpty()) ready(app.resources, models, Models.offers)
                        else app.getString(R.string.speakers_ready)
                // a retired model's successor's line is refresh's (Models.retire)
                Models.news == null && after == null ->
                    Models.news =
                        ready(app.resources, set?.names ?: listOf(name), Models.offers, its)
            }
        }
        return path.isNotEmpty() && (set == null || !last || whole)
    }

    /**
     * The job's next after name, as the screen shows it from name's end, before its thread has
     * started it: null where nothing follows.
     */
    private fun nextShown(name: String): Download? =
        queue.items.firstOrNull { !it.done && it.name != name }?.let(::starting)

    /** An item's download as the screen shows it before its thread has said anything of it. */
    private fun starting(i: Queue.Item) =
        Download(
            i.name,
            "downloading",
            i.kept,
            i.bytes,
            0.0,
            "",
            null,
            retry = false,
            trying = false,
        )

    /**
     * The download's notification: the model's, how far it has got, and the way back to the app,
     * where its controls are.
     */
    fun note(context: Context, name: String, download: Download?): Notification {
        val res = context.resources
        val d = download?.let { shown(context, it) }
        context
            .getSystemService(NotificationManager::class.java)
            .createNotificationChannel(
                NotificationChannel(
                    CHANNEL,
                    res.getString(R.string.channel_download),
                    NotificationManager.IMPORTANCE_LOW,
                )
            )
        val open =
            PendingIntent.getActivity(
                context,
                0,
                Intent(context, MainActivity::class.java),
                PendingIntent.FLAG_IMMUTABLE,
            )
        val offers = Models.offers.ifEmpty { Models.catalog(context) }
        val b =
            Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(title(context, name, offers))
                .setContentIntent(open)
                .setOngoing(true)
        when {
            d == null -> b.setProgress(0, 0, true)
            d.step == "checking" ->
                b.setContentText(res.getString(R.string.download_checking)).setProgress(0, 0, true)
            d.step == "failed" ->
                b.setContentText(words(res, d.problem?.key, d.problem?.host ?: ""))
            else -> {
                // Manage models' job of two or more in the words of its bar over the list, under
                // the title of the one under way (PKT-69)
                val q = queue.takeIf { it.several && it.waiting(d.name) }
                val text =
                    if (q != null && d.step == "downloading" && online) jobLine(res, q, download)
                    else progress(res, d)
                b.setContentText(text)
                    .setProgress(1000, (1000 * d.got / d.total.coerceAtLeast(1)).toInt(), false)
            }
        }
        return b.build()
    }
}

/**
 * What is said once models are here (app.js, models.ready): the one, or setup's several; and of one
 * that takes the recordings in its languages from the model in use (languages), which stays in use,
 * what it is ready for.
 */
fun ready(
    res: Resources,
    names: List<String>,
    offers: List<Offer>,
    languages: List<String> = emptyList(),
): String {
    val labels = names.map { Models.labelOf(res, it, offers) }
    return when {
        labels.size > 1 ->
            res.getString(R.string.models_ready_pair, labels[0], listOfNames(labels.drop(1)))
        languages.isNotEmpty() ->
            res.getString(
                R.string.models_ready_for,
                labels[0],
                listOfLanguages(res, languages),
            )
        else -> res.getString(R.string.models_ready, labels[0])
    }
}

/**
 * Bytes in the unit of a total they are part of (app.js, inUnitOf): megabytes under a gigabyte,
 * else gigabytes to a tenth, "0.4 GB of 3.3 GB" and not "382 MB of 3.3 GB".
 */
fun inUnitOf(res: Resources, bytes: Long, total: Long): String =
    if (total < 1_000_000_000L) res.getString(R.string.setup_size, mbIn(res, bytes))
    else res.getString(R.string.setup_size_gb, tenths(res, bytes))

/** The number alone of inUnitOf, for words that give the unit once: "382 of 479 MB". */
fun numberInUnitOf(res: Resources, bytes: Long, total: Long): String =
    if (total < 1_000_000_000L) mbIn(res, bytes) else tenths(res, bytes)

/** Gigabytes to a tenth, in the screen's locale's digits. */
private fun tenths(res: Resources, bytes: Long): String =
    String.format(res.configuration.locales[0], "%.1f", bytes / 1e9)

/**
 * Manage models' job of two or more as one download, over the list and in the notification (PKT-69,
 * app.js's updatesBar): "Updating 3 models · 0.4 GB of 3.3 GB · about 3 min left", its sizes in the
 * total's unit, its time left from the one under way's rate (d) and the job's bytes to come.
 */
fun jobLine(res: Resources, q: Queue, d: Download?): String {
    val total = q.total
    val got = q.got(d)
    val n = q.items.size
    val left =
        d?.takeIf { it.speed > 0 && it.step == "downloading" }
            ?.let { timeLeft(res, (total - got) / it.speed) }
            .orEmpty()
    val sizes = arrayOf(inUnitOf(res, got, total), inUnitOf(res, total, total))
    return if (left.isEmpty()) res.getQuantityString(R.plurals.manage_updating_all, n, n, *sizes)
    else res.getQuantityString(R.plurals.manage_updating_all_left, n, n, *sizes, left)
}

/** The same where the one under way stopped: "Stopped at 0.4 GB of 3.3 GB". */
fun jobStopped(res: Resources, q: Queue, d: Download?): String {
    val total = q.total
    return res.getString(
        R.string.manage_updates_stopped,
        inUnitOf(res, q.got(d), total),
        inUnitOf(res, total, total),
    )
}

/**
 * Megabytes as the desktop counts them, a million bytes, whole, in the screen's locale's digits and
 * grouping, as app.js's num(mb(b)) writes them: "2,186" in English, "2.186" in German, where bare
 * digits gave the 2B's stopped update on the S24 as "Stopped at 10 of 2186 MB" (2026-12-16).
 */
fun mbIn(res: Resources, bytes: Long): String =
    String.format(res.configuration.locales[0], "%,d", (bytes / 1e6).roundToLong())

/** The fraction done, as a whole percent, down (app.js, percent). */
fun percent(x: Double): Int = (x.coerceIn(0.0, 1.0) * 100).toInt()

/**
 * How far a download has got, in the desktop's words (app.js, updateDownload): "262 of 624 MB ·
 * 12.3 MB/s · about 30 s left".
 */
fun progress(res: Resources, d: Download): String {
    val got = mbIn(res, d.got)
    val total = mbIn(res, d.total)
    return when {
        d.step == "checking" -> res.getString(R.string.download_checking)
        d.step == "paused" -> res.getString(R.string.download_progress_paused, got, total)
        d.step == "downloading" && !Downloads.online -> res.getString(R.string.download_waiting)
        d.speed > 0 ->
            res.getString(
                R.string.download_progress_speed,
                got,
                total,
                String.format(Locale.getDefault(), "%.1f", d.speed / 1e6),
                timeLeft(res, (d.total - d.got) / d.speed),
            )
        else -> res.getString(R.string.download_progress, got, total)
    }
}

/**
 * The line at its widest for this download, which Spread lays out by so that the line doesn't move
 * as it changes: its total for what has come, three figures of speed and of minutes left (888.8
 * MB/s, 999 min), in the stamp's figures of one width. A gigabit line passes 100 MB/s and a slow
 * one 100 minutes (Copilot's review of PR #26); past 999 minutes the line may still go under.
 */
fun widestProgress(res: Resources, d: Download): String {
    val total = mbIn(res, d.total)
    val speed = String.format(Locale.getDefault(), "%.1f", 888.8)
    return res.getString(
        R.string.download_progress_speed,
        total,
        total,
        speed,
        timeLeft(res, 999 * 60.0),
    )
}

/** About how long is left, to 5 s under a minute, else to the minute (app.js, timeLeft). */
fun timeLeft(res: Resources, s: Double): String =
    when {
        !(s >= 0) || s.isInfinite() -> ""
        s < 50 ->
            res.getString(R.string.time_left_seconds, maxOf(5, (Math.round(s / 5) * 5).toInt()))
        else -> res.getString(R.string.time_left_minutes, Math.round(s / 60).toInt())
    }

/**
 * A model's download as a user-initiated data transfer job (Android 14 and later), which Android
 * gives a transfer the person asked for: it runs with the screen off or another app in front while
 * there is a network, comes back when the network does, and shows its notification (Downloads).
 */
@RequiresApi(34)
class DownloadJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        val name = params.extras.getString(Downloads.NAME) ?: return false
        val files = params.extras.getString(Downloads.FILES) ?: return false
        // the notification first, as a user-initiated job owes Android
        setNotification(
            params,
            Downloads.NOTE,
            Downloads.note(this, name, Downloads.state),
            JOB_END_NOTIFICATION_POLICY_REMOVE,
        )
        return Downloads.run(this, name, files) { jobFinished(params, false) }
    }

    override fun onStopJob(params: JobParameters): Boolean {
        val network = params.stopReason == JobParameters.STOP_REASON_CONSTRAINT_CONNECTIVITY
        Downloads.stopped(this, network)
        // back with a network; stopped for anything else, it is paused
        return network
    }

    companion object {
        /**
         * Whether JobScheduler took it, bytes to come: a user-initiated job is taken only while the
         * app is in sight.
         */
        fun schedule(context: Context, name: String, files: String, bytes: Long): Boolean {
            val job =
                JobInfo.Builder(Downloads.JOB, ComponentName(context, DownloadJob::class.java))
                    .setUserInitiated(true)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setEstimatedNetworkBytes(bytes, 0)
                    .setExtras(
                        PersistableBundle().apply {
                            putString(Downloads.NAME, name)
                            putString(Downloads.FILES, files)
                        }
                    )
                    .build()
            return context.getSystemService(JobScheduler::class.java).schedule(job) ==
                JobScheduler.RESULT_SUCCESS
        }
    }
}

/**
 * A model's download before Android 14, which has no user-initiated jobs: a foreground service of
 * the dataSync type, Android's for a transfer, its notification Downloads'. The download tries
 * again by itself while the network is away.
 */
class DownloadService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val name = intent?.getStringExtra(Downloads.NAME)
        val files = intent?.getStringExtra(Downloads.FILES)
        // first, as startForegroundService promised Android, within seconds
        startForeground(
            Downloads.NOTE,
            Downloads.note(this, name ?: "", Downloads.state),
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
        )
        if (name == null || files == null || !Downloads.run(this, name, files) { done(startId) })
            done(startId)
        return START_NOT_STICKY
    }

    private fun done(startId: Int) {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf(startId)
    }
}
