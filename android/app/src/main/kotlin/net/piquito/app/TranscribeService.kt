package net.piquito.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.IBinder
import android.os.ParcelFileDescriptor
import android.os.PowerManager
import android.os.SystemClock
import android.provider.OpenableColumns
import android.util.Log
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread
import org.json.JSONObject

/**
 * A transcription, in a foreground service so that Android lets it go on with the screen off or
 * another app in front, its progress in a notification, and a wake lock so that the CPU stays on
 * for it. One at a time: the screen offers no second while one runs.
 */
class TranscribeService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // first, as startForegroundService promised Android, within seconds
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(
                NotificationChannel(
                    CHANNEL,
                    getString(R.string.channel),
                    NotificationManager.IMPORTANCE_LOW,
                )
            )
        // Service's own call, not ServiceCompat's: androidx.core 1.19.1 keeps
        // only the types Android 14 had (0x40000fff), and mediaProcessing
        // (0x2000) came to none, which Android 17 refused
        // a new recording's name before the notification is shown, which had
        // the last one's while this one was read (the S24, 2026-11-18)
        val uri = intent?.data?.takeIf { !Transcriber.running }
        if (uri != null) {
            // before the model loads, so that a Stop tapped while it does holds
            Engine.begin()
            // transcribed again, the transcript's own name: its recording's provider may no
            // longer answer Piquito, which then named it by the link's last part ("38", the S24)
            val again = Transcriber.again != null && Transcriber.name.isNotEmpty()
            Transcriber.begin(if (again) Transcriber.name else nameOf(uri), uri)
            // the model at work from the first moment, for the line under the name (Work's
            // using), which the engine's own word for it replaces when it is done
            Transcriber.model = Transcriber.runs(this, Transcriber.again?.model) ?: ""
        }
        startForeground(NOTE, note(getString(R.string.status_reading), -1), type())
        if (uri == null) {
            if (!Transcriber.running) stop(startId)
            return START_NOT_STICKY
        }
        thread(name = "transcribe") {
            val wake =
                getSystemService(PowerManager::class.java)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "piquito:transcribe")
            wake.acquire(LIMIT_MS)
            // the NPU's failure with a slim model, which has no encoder to go
            // on with: its words, and the recording transcribed again once the
            // model's CPU's edition is here (Transcriber.again)
            var npu: String? = null
            try {
                transcribe(uri)
            } catch (e: Exception) {
                // a recording that can't be read in the app's words, what
                // said so only here in the log (Engine.problem); the NPU's
                // failure is the NPU's to deal with (Transcriber.npuFailed)
                Log.w(TAG, "transcribing ${Transcriber.name}", e)
                val key = Engine.problem(e)
                if (e is NpuFailed) npu = e.message ?: ""
                else if (key == "npu.failed")
                    npu =
                        Transcriber.npuFailed(
                            this,
                            runCatching { JSONObject(e.message ?: "").getString("detail") }
                                .getOrDefault(""),
                        )
                else {
                    val why = if (key == null) e.message ?: e.toString() else words(resources, key)
                    Transcriber.post {
                        error = why
                        step = "error"
                    }
                }
            } finally {
                wake.release()
                stop(startId)
            }
            // once this service is stopped, so that the screen's start of the
            // recording again is a start of its own
            npu?.let { why -> Transcriber.post { again(uri, why) } }
            // the model let go if no transcription uses it soon (Transcriber.rest)
            Transcriber.post { rest() }
        }
        return START_NOT_STICKY
    }

    /** Android 15's limit on mediaProcessing, 6 hours a day: stop at the next chunk. */
    override fun onTimeout(startId: Int, fgsType: Int) {
        Engine.stop()
    }

    private fun transcribe(uri: Uri) {
        val start = SystemClock.elapsedRealtime()
        // Transcribe again with the whole recording: its model for this run alone
        // (Transcriber.Again), read once
        val again = Transcriber.again
        Transcriber.again = null
        val chosen = again?.model
        val told = again?.language ?: ""
        // clean or verbatim, for a model that writes both (engine.rs, style_for): Transcribe
        // again's switch, else the model menu's choice
        val clean = again?.clean ?: Models.asksClean(this)
        val notes = getSystemService(NotificationManager::class.java)
        val handle = load(chosen)
        // the models here that take a language's recordings from the one in use, each by how the
        // recording begins (Engine.transcribe, others)
        val others = others(Models.usable(this), chosen, told)
        // set by begin, before this thread
        val id = Transcriber.id
        val name = Transcriber.name
        var shown = 0L
        // when the work began, and whether its first chunk has come: the
        // clock starts with the engine's call, not at the first chunk, which
        // is said when it is done and read 3419x for a moment (Peter, the
        // S25, 2026-11-20), and left the first chunk's seconds out of the
        // finished transcript's time
        var began = 0L
        var heard = false
        // whether this run finds the speakers has been said to the screen
        var placed = false
        // kept on the recent list, and with names carried from an earlier transcript of the file
        var listed = false
        var carried = false
        var video = 0.0
        var loudness = ByteArray(0)
        // a recording shared or opened with Piquito, which Android takes the
        // access to back once the task ends, played from a copy (Recents.copy)
        // or, transcribed again, the copy the transcript it replaces played from, whose
        // access may be long gone: this one's now, as that one goes from the list (recent.rs, add)
        val moved =
            again
                ?.let { Recents.copyOf(this, it.from) }
                ?.takeIf { it.isFile }
                ?.let { f -> Recents.copyOf(this, id).takeIf { f.renameTo(it) } }
        val copy = moved ?: Recents.copy(this, uri, id)
        val (size, modified) = if (copy != null) copy.length() to 0L else Recents.stamp(this, uri)
        // its samples kept, or read from where they were (audiocache.rs)
        val kept = Recents.kept(this, id, uri)
        val file =
            copy?.let { ParcelFileDescriptor.open(it, ParcelFileDescriptor.MODE_READ_ONLY) }
                ?: readable(this, uri)
        // with the switch on (or, transcribed again, as the transcript had them) and the speaker
        // model here, who said what, heard in the same pass (Speakers)
        val diarizer = if (again?.speakers ?: Speakers.on) Speakers.file(this) else null
        val voices = Recents.data(this)
        file.use { pfd ->
            val progress =
                object : Engine.Progress {
                    override fun reading(fraction: Double) {
                        Transcriber.post { read = fraction }
                        val now = SystemClock.elapsedRealtime()
                        if (now - shown >= 500) {
                            shown = now
                            val percent = (fraction * 100).toInt()
                            notes.notify(
                                NOTE,
                                note(getString(R.string.status_reading_at, percent), percent),
                            )
                        }
                    }

                    // with each chunk while the recording is read as it is
                    // transcribed (LIB-8), the length the container's and the
                    // waveform as far as the decoder has got; once more at
                    // the end, the recording's own
                    override fun audio(duration: Double, fps: Double, peaks: ByteArray) {
                        val first = !placed
                        placed = true
                        heard = true
                        video = fps
                        loudness = peaks
                        Transcriber.post {
                            this.duration = duration
                            this.fps = fps
                            this.peaks = peaks
                            // at the first chunk alone: since LIB-8 this comes with
                            // every chunk, and set again it undid Turn off speakers
                            // (MainActivity's quiet) at the next chunk (the S25,
                            // 2026-11-19)
                            if (first) diarizing = diarizer != null
                            step = "transcribing"
                        }
                    }

                    override fun update(done: Double, segments: String) {
                        val segs = Transcriber.parse(segments)
                        val spent = (SystemClock.elapsedRealtime() - began) / 1000.0
                        Transcriber.post {
                            this.done = done
                            // a chunk under way when speakers were turned off
                            // comes with them still (MainActivity's quiet)
                            this.segments.addAll(if (diarizing) segs else segs.map { it.by(null) })
                            chunk(spent, done * duration)
                        }
                        // Android drops a notification's updates past a few a second
                        val now = SystemClock.elapsedRealtime()
                        if (now - shown >= 500) {
                            shown = now
                            val percent = (done * 100).toInt()
                            notes.notify(
                                NOTE,
                                note(getString(R.string.status_transcribing, percent), percent),
                            )
                        }
                    }
                }
            // with diar, its speakers' clips cut for Voices.hear, below
            val run = { handle: Long, diar: Long, others: String ->
                began = SystemClock.elapsedRealtime()
                Engine.transcribe(
                    handle,
                    diar,
                    pfd.fd,
                    name,
                    kept,
                    if (diar == 0L) "" else voices,
                    told,
                    others,
                    clean,
                    progress,
                )
            }
            // a recording in a language another model here transcribes is that model's from the
            // start, loaded for this run alone as Transcribe again's is: the next run loads the
            // model in use again. Where that one was deleted since the run began, the model in use
            // transcribes it after all
            val hear = { diar: Long ->
                val t = run(handle, diar, others.joinToString(",") { it.language })
                val other = otherIn(t)
                if (other == null) t
                else {
                    val its =
                        others
                            .find { it.language == other }
                            ?.name
                            ?.takeIf { Transcriber.runs(this, it) != null }
                    Log.i(TAG, "$name begins in $other: ${its ?: "no model of its own here"}")
                    heard = false
                    shown = 0L
                    Transcriber.post { handOn(its ?: model) }
                    run(load(its), diar, "")
                }
            }
            val t =
                if (diarizer == null) hear(0L)
                else Speakers.with(this, diarizer) { diar -> hear(diar) }
            val o = JSONObject(t)
            val complete = o.getBoolean("complete")
            // for adb's logcat: what was done, and how fast
            // none where it stopped before the audio was read
            val secs = if (heard) (SystemClock.elapsedRealtime() - began) / 1000.0 else 0.0
            Log.i(
                TAG,
                "transcribed $name${if (complete) "" else ", stopped"}: " +
                    "${o.getJSONArray("segments").length()} segments in %.1f s".format(secs) +
                    if (video > 0) ", video at %.3f fps".format(video) else "",
            )
            // the NPU's edition proven, the whole file it takes the place of goes
            if (complete && o.getJSONArray("segments").length() > 0) Transcriber.ran(this)
            // finished, it goes on the recent list, as the desktop's does;
            // a list that cannot be written leaves it on the screen alone
            if (complete)
                try {
                    val item =
                        JSONObject()
                            .put("id", id)
                            .put("path", uri.toString())
                            .put("name", name)
                            .put("duration", o.getDouble("duration"))
                            .put("finished", System.currentTimeMillis() / 1000)
                            .put("took", (SystemClock.elapsedRealtime() - start) / 1000.0)
                            .put("transcribed", secs)
                            .put("model", o.getString("model"))
                            .put("fps", video)
                            .put("size", size)
                            .put("modified", modified)
                    // the names its speakers were given by hand in the transcript of this
                    // file it takes the place of
                    val kept = Recents.keep(this, item, t, loudness, again != null)
                    kept.optJSONObject("carried")?.let { c ->
                        o.put("segments", c.getJSONArray("segments"))
                        o.put("names", c.getJSONArray("names"))
                        o.put("stretches", c.getJSONArray("stretches"))
                        carried = true
                    }
                    // the transcript it replaced, kept in it (Transcribe again)
                    val was = Earlier.parse(kept.optJSONObject("opened")?.optJSONArray("earlier"))
                    Transcriber.post { earlier = was }
                    listed = true
                } catch (e: Exception) {
                    Log.w(TAG, "keeping $name on the recent list", e)
                }
            val bar = Stretch.parse(o.optJSONArray("stretches"))
            // the transcript as it ends, in place of the sentences shown as
            // it went: a chunk the retry heard again has its words in it
            // (transcribe.rs, run_growing)
            val final = Transcriber.parse(o.getJSONArray("segments").toString())
            val given =
                o.optJSONArray("names")?.let { a -> (0 until a.length()).map { a.getString(it) } }
                    ?: emptyList()
            val json = if (carried) o.toString() else t
            val made = o.getString("model")
            val wrote = writtenClean(o)
            val said = o.optString("language")
            val unheard = Mark.parse(o.optJSONArray("marks"))
            Transcriber.post {
                model = made
                this.clean = wrote
                language = said
                marks = unheard
                segments.clear()
                segments.addAll(final)
                names = given
                transcript = json
                stretches = bar
                step = if (complete) "done" else "stopped"
            }
            // its speakers heard, and named where recognized, once it is shown: on this
            // thread, the service's, before the next recording's clips take these ones' place
            if (listed && bar.isNotEmpty()) Voices.hear(this, id)
        }
    }

    /**
     * The model a run transcribes with (Transcriber.model) loaded, its NPU graph read in and, on a
     * chip of its Hexagon it was not made for, checked once (Engine.npu), said as loading on the
     * screen and in the notification, which said Reading the audio until the decoder's first
     * percent. Its handle.
     */
    private fun load(chosen: String?): Long {
        if (Transcriber.loaded(this, chosen)) return Transcriber.model(this, chosen)
        val notes = getSystemService(NotificationManager::class.java)
        val loading = SystemClock.elapsedRealtime()
        Transcriber.post {
            step = "loading"
            since = loading
        }
        notes.notify(NOTE, note(getString(R.string.status_loading), -1))
        val handle = Transcriber.model(this, chosen)
        Transcriber.post {
            step = "reading"
            since = 0L
        }
        notes.notify(NOTE, note(getString(R.string.status_reading), -1))
        return handle
    }

    private fun stop(startId: Int) {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf(startId)
    }

    /** The document's name, as its provider gives it. */
    private fun nameOf(uri: Uri): String =
        runCatching {
            contentResolver
                .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
        }
            .getOrNull() ?: uri.lastPathSegment ?: ""

    /** percent -1: a bar that moves without a number, while the audio is read. */
    private fun note(text: String, percent: Int): Notification {
        val open =
            PendingIntent.getActivity(
                this,
                0,
                Intent(this, MainActivity::class.java),
                PendingIntent.FLAG_IMMUTABLE,
            )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_note)
            .setContentTitle(Transcriber.name.ifEmpty { getString(R.string.app_name) })
            .setContentText(text)
            .setProgress(100, percent.coerceAtLeast(0), percent < 0)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
    }

    /** The manifest's two types: mediaProcessing where Android has it (15), dataSync before. */
    private fun type(): Int =
        if (Build.VERSION.SDK_INT >= 35) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROCESSING
        else ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC

    private companion object {
        const val TAG = "piquito"
        const val CHANNEL = "transcribe"
        const val NOTE = 1
        /** the wake lock's own end, should the service never release it: the 6 hours */
        const val LIMIT_MS = 6 * 60 * 60 * 1000L
    }
}

/**
 * The document at uri as a file: Android's decoder reads by offset, and a provider that streams a
 * document (a cloud drive's, a pipe with no size) has none, so its bytes are copied into the cache
 * first. The copy is unlinked once open; the descriptor keeps it until it is closed.
 */
fun readable(context: Context, uri: Uri): ParcelFileDescriptor {
    val pfd =
        context.contentResolver.openFileDescriptor(uri, "r")
            ?: throw IOException("$uri: nothing to read")
    if (pfd.statSize >= 0) return pfd
    val copy = File.createTempFile(Recents.COPY, null, context.cacheDir)
    try {
        ParcelFileDescriptor.AutoCloseInputStream(pfd).use { input ->
            copy.outputStream().use { input.copyTo(it) }
        }
        return ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY)
    } finally {
        copy.delete()
    }
}
