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
 * A catalog model's download, as the desktop's window runs it (download.rs), on a thread of the
 * app's (Engine.download) that a job keeps going with the screen off or another app in front: from
 * Android 14 a user-initiated data transfer job (DownloadJob), Android's way for a download the
 * person asked for, with a network as its condition; before it a foreground service
 * (DownloadService). Its progress is in a notification as well as on the screen. One at a time: the
 * screen offers no second while one is shown. It fetches the files of what Manage models offers for
 * the model (Offer.get): the edition chosen for this phone, or for a model here the NPU's edition's
 * files (Faster) or an update's, each checked in turn, their bytes counted as one.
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
     * Setup's model, its name and its bytes, while the speaker models that follow it download
     * (withSetup): what the screen and the notification show of their download counts it (shown).
     */
    private var setupModel by mutableStateOf<Pair<String, Long>?>(null)

    /** The name of setup's model, while the speaker models that follow it download. */
    val setupName: String?
        get() = setupModel?.first

    /**
     * d as the setup screen and the notification show it: setup's model and the speaker models
     * after it (THEN) as one download, from their bytes together, the speaker models' counted on
     * from the model's whole, so that the figure goes on where the model's ended rather than
     * starting again under another title (PKT-67).
     */
    fun shown(context: Context, d: Download): Download {
        val spk = Speakers.offer
        val first = setupModel
        val (more, extra) =
            when {
                first != null && d.name == spk?.name -> first.second to first.second
                spk != null &&
                    !spk.have &&
                    d.name != spk.name &&
                    prefs(context).getBoolean(THEN, false) -> spk.kept to spk.bytes
                else -> return d
            }
        return Download(
            d.name,
            d.step,
            d.got + more,
            d.total + extra,
            d.speed,
            d.host,
            d.problem,
            d.retry,
            d.trying,
        )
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
     * first download paused and resumed still brings them.
     */
    fun start(context: Context, o: Offer, speakers: Boolean? = null, only: Boolean = false) {
        if (running) return Engine.retryDownload()
        val get = o.get ?: return
        prefs(context)
            .edit()
            .apply { if (speakers != null) putBoolean(THEN, speakers) }
            .apply { if (only) putString(ONLY, o.name) else remove(ONLY) }
            .apply()
        this.only = o.name.takeIf { only }
        begin(context, o.name, JSONArray(get.files).toString(), get.kept, get.bytes)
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

    private fun begin(context: Context, name: String, files: String, got: Long, total: Long) {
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
        else if (!DownloadJob.schedule(context, name, files, total - got)) {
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

    /** Try again, after a failure: now, if it is waiting to by itself. */
    fun retry(context: Context) {
        val name = state?.name ?: return
        if (running) return Engine.retryDownload()
        if (speakers) return startSpeakers(context)
        Models.offers.find { it.name == name }?.let { start(context, it) }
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
     */
    fun cancel(context: Context) {
        val name = state?.name ?: return
        if (only == name) {
            only = null
            prefs(context).edit().remove(ONLY).apply()
        }
        withSetup = false
        setupModel = null
        if (Engine.cancelDownload(Models.dir(context).path, name, files)) return
        cancelJob(context)
        state = null
        Models.refresh(context)
    }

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
        // the speaker model, the switch's and not the catalog's (Speakers)
        val spk = Speakers.offer?.takeIf { it.name == name }
        val o =
            if (spk == null) Models.catalog(app).find { it.name == name } ?: return false else null
        // what the offer still lists of files: those here, put in place or
        // waiting for it, it lists no more
        val names = JSONArray(files).let { a -> (0 until a.length()).map { a.getString(it) } }
        val get = o?.get?.takeIf { g -> names.any { it in g.files } }
        // nothing left to fetch: the speaker model here, or no file of files still offered
        if (spk?.have == true || (spk == null && get == null)) return false
        this.files = files
        this.over = over
        if (worker?.isAlive == true) {
            Engine.retryDownload()
            return true
        }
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
        val here = fetch(app, name, files, need, faster, speakers, after)
        // Transcribe again's download ended, here or not: its sheet goes on from there
        if (prefs(app).getString(ONLY, null) == name) {
            prefs(app).edit().remove(ONLY).apply()
            main.post { if (only == name) only = null }
        }
        // the setup's: the speaker models next, where the model came whole; one that
        // stopped keeps what it has, and the switch asks for the rest as before
        if (here || speakers) prefs(app).edit().remove(THEN).apply()
        if (here && then != null && after != null) {
            val d = then
            val set = JSONArray(listOf(d.file)).toString()
            // what Cancel deletes the parts of
            synchronized(this) { this.files = set }
            fetch(app, d.name, set, d.bytes - d.kept, faster = false, speakers = true, model = name)
        }
        synchronized(this) {
            worker = null
            over?.invoke()
            over = null
        }
    }

    /**
     * One model's files downloaded and put in use; whether they all came. after is what the screen
     * shows once they are here, where another download follows them in this thread: null for none.
     * model is the speaker models' setup's model, whose line the app opens with once both are here.
     */
    private fun fetch(
        app: Context,
        name: String,
        files: String,
        need: Long,
        faster: Boolean,
        speakers: Boolean,
        after: Download? = null,
        model: String? = null,
    ): Boolean {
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
                            main.post {
                                state =
                                    when (d.step) {
                                        "done" -> after?.rateFrom(state)
                                        "cancelled" -> null
                                        else -> d.rateFrom(state)
                                    }
                                // setup's page holds from the model's end until the
                                // speaker models are here, their download counted on
                                // from the model's (shown)
                                if (d.step == "done") {
                                    withSetup = after != null
                                    setupModel = if (after != null) name to d.total else null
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
        if (path.isNotEmpty()) {
            // in use once it checks, as the desktop's (main.rs, download_model)
            if (!faster && !speakers) Models.use(app, name)
            Log.i(TAG, "downloaded $name: $files")
        }
        main.post {
            Models.refresh(app)
            // with setup's model, the app opens with both here and says the
            // model is ready, once: the speaker models came on setup's page
            val ready = model?.let { m -> Models.offers.find { it.name == m } }
            if (speakers) {
                Speakers.refresh(app)
                if (path.isNotEmpty())
                    Models.news =
                        if (ready != null)
                            app.getString(
                                R.string.models_ready,
                                Models.label(app.resources, ready.key),
                            )
                        else app.getString(R.string.speakers_ready)
            } else if (path.isNotEmpty() && Models.news == null && after == null)
                // a retired model's successor's line is refresh's (Models.retire)
                Models.offers
                    .find { it.name == name }
                    ?.let {
                        Models.news =
                            app.getString(
                                R.string.models_ready,
                                Models.label(app.resources, it.key),
                            )
                    }
        }
        return path.isNotEmpty()
    }

    /**
     * The download's notification: the model's, how far it has got, and the way back to the app,
     * where its controls are.
     */
    fun note(context: Context, name: String, download: Download?): Notification {
        val res = context.resources
        val d = download?.let { shown(context, it) }
        // the speaker models after setup's model, under its title (shown)
        val of = setupName?.takeIf { name == Speakers.offer?.name }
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
        val model = of ?: name
        val key =
            Models.offers.find { it.name == model }?.key
                ?: Models.catalog(context).find { it.name == model }?.key
                ?: ""
        val title =
            if (of == null && name == Speakers.offer?.name)
                res.getString(R.string.download_title_speakers)
            else res.getString(R.string.download_title, Models.label(res, key))
        val b =
            Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(title)
                .setContentIntent(open)
                .setOngoing(true)
        when {
            d == null -> b.setProgress(0, 0, true)
            d.step == "checking" ->
                b.setContentText(res.getString(R.string.download_checking)).setProgress(0, 0, true)
            d.step == "failed" ->
                b.setContentText(words(res, d.problem?.key, d.problem?.host ?: ""))
            else ->
                b.setContentText(progress(res, d))
                    .setProgress(1000, (1000 * d.got / d.total.coerceAtLeast(1)).toInt(), false)
        }
        return b.build()
    }
}

/** Megabytes as the desktop counts them, a million bytes, whole (app.js, mb). */
fun mb(bytes: Long): String = (bytes / 1e6).roundToLong().toString()

/** The fraction done, as a whole percent, down (app.js, percent). */
fun percent(x: Double): Int = (x.coerceIn(0.0, 1.0) * 100).toInt()

/**
 * How far a download has got, in the desktop's words (app.js, updateDownload): "262 of 624 MB ·
 * 12.3 MB/s · about 30 s left".
 */
fun progress(res: Resources, d: Download): String {
    val got = mb(d.got)
    val total = mb(d.total)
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
